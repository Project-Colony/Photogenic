//! The one way from a document to pixels.
//!
//! The file, the clipboard and the window all show what [`paint`] makes, so
//! they cannot differ. The window does not draw the objects with iced: in one
//! layer, iced puts every image above every line and every text above both,
//! whatever the order they were drawn in.
//!
//! In [`paint`], what the masks hide is overwritten before anything else. Then
//! the spotlights darken the rest, and the objects are laid on the picture, in
//! their order. What reads the picture elsewhere (a call-out, the choice of the
//! tint of a marker) goes through [`Masked`], never to the capture.

pub mod aim;
pub mod card;
pub mod guide;
mod masked;
mod mosaic;
mod paint;
mod source;
pub mod text;
mod zones;

use super::document::Document;
use super::document::area::Kind;
use super::document::object::{Colour, Cover, Dress, Ink, Object, Shape};
use super::geometry::Frame;
use iced::advanced::image::Handle;
use iced::{Point, Rectangle, Size};
use image::RgbaImage;
use masked::Masked;
use mosaic::Mosaic;
use source::Source;
use std::collections::BTreeMap;
use std::sync::Arc;
use text::Glyph;
use tiny_skia::{Path, PixmapMut};
use zones::{Copy, Highlight, Spot};

/// The side of a tile. iced sends an image of this size to the graphics card
/// at once; above 2 MB it does so later, which leaves a hole for a frame.
const TILE: u32 = 256;
/// The most pixels of the picture for one of a tile that still has this size.
/// Beyond, a tile is smaller, or a small change of a large picture that is seen
/// from far would paint millions of pixels again.
const LARGEST_SHARE: u32 = 8;

/// The side of a tile in the pixels of the picture.
fn side_of(reduction: u32) -> u32 {
    TILE * reduction.clamp(1, LARGEST_SHARE)
}

