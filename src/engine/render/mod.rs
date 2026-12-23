//! The one way from a document to pixels.
//!
//! The file, the clipboard and the window all show what [`paint`] makes, so
//! they cannot differ. The window does not draw the objects with iced: in one
//! layer, iced puts every image above every line and every text above both,
//! whatever the order they were drawn in.
//!
//! In [`paint`], what the masks hide is overwritten before anything else, and
//! only then are the objects laid on the picture, in their order.

pub mod aim;
pub mod card;
mod mosaic;
mod paint;
pub mod text;

use super::document::Document;
use super::document::object::{Colour, Object, Shape};
use super::geometry::Frame;
use iced::advanced::image::Handle;
use iced::{Point, Rectangle, Size};
use image::RgbaImage;
use mosaic::Mosaic;
use std::collections::BTreeMap;
use std::sync::Arc;
use text::Glyph;
use tiny_skia::{Path, PixmapMut};

/// The side of a tile. iced sends an image of this size to the graphics card
/// at once; above 2 MB it does so later, which leaves a hole for a frame.
const TILE: u32 = 256;

/// The finished picture: cropped, with its objects, and without anything the
/// masks hide.
///
/// It is cut from the tiles of the window. The edge of a line can differ by one
/// shade when it is painted in a frame that starts elsewhere.
pub fn flatten(document: &Document) -> RgbaImage {
    let visible = document.visible();
    let scene = Scene::new(document, &Scene::default());
    let mut finished = RgbaImage::new(visible.width, visible.height);
    let tiles = tiles_of(visible, document.frame(), 1);
    // One row of tiles at a time, or a picture of 200 million pixels would be
    // in memory once more.
    for row in tiles.chunk_by(|(a, _), (b, _)| a.0 == b.0) {
        let painted = in_parallel(row, |(_, frame)| {
            RgbaImage::from_raw(
                frame.width,
                frame.height,
                scene.paint(document.picture(), *frame),
            )
            .expect("a tile has the size of its frame")
        });
        for ((_, frame), tile) in row.iter().zip(painted) {
            image::imageops::replace(
                &mut finished,
                &tile,
                i64::from(frame.x) - i64::from(visible.x),
                i64::from(frame.y) - i64::from(visible.y),
            );
        }
    }
    finished
}

/// The row and the column of a tile.
type Place = (u32, u32);

/// The tiles that show `shown`, in rows. They start from the corner of the
/// picture, whatever is shown of it.
fn tiles_of(shown: Frame, picture: Frame, reduction: u32) -> Vec<(Place, Frame)> {
    if shown.is_empty() {
        return Vec::new();
    }
    let side = TILE * reduction;
    let columns = shown.x / side..=(shown.right() - 1) / side;
    (shown.y / side..=(shown.bottom() - 1) / side)
        .flat_map(|row| columns.clone().map(move |column| (row, column)))
        .map(|(row, column)| {
            let frame = Frame::new(column * side, row * side, side, side);
            ((row, column), frame.intersection(picture))
        })
        .collect()
}

/// The picture as the window shows it: square tiles, painted again only where
/// something changed.
#[derive(Default)]
pub struct Canvas {
    picture: Option<Arc<RgbaImage>>,
    scene: Scene,
    /// Each tile stands for this many pixels of the picture in one of its own,
    /// in both directions.
    reduction: u32,
    tiles: BTreeMap<Place, Tile>,
}

pub struct Tile {
    /// The part of the picture it shows.
    pub frame: Frame,
    pub handle: Handle,
}

impl Canvas {
    /// Brings the tiles of `shown` up to date, for a picture drawn at `zoom`
    /// physical pixels for one of its own. Tiles out of sight are dropped, so
    /// a very large picture only costs what the window shows of it.
    pub fn update(&mut self, document: &Document, shown: Frame, zoom: f32) {
        let reduction = reduction_at(zoom);
        let is_same_picture = self
            .picture
            .as_ref()
            .is_some_and(|picture| Arc::ptr_eq(picture, document.picture()));
        if !is_same_picture || self.reduction != reduction {
            self.tiles.clear();
        }
        self.reduction = reduction;
        self.picture = Some(document.picture().clone());

        let scene = Scene::new(document, &self.scene);
        let shown = shown.intersection(document.frame());
        let mut wanted = tiles_of(shown, document.frame(), reduction);
        self.tiles.retain(|place, tile| {
            wanted.iter().any(|(wanted, _)| wanted == place)
                && !scene.differs(&self.scene, tile.frame)
        });
        wanted.retain(|(place, _)| !self.tiles.contains_key(place));
        let painted = in_parallel(&wanted, |(_, frame)| {
            let pixels = scene.paint(document.picture(), *frame);
            let (width, height, pixels) = reduce(pixels, *frame, reduction);
            Handle::from_rgba(width, height, pixels)
        });
        for ((place, frame), handle) in wanted.into_iter().zip(painted) {
            self.tiles.insert(place, Tile { frame, handle });
        }
        self.scene = scene;
    }

    pub fn tiles(&self) -> impl Iterator<Item = &Tile> {
        self.tiles.values()
    }

    /// The colour that the window shows at a place of the picture, without
    /// what the masks hide. `None` outside of the tiles.
    pub fn colour_at(&self, at: Point) -> Option<[u8; 4]> {
        if at.x < 0.0 || at.y < 0.0 {
            return None;
        }
        let (x, y) = (at.x as u32, at.y as u32);
        let side = TILE * self.reduction.max(1);
        let tile = self.tiles.get(&(y / side, x / side))?;
        let Handle::Rgba { width, pixels, .. } = &tile.handle else {
            return None;
        };
        let column = (x - tile.frame.x) / self.reduction;
        let row = (y - tile.frame.y) / self.reduction;
        let start = (row as usize * *width as usize + column as usize) * 4;
        if column >= *width {
            return None;
        }
        pixels.get(start..start + 4)?.try_into().ok()
    }
}

/// How much smaller the tiles are than the picture. The graphics card reads
/// only four pixels for one: under half the size it would skip some, and thin
/// letters with them.
fn reduction_at(zoom: f32) -> u32 {
    let mut reduction = 1;
    while zoom * reduction as f32 <= 0.5 && reduction < 64 {
        reduction *= 2;
    }
    reduction
}

/// The objects of a document, ready to be laid on the picture.
#[derive(Default)]
struct Scene {
    items: Vec<Item>,
}

struct Item {
    object: Object,
    /// For a badge.
    number: usize,
    bounds: Option<Rectangle>,
    marks: Arc<Marks>,
}

#[derive(PartialEq)]
enum Marks {
    Drawing(Drawing),
    Mosaic(Mosaic),
}

/// A shape, or the letters of a text, or both for a badge.
#[derive(Default, PartialEq)]
struct Drawing {
    colour: Colour,
    path: Option<Path>,
    glyphs: Vec<Glyph>,
    /// The same, a little wider: see `paint::edge`.
    wider_path: Option<Path>,
    wider_glyphs: Vec<Glyph>,
}

impl Marks {
    /// The space they take, `None` for a text without a letter. Measured on
    /// what is drawn: a letter with its accents can be taller than its line.
    fn bounds(&self) -> Option<Rectangle> {
        let drawing = match self {
            Self::Mosaic(mosaic) => return Some(mosaic.frame.to_rectangle()),
            Self::Drawing(drawing) => drawing,
        };
        let paths = [&drawing.path, &drawing.wider_path].into_iter().flatten();
        let paths = paths.map(|path| {
            let area = path.bounds();
            Rectangle::new(
                Point::new(area.x(), area.y()),
                Size::new(area.width(), area.height()),
            )
        });
        let glyphs = drawing.glyphs.iter().chain(&drawing.wider_glyphs);
        paths
            .chain(glyphs.map(Glyph::bounds))
            .reduce(|all, part| all.union(&part))
    }
}