/// The finished picture: cropped, with its objects, and without anything the
/// masks hide.
///
/// It is cut from the tiles of the window. The edge of a line can differ by one
/// shade when it is painted in a frame that starts elsewhere.
pub fn flatten(document: &Document) -> RgbaImage {
    let visible = document.visible();
    let source = source_of(document);
    let scene = Scene::new(document, &source, &Scene::default());
    let mut finished = RgbaImage::new(visible.width, visible.height);
    let tiles = tiles_of(visible, document.frame(), 1);
    // One row of tiles at a time, or a picture of 200 million pixels would be
    // in memory once more.
    for row in tiles.chunk_by(|(a, _), (b, _)| a.0 == b.0) {
        let painted = in_parallel(row, |(_, frame)| {
            RgbaImage::from_raw(frame.width, frame.height, scene.paint(&source, *frame))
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
    let side = side_of(reduction);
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
    source: Option<Source>,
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
        let source = source_of(document);
        // A band that closes leaves what is before it as it was.
        let same = match &self.source {
            Some(old) if self.reduction == reduction && old.has_same_picture(&source) => {
                source.same_as(old)
            }
            _ => Frame::default(),
        };
        self.reduction = reduction;

        let scene = Scene::new(document, &source, &self.scene);
        let shown = shown.intersection(document.frame());
        let mut wanted = tiles_of(shown, document.frame(), reduction);
        self.tiles.retain(|place, tile| {
            wanted.contains(&(*place, tile.frame))
                && same.holds(tile.frame)
                && !scene.differs(&self.scene, tile.frame)
        });
        wanted.retain(|(place, _)| !self.tiles.contains_key(place));
        let painted = in_parallel(&wanted, |(_, frame)| {
            let pixels = scene.paint(&source, *frame);
            let (width, height, pixels) = reduce(pixels, *frame, reduction);
            Handle::from_rgba(width, height, pixels)
        });
        for ((place, frame), handle) in wanted.into_iter().zip(painted) {
            self.tiles.insert(place, Tile { frame, handle });
        }
        self.scene = scene;
        self.source = Some(source);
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
        let side = side_of(self.reduction);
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
    /// They make one dark layer, right above the picture: what is drawn stays
    /// bright wherever it is.
    spots: Vec<Spot>,
    has_edges: bool,
}

struct Item {
    object: Object,
    /// For a badge.
    number: usize,
    bounds: Option<Rectangle>,
    marks: Arc<Marks>,
    /// How much of an edge the shape needs all around, see `paint::lost`.
    lost: f32,
}

impl Item {
    fn looks_like(&self, other: &Self) -> bool {
        self.lost == other.lost && self.marks == other.marks
    }
}

#[derive(PartialEq)]
enum Marks {
    Drawing(Drawing),
    Mosaic(Arc<Mosaic>),
    Highlight(Highlight),
    CallOut(Copy, Drawing),
    Nothing,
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

impl Drawing {
    /// Measured on what is drawn: a letter with its accents can be taller than
    /// its line.
    fn bounds(&self) -> Option<Rectangle> {
        let paths = [&self.path, &self.wider_path].into_iter().flatten();
        let paths = paths.map(|path| {
            let area = path.bounds();
            Rectangle::new(
                Point::new(area.x(), area.y()),
                Size::new(area.width(), area.height()),
            )
        });
        let glyphs = self.glyphs.iter().chain(&self.wider_glyphs);
        paths
            .chain(glyphs.map(Glyph::bounds))
            .reduce(|all, part| all.union(&part))
    }

    /// How much of an edge it needs all around, from what is `seen` at a place
    /// of the picture.
    fn lost(&self, seen: impl Fn(Point) -> Option<Colour>) -> f32 {
        let around = self.wider_path.iter().flat_map(paint::around);
        let in_letters = self.wider_glyphs.iter().flat_map(Glyph::places);
        paint::lost(self.colour, around.chain(in_letters).filter_map(seen))
    }

    /// `ground` is what the layer will be laid on, and `lost` the edge it needs
    /// all around.
    fn lay(&self, layer: &mut PixmapMut, ground: &[u8], frame: Frame, lost: f32) {
        paint::edge(
            layer,
            ground,
            frame,
            self.colour,
            self.wider_path.as_ref(),
            &self.wider_glyphs,
            lost,
        );
        if let Some(path) = &self.path {
            paint::fill(layer, frame, path, self.colour);
        }
        for glyph in &self.glyphs {
            paint::glyph(layer, frame, glyph);
        }
    }
}

impl Marks {
    /// The space they take, `None` for a text without a letter.
    fn bounds(&self) -> Option<Rectangle> {
        match self {
            Self::Drawing(drawing) => drawing.bounds(),
            Self::Mosaic(mosaic) => Some(mosaic.frame.to_rectangle()),
            Self::Highlight(highlight) => Some(highlight.area),
            Self::CallOut(copy, drawing) => {
                let drawing = drawing.bounds().unwrap_or(copy.place);
                Some(drawing.union(&copy.place))
            }
            Self::Nothing => None,
        }
    }
}

impl Scene {
    /// Reads `document`. What did not change is taken from `previous`.
    fn new(document: &Document, source: &Source, previous: &Self) -> Self {
        let mosaics = mosaics(document, source);
        let masked = Masked {
            picture: source,
            mosaics: &mosaics,
        };
        let (scale, visible) = (document.scale(), document.visible());
        let spots = spots(document);
        // What is around the shapes, but for the other ones.
        let seen = |at: Point| {
            let is_visible = visible.to_rectangle().contains(at);
            let seen = is_visible.then(|| masked.pixel(at.x as u32, at.y as u32))?;
            let seen = paint::on_white(seen);
            let is_lit = spots.is_empty() || spots.iter().any(|spot| spot.area.contains(at));
            Some(if is_lit {
                seen
            } else {
                zones::in_the_dark(seen)
            })
        };
        let has_edges = document.has_edges();
        // The ones of the masks come in the same order.
        let mut next_mosaic = mosaics.iter().cloned();
        let items = document
            .objects()
            .iter()
            .map(|object| {
                let number = document.number(object.id);
                let stroke = object.ink.thickness.stroke(scale);
                let marks = match &object.shape {
                    Shape::Mask(_) => next_mosaic.next().map(Marks::Mosaic),
                    Shape::Area(area) => match area.kind {
                        Kind::Highlight => {
                            let colour = object.ink.colour;
                            Highlight::new(area.area, colour, scale, &masked, visible)
                                .map(Marks::Highlight)
                        }
                        Kind::CallOut => Copy::new(area, stroke, &masked, visible).map(|copy| {
                            let frames =
                                |edge| paint::call_out(area, copy.place, stroke / 2.0, edge);
                            let drawing = shape(object, scale, has_edges, frames);
                            Marks::CallOut(copy, drawing)
                        }),
                        Kind::Spotlight => Some(Marks::Nothing),
                        Kind::Outline | Kind::Full | Kind::Ellipse => None,
                    },
                    _ => None,
                };
                let marks = marks.map(Arc::new).unwrap_or_else(|| {
                    previous
                        .drawn(object, number, has_edges)
                        .unwrap_or_else(|| {
                            let drawing = drawing(object, number, scale, has_edges);
                            Arc::new(Marks::Drawing(drawing))
                        })
                });
                Item {
                    object: object.clone(),
                    number,
                    // A pixel more on each side, where the shapes are smooth.
                    bounds: marks.bounds().map(|bounds| bounds.expand(1.0)),
                    lost: match &*marks {
                        Marks::Drawing(drawing) | Marks::CallOut(_, drawing) => drawing.lost(seen),
                        _ => 0.0,
                    },
                    marks,
                }
            })
            .collect();
        Self {
            items,
            spots,
            has_edges,
        }
    }

    /// What was drawn for the same object.
    fn drawn(&self, object: &Object, number: usize, has_edges: bool) -> Option<Arc<Marks>> {
        self.items
            .iter()
            .filter(|_| self.has_edges == has_edges)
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

    fn spots_in(&self, frame: Frame) -> impl Iterator<Item = &Spot> {
        let area = frame.to_rectangle();
        self.spots
            .iter()
            .filter(move |spot| spot.area.expand(1.0).intersects(&area))
    }

    /// Whether `frame` does not look the same in the two scenes.
    fn differs(&self, other: &Self, frame: Frame) -> bool {
        self.spots.is_empty() != other.spots.is_empty()
            || !self.spots_in(frame).eq(other.spots_in(frame))
            || self.touching(frame).count() != other.touching(frame).count()
            || self
                .touching(frame)
                .zip(other.touching(frame))
                .any(|(now, before)| !now.looks_like(before))
    }

    /// The pixels of `frame`, as red, green, blue and alpha.
    fn paint(&self, picture: &Source, frame: Frame) -> Vec<u8> {
        let mut pixels = picture.copy(frame);
        for item in self.touching(frame) {
            if let Marks::Mosaic(mosaic) = &*item.marks {
                paint::cover(&mut pixels, frame, mosaic);
            }
        }
        // The masks come first: from here on, nothing hidden is left.
        if !self.spots.is_empty() {
            zones::darken(&mut pixels, frame, self.spots_in(frame));
        }
        if self.touching(frame).next().is_none() {
            return pixels;
        }

        let ground = pixels.clone();
        let mut layer = vec![0; pixels.len()];
        for item in self.touching(frame) {
            let marks = &*item.marks;
            match marks {
                Marks::Highlight(highlight) => {
                    // It changes what is below it, objects included.
                    paint::compose(&mut pixels, &layer);
                    layer.fill(0);
                    highlight.lay(&mut pixels, frame);
                    continue;
                }
                Marks::Mosaic(mosaic) => {
                    paint::mask(&mut pixels, &mut layer, &ground, frame, mosaic.frame);
                    continue;
                }
                _ => {}
            }
            let mut target = PixmapMut::from_bytes(&mut layer, frame.width, frame.height)
                .expect("the layer has the size of the frame");
            match marks {
                Marks::Drawing(drawing) => drawing.lay(&mut target, &pixels, frame, item.lost),
                Marks::CallOut(copy, frames) => {
                    copy.lay(&mut target, picture, frame);
                    frames.lay(&mut target, &pixels, frame, item.lost);
                }
                Marks::Mosaic(_) | Marks::Highlight(_) | Marks::Nothing => {}
            }
        }
        paint::compose(&mut pixels, &layer);
        pixels
    }
}

/// The picture before anything is drawn on it.
fn source_of(document: &Document) -> Source {
    let tears = document.has_tears().then_some(document.scale());
    let source = Source::new(document.picture().clone(), document.cuts().clone(), tears);
    source.seen_in(document.visible())
}

/// What hides the picture under each mask, in the order of the masks.
fn mosaics(document: &Document, picture: &Source) -> Vec<Arc<Mosaic>> {
    let masks = || {
        let objects = document.objects().iter();
        objects.filter_map(|object| match &object.shape {
            Shape::Mask(mask) => Some((mask, object.ink.colour)),
            _ => None,
        })
    };
    let hidden: Vec<_> = masks()
        .map(|(mask, _)| mask.frame(document.frame()))
        .collect();
    let scale = document.scale();
    masks()
        .map(|(mask, colour)| {
            Arc::new(match mask.cover {
                Cover::Squares => Mosaic::new(mask, picture, scale, document.visible(), &hidden),
                Cover::Block => Mosaic::block(mask, picture, colour),
            })
        })
        .collect()
}

fn spots(document: &Document) -> Vec<Spot> {
    /// The roundness of a spotlight, in points.
    const ROUND: f32 = 10.0;
    let areas = document
        .objects()
        .iter()
        .filter_map(|object| match &object.shape {
            Shape::Area(area) if area.kind == Kind::Spotlight => Some(area.area),
            _ => None,
        });
    areas
        .filter_map(|area| {
            let path = paint::rounded(area, ROUND * document.scale())?;
            Some(Spot { area, path })
        })
        .collect()
}

/// How far the edge goes around a shape, in points.
const EDGE: f32 = 1.5;

/// A shape in the colour of `object`, from what draws it with so much more on
/// each side.
fn shape(
    object: &Object,
    scale: f32,
    has_edges: bool,
    path: impl Fn(f32) -> Option<Path>,
) -> Drawing {
    let wider = has_edges.then(|| path((EDGE * scale).max(1.0)));
    Drawing {
        colour: object.ink.colour,
        path: path(0.0),
        wider_path: wider.flatten(),
        ..Drawing::default()
    }
}

fn drawing(object: &Object, number: usize, scale: f32, has_edges: bool) -> Drawing {
    let Ink { colour, thickness } = object.ink;
    let stroke = thickness.stroke(scale);
    let shape = |path: &dyn Fn(f32) -> Option<Path>| shape(object, scale, has_edges, path);
    match &object.shape {
        Shape::Arrow(arrow) => shape(&|edge| paint::arrow(*arrow, stroke, edge)),
        Shape::Area(area) => shape(&|edge| match area.kind {
            Kind::Full => paint::full_rectangle(area.area, stroke, edge),
            Kind::Ellipse => paint::ellipse(area.area, stroke, edge),
            _ => paint::rectangle(area.area, stroke, edge),
        }),
        Shape::Text(text) => match text.dress {
            Dress::Plain => {
                let glyphs = text::glyphs(text, thickness, scale, colour);
                let edge = (EDGE * scale).max(1.0);
                let wider = glyphs.iter().filter(|_| has_edges);
                Drawing {
                    colour,
                    wider_glyphs: wider
                        .filter_map(|glyph| glyph.wider(edge, colour))
                        .collect(),
                    glyphs,
                    ..Drawing::default()
                }
            }
            Dress::Outline => {
                let letters = text::glyphs(text, thickness, scale, colour);
                let line = (thickness.text_size(scale) * 0.06).max(1.5 * scale);
                let outline = colour.for_text_on_it();
                // Every outline first, or one would cover the letter before.
                let outlines = letters
                    .iter()
                    .filter_map(|glyph| glyph.wider(line, outline));
                Drawing {
                    glyphs: outlines
                        .collect::<Vec<_>>()
                        .into_iter()
                        .chain(letters)
                        .collect(),
                    ..Drawing::default()
                }
            }
            Dress::Pill => {
                let ground = object.bounds(scale);
                let radius = thickness.text_size(scale) * 0.42;
                Drawing {
                    glyphs: text::glyphs(text, thickness, scale, colour.for_text_on_it()),
                    ..shape(&|edge| paint::rounded(ground.expand(edge), radius + edge))
                }
            }
        },
        Shape::Number(badge) => {
            let radius = thickness.badge_radius(scale);
            let label = badge.count.label(number);
            Drawing {
                glyphs: text::digits(&label, badge.at, radius, colour.for_text_on_it()),
                ..shape(&|edge| paint::circle(badge.at, radius + edge))
            }
        }
        // It is made of pixels, see `mosaics`.
        Shape::Mask(_) => Drawing::default(),
    }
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