impl Scene {
    /// Reads `document`. What did not change is taken from `previous`.
    fn new(document: &Document, previous: &Self) -> Self {
        let picture = document.picture();
        let scale = document.scale();
        let hidden: Vec<_> = document
            .objects()
            .iter()
            .filter_map(|object| match &object.shape {
                Shape::Mask(mask) => Some(mask.frame(document.frame())),
                _ => None,
            })
            .collect();

        let items = document
            .objects()
            .iter()
            .map(|object| {
                let number = match object.shape {
                    Shape::Number(_) => document.number(object.id),
                    _ => 0,
                };
                let marks = match &object.shape {
                    Shape::Mask(mask) => Arc::new(Marks::Mosaic(Mosaic::new(
                        mask,
                        picture,
                        scale,
                        document.visible(),
                        &hidden,
                    ))),
                    _ => previous
                        .drawn(object, number)
                        .unwrap_or_else(|| Arc::new(drawing(object, number, scale))),
                };
                Item {
                    object: object.clone(),
                    number,
                    // A pixel more on each side, where the shapes are smooth.
                    bounds: marks.bounds().map(|bounds| bounds.expand(1.0)),
                    marks,
                }
            })
            .collect();
        Self { items }
    }

    /// What was drawn for the same object. Not for a mask, whose tints depend
    /// on the other masks and on the crop.
    fn drawn(&self, object: &Object, number: usize) -> Option<Arc<Marks>> {
        self.items
            .iter()
            .find(|item| item.object == *object && item.number == number)
            .map(|item| item.marks.clone())
            .filter(|marks| matches!(**marks, Marks::Drawing(_)))
    }

    fn touching(&self, frame: Frame) -> impl Iterator<Item = &Item> {
        let area = frame.to_rectangle();
        self.items
            .iter()
            .filter(move |item| item.bounds.is_some_and(|bounds| bounds.intersects(&area)))
    }

    /// Whether `frame` does not look the same in the two scenes.
    fn differs(&self, other: &Self, frame: Frame) -> bool {
        !self
            .touching(frame)
            .map(|item| &item.marks)
            .eq(other.touching(frame).map(|item| &item.marks))
    }

    /// The pixels of `frame`, as red, green, blue and alpha.
    fn paint(&self, picture: &RgbaImage, frame: Frame) -> Vec<u8> {
        let mut pixels = copy(picture, frame);
        if self.touching(frame).next().is_none() {
            return pixels;
        }

        let mosaics = |item: &Item| match &*item.marks {
            Marks::Mosaic(mosaic) => paint::cover(&mut pixels, frame, mosaic),
            Marks::Drawing(_) => {}
        };
        self.touching(frame).for_each(mosaics);

        let mut layer = vec![0; pixels.len()];
        let mut target = PixmapMut::from_bytes(&mut layer, frame.width, frame.height)
            .expect("the layer has the size of the frame");
        for item in self.touching(frame) {
            match &*item.marks {
                Marks::Mosaic(mosaic) => paint::mosaic(&mut target, frame, mosaic),
                Marks::Drawing(drawing) => {
                    paint::edge(
                        &mut target,
                        &pixels,
                        frame,
                        drawing.colour,
                        drawing.wider_path.as_ref(),
                        &drawing.wider_glyphs,
                    );
                    if let Some(path) = &drawing.path {
                        paint::fill(&mut target, frame, path, drawing.colour);
                    }
                    for glyph in &drawing.glyphs {
                        paint::glyph(&mut target, frame, glyph);
                    }
                }
            }
        }
        paint::compose(&mut pixels, &layer);
        pixels
    }
}

fn drawing(object: &Object, number: usize, scale: f32) -> Marks {
    /// How far the edge goes around a shape, in points.
    const EDGE: f32 = 1.5;
    let colour = object.ink.colour;
    let thickness = object.ink.thickness;
    let stroke = thickness.stroke(scale);
    let edge = (EDGE * scale).max(1.0);
    let shape = Drawing {
        colour,
        ..Drawing::default()
    };
    Marks::Drawing(match &object.shape {
        Shape::Arrow(arrow) => Drawing {
            path: paint::arrow(*arrow, stroke, 0.0),
            wider_path: paint::arrow(*arrow, stroke, edge),
            ..shape
        },
        Shape::Rectangle(area) => Drawing {
            path: paint::rectangle(*area, stroke, 0.0),
            wider_path: paint::rectangle(*area, stroke, edge),
            ..shape
        },
        Shape::Text(text) => {
            let glyphs = text::glyphs(text, thickness, scale, colour);
            Drawing {
                wider_glyphs: glyphs
                    .iter()
                    .filter_map(|glyph| glyph.wider(edge))
                    .collect(),
                glyphs,
                ..shape
            }
        }
        Shape::Number(centre) => {
            let radius = thickness.badge_radius(scale);
            Drawing {
                path: paint::circle(*centre, radius),
                wider_path: paint::circle(*centre, radius + edge),
                glyphs: text::digits(number, *centre, radius, colour.for_text_on_it()),
                ..shape
            }
        }
        Shape::Mask(_) => shape,
    })
}

fn copy(picture: &RgbaImage, frame: Frame) -> Vec<u8> {
    let row_bytes = picture.width() as usize * 4;
    let columns = frame.x as usize * 4..frame.right() as usize * 4;
    let mut pixels = Vec::with_capacity(columns.len() * frame.height as usize);
    for row in picture
        .as_raw()
        .chunks_exact(row_bytes)
        .skip(frame.y as usize)
        .take(frame.height as usize)
    {
        pixels.extend_from_slice(&row[columns.clone()]);
    }
    pixels
}

/// The average of each square of `by` pixels.
fn reduce(pixels: Vec<u8>, frame: Frame, by: u32) -> (u32, u32, Vec<u8>) {
    if by == 1 {
        return (frame.width, frame.height, pixels);
    }
    let (width, height) = (frame.width.div_ceil(by), frame.height.div_ceil(by));
    // Red, green and blue weighted by alpha, alpha, and the number of pixels.
    let mut sums = vec![[0_u32; 5]; width as usize * height as usize];
    let pixels = pixels.as_chunks::<4>().0;
    for (y, row) in (0..).zip(pixels.chunks_exact(frame.width as usize)) {
        let line = &mut sums[(y / by) as usize * width as usize..];
        for (x, [red, green, blue, alpha]) in row.iter().enumerate() {
            let sum = &mut line[x / by as usize];
            let alpha = u32::from(*alpha);
            for (total, channel) in sum.iter_mut().zip([red, green, blue]) {
                *total += u32::from(*channel) * alpha;
            }
            sum[3] += alpha;
            sum[4] += 1;
        }
    }
    let average = sums
        .iter()
        .flat_map(|[red, green, blue, alpha, count]| {
            let weight = (*alpha).max(1);
            [red, green, blue]
                .map(|channel| ((channel + weight / 2) / weight) as u8)
                .into_iter()
                .chain([((alpha + count / 2) / count) as u8])
        })
        .collect();
    (width, height, average)
}

/// `work` on every item, on several threads when there are enough of them to
/// be worth it. The results keep the order of the items.
fn in_parallel<T: Sync, R: Send>(items: &[T], work: impl Fn(&T) -> R + Sync) -> Vec<R> {
    const WORTH_A_THREAD: usize = 3;
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let share = items.len().div_ceil(threads).max(WORTH_A_THREAD);
    if items.len() <= share {
        return items.iter().map(work).collect();
    }
    let work = &work;
    std::thread::scope(|scope| {
        let workers: Vec<_> = items
            .chunks(share)
            .map(|items| scope.spawn(move || items.iter().map(work).collect::<Vec<_>>()))
            .collect();
        workers
            .into_iter()
            .flat_map(|worker| worker.join().expect("painting does not panic"))
            .collect()
    })
}

#[cfg(test)]
mod tests;
