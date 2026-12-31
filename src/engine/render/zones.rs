//! What does not cover the picture but changes it: the marker, the spotlights
//! and the enlarged copy of a detail. They read the picture under its masks.

use super::masked::Masked;
use super::mosaic::Mosaic;
use super::paint::{covered, lay, premultiplied, rounded};
use super::source::Source;
use crate::engine::document::area::Area;
use crate::engine::document::object::Colour;
use crate::engine::geometry::Frame;
use iced::Rectangle;
use std::sync::Arc;
use tiny_skia::{Path, PixmapMut};

/// A marker over a line of text. It multiplies the colours of a light ground,
/// so black letters stay black, and adds light to a dark one, so white letters
/// stay white.
#[derive(PartialEq)]
pub struct Highlight {
    pub area: Rectangle,
    path: Path,
    on_light: Colour,
    on_dark: Colour,
    grounds: Grounds,
}

/// The brightness from which a ground is light.
const LIGHT: f32 = 0.2;
/// A part of a light ground is dark under the first one, and a part of a dark
/// ground is light from the second one. In between it counts as the rest, or a
/// photo would be marked in patches.
const OTHERWISE: (f32, f32) = (0.08, 0.45);
/// How far around a place its ground is searched, in points: further than the
/// thickness of a letter, which is not a ground.
const AROUND: f32 = 20.0;
/// How many places of a marker have a ground of their own, at most.
const PLACES: f32 = 120_000.0;

/// Whether the ground is light, at each place under a marker: it can go from a
/// page to a dark window.
#[derive(PartialEq)]
struct Grounds {
    frame: Frame,
    /// What most of it is.
    is_light: bool,
    /// The pixels in one place, across and down.
    step: u32,
    /// The places where it is the other way round, in rows. Nothing when it is
    /// the same everywhere.
    others: Vec<bool>,
}

impl Grounds {
    fn new(picture: &Masked, frame: Frame, scale: f32) -> Self {
        let is_light = picture.brightness(frame) >= LIGHT;
        let step = (frame.width as f32 * frame.height as f32 / PLACES).sqrt();
        let step = (step.ceil() as u32).max(1);
        let mut grounds = Self {
            frame,
            is_light,
            step,
            others: Vec::new(),
        };
        let (columns, rows) = (grounds.columns(), frame.height.div_ceil(step) as usize);
        // How many places are the other way round, and how many can be seen, in
        // the rectangle that ends at each one.
        let mut sums = vec![[0_u32; 2]; (columns + 1) * (rows + 1)];
        for row in 0..rows {
            let mut line = [0; 2];
            for column in 0..columns {
                let [x, y] = [column, row].map(|rank| rank as u32 * step);
                let [red, green, blue, alpha] = picture.pixel(frame.x + x, frame.y + y);
                let seen = Colour([red, green, blue]).luminance();
                let is_other = if is_light {
                    seen < OTHERWISE.0
                } else {
                    seen > OTHERWISE.1
                };
                if alpha > 0 {
                    line[0] += u32::from(is_other);
                    line[1] += 1;
                }
                let above = sums[row * (columns + 1) + column + 1];
                sums[(row + 1) * (columns + 1) + column + 1] =
                    [line[0] + above[0], line[1] + above[1]];
            }
        }
        if sums.last().is_none_or(|[others, _]| *others == 0) {
            return grounds;
        }
        let reach = (AROUND * scale / step as f32).ceil() as usize;
        let span =
            |rank: usize, end: usize| (rank.saturating_sub(reach), (rank + reach + 1).min(end));
        grounds.others = (0..rows)
            .flat_map(|row| (0..columns).map(move |column| (row, column)))
            .map(|(row, column)| {
                let ((top, bottom), (left, right)) = (span(row, rows), span(column, columns));
                let sum = |row: usize, column: usize| sums[row * (columns + 1) + column];
                let [others, seen] = [0, 1].map(|which| {
                    sum(bottom, right)[which] + sum(top, left)[which]
                        - sum(top, right)[which]
                        - sum(bottom, left)[which]
                });
                2 * others > seen
            })
            .collect();
        grounds
    }

    fn columns(&self) -> usize {
        self.frame.width.div_ceil(self.step) as usize
    }

    fn is_light_at(&self, x: u32, y: u32) -> bool {
        if self.others.is_empty() || !self.frame.contains(x, y) {
            return self.is_light;
        }
        let row = (y - self.frame.y) / self.step;
        let column = (x - self.frame.x) / self.step;
        self.others[row as usize * self.columns() + column as usize] != self.is_light
    }
}

impl Highlight {
    pub fn new(
        area: Rectangle,
        colour: Colour,
        scale: f32,
        picture: &Masked,
        visible: Frame,
    ) -> Option<Self> {
        // White would change nothing: a marker is yellow then.
        let colour = if colour == Colour::WHITE {
            Colour::YELLOW
        } else {
            colour
        };
        Some(Self {
            area,
            path: rounded(area, 4.0 * scale)?,
            on_light: pale(colour),
            on_dark: deep(colour),
            grounds: Grounds::new(picture, Frame::covering(area, visible), scale),
        })
    }

    /// Marks `pixels`, which are the ones of `frame`. On a light ground, what
    /// is transparent counts as white paper, or the marker would not show.
    pub fn lay(&self, pixels: &mut [u8], frame: Frame) {
        let cover = covered(frame, [&self.path]);
        let pixels = pixels.as_chunks_mut::<4>().0.iter_mut();
        let marked = (0..).zip(pixels.zip(cover.data()));
        for (rank, (pixel, cover)) in marked.filter(|(_, (_, cover))| **cover > 0) {
            let (x, y) = (frame.x + rank % frame.width, frame.y + rank / frame.width);
            let is_on_light = self.grounds.is_light_at(x, y);
            let tint = if is_on_light {
                self.on_light
            } else {
                self.on_dark
            };
            let (cover, alpha) = (u32::from(*cover), u32::from(pixel[3]));
            let paper = match is_on_light {
                true => (255 - alpha) * cover / 255,
                false => 0,
            };
            let whole = (alpha + paper).max(1);
            for (channel, tint) in pixel.iter_mut().zip(tint.0) {
                let seen = (u32::from(*channel) * alpha + 255 * paper) / whole;
                let tint = u32::from(tint);
                let marked = if is_on_light {
                    seen * tint / 255
                } else {
                    255 - (255 - seen) * (255 - tint) / 255
                };
                *channel = ((seen * (255 - cover) + marked * cover + 127) / 255) as u8;
            }
            pixel[3] = (alpha + paper) as u8;
        }
    }
}

/// Bright enough for black letters to be read on it.
fn pale(Colour(colour): Colour) -> Colour {
    let most = f32::from(colour.into_iter().max().unwrap_or(0)).max(1.0);
    // As vivid as it can be, then closer to white.
    Colour(colour.map(|channel| (f32::from(channel) / most * 255.0 * 0.75 + 255.0 * 0.25) as u8))
}

/// Dark enough for white letters to be read on it.
fn deep(Colour(colour): Colour) -> Colour {
    Colour(colour.map(|channel| (f32::from(channel) * 0.45) as u8))
}

/// How much light is left outside of the spotlights.
const LEFT_IN_THE_DARK: f32 = 0.38;

pub struct Spot {
    pub area: Rectangle,
    pub path: Path,
}

impl PartialEq for Spot {
    fn eq(&self, other: &Self) -> bool {
        self.area == other.area
    }
}

/// What is left of a colour in the dark.
pub fn in_the_dark(Colour(colour): Colour) -> Colour {
    Colour(colour.map(|channel| (f32::from(channel) * LEFT_IN_THE_DARK) as u8))
}

/// Darkens what is in none of the spotlights, once whatever their number.
pub fn darken<'a>(pixels: &mut [u8], frame: Frame, spots: impl Iterator<Item = &'a Spot>) {
    let cover = covered(frame, spots.map(|spot| &spot.path));
    let light: [u32; 256] = std::array::from_fn(|cover| {
        let share = cover as f32 / 255.0;
        ((LEFT_IN_THE_DARK + (1.0 - LEFT_IN_THE_DARK) * share) * 256.0) as u32
    });
    for (pixel, cover) in pixels.as_chunks_mut::<4>().0.iter_mut().zip(cover.data()) {
        for channel in &mut pixel[..3] {
            *channel = (u32::from(*channel) * light[usize::from(*cover)] / 256) as u8;
        }
    }
}

/// The enlarged copy of a detail. It has what it needs of the masks, so that it
/// changes when they do.
#[derive(PartialEq)]
pub struct Copy {
    /// Where it lies, which can be partly outside of the picture.
    pub place: Rectangle,
    path: Path,
    source: Frame,
    times: u32,
    /// Squares are right for an interface, and ugly in a photo.
    is_smooth: bool,
    mosaics: Vec<Arc<Mosaic>>,
}

impl Copy {
    /// `None` when the crop leaves nothing of the detail, or before the copy has
    /// a place.
    pub fn new(area: &Area, stroke: f32, picture: &Masked, visible: Frame) -> Option<Self> {
        let copy = area.copy?;
        let source = Frame::covering(area.area, visible);
        if source.is_empty() {
            return None;
        }
        let place = copy.place(source.to_rectangle().size());
        Some(Self {
            place,
            path: rounded(place, stroke * 1.5)?,
            source,
            times: copy.times,
            is_smooth: is_photo(picture, source),
            mosaics: picture.mosaics_in(source),
        })
    }

    pub fn lay(&self, layer: &mut PixmapMut, picture: &Source, frame: Frame) {
        let picture = Masked {
            picture,
            mosaics: &self.mosaics,
        };
        let part = frame.intersection(Frame::covering(self.place, frame));
        // The middle of a pixel, counted in the source.
        let along = |at: u32, start: f32| (at as f32 + 0.5 - start) / self.times as f32;
        let columns: Vec<_> = (part.x..part.right())
            .map(|x| self.between(along(x, self.place.x), self.source.width))
            .collect();
        let (Some((first, ..)), Some((_, last, _))) = (columns.first(), columns.last()) else {
            return;
        };
        let cover = covered(frame, [&self.path]);
        let layer = layer.data_mut();
        for y in part.y..part.bottom() {
            let rows = self.between(along(y, self.place.y), self.source.height);
            let line = self.line(&picture, *first..=*last, rows);
            let start = (y - frame.y) * frame.width + part.x - frame.x;
            for (rank, (left, right, share)) in (start as usize..).zip(&columns) {
                let cover = cover.data()[rank];
                if cover == 0 {
                    continue;
                }
                let [left, right] = [left, right].map(|column| line[(column - first) as usize]);
                let seen = mix(left, right, *share).map(|channel| (channel + 0.5) as u8);
                let pixel: &mut [u8; 4] = (&mut layer[rank * 4..rank * 4 + 4])
                    .try_into()
                    .expect("a pixel has four bytes");
                if cover == 255 && seen[3] == 255 {
                    *pixel = seen;
                    continue;
                }
                let part = |channel: u8| (u32::from(channel) * u32::from(cover) / 255) as u8;
                lay(pixel, premultiplied(seen).map(part));
            }
        }
    }

    /// The two pixels of the source on each side of a place, among `length` of
    /// them, and how close it is to the second one. Nothing around the source is
    /// read: the crop can hide it.
    fn between(&self, at: f32, length: u32) -> (u32, u32, f32) {
        let within = |value: f32| value.clamp(0.0, (length - 1) as f32) as u32;
        if !self.is_smooth {
            return (within(at), within(at), 0.0);
        }
        // From the middle of a pixel to the middle of the next one.
        let at = at - 0.5;
        (
            within(at.floor()),
            within(at.floor() + 1.0),
            at - at.floor(),
        )
    }

    /// A line of the source, between two of its rows.
    fn line(
        &self,
        picture: &Masked,
        columns: std::ops::RangeInclusive<u32>,
        (above, below, share): (u32, u32, f32),
    ) -> Vec<[f32; 4]> {
        let at = |column, row| {
            let pixel = picture.pixel(self.source.x + column, self.source.y + row);
            pixel.map(f32::from)
        };
        columns
            .map(|column| mix(at(column, above), at(column, below), share))
            .collect()
    }
}

fn mix(from: [f32; 4], to: [f32; 4], share: f32) -> [f32; 4] {
    std::array::from_fn(|channel| from[channel] + (to[channel] - from[channel]) * share)
}

/// An interface has plain grounds, where a pixel is the same as the next one. In
/// a photo that is rare.
fn is_photo(picture: &Masked, part: Frame) -> bool {
    const PLAIN: usize = 6;
    if part.width < 2 {
        return false;
    }
    let inner = Frame::new(part.x, part.y, part.width - 1, part.height);
    let (mut same, mut count) = (0, 0);
    for (x, y) in picture.samples(inner) {
        count += 1;
        same += usize::from(picture.pixel(x, y) == picture.pixel(x + 1, y));
    }
    same * PLAIN < count
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::document::area::{Enlarged, Kind};
    use crate::engine::geometry::between;
    use iced::Point;
    use image::{Rgba, RgbaImage};

    const WHOLE: Frame = Frame::new(0, 0, 80, 40);

    fn marked(picture: &RgbaImage, colour: Colour) -> RgbaImage {
        let masked = Masked {
            picture: &Source::whole(picture.clone()),
            mosaics: &[],
        };
        let area = between(Point::new(10.0, 10.0), Point::new(70.0, 30.0));
        let highlight = Highlight::new(area, colour, 1.0, &masked, WHOLE).unwrap();
        let mut pixels = picture.as_raw().clone();
        highlight.lay(&mut pixels, WHOLE);
        RgbaImage::from_raw(80, 40, pixels).unwrap()
    }

    /// Letters of one pixel in five.
    fn page(ground: u8, letters: u8) -> RgbaImage {
        RgbaImage::from_fn(80, 40, |x, _| {
            let seen = if x % 5 == 0 { letters } else { ground };
            Rgba([seen, seen, seen, 255])
        })
    }

    /// What the marker is for: every colour is seen, and every word is read.
    #[test]
    fn words_stay_readable_under_the_marker_in_every_colour() {
        for (ground, letters) in [(255, 0), (250, 40), (20, 235), (0, 255)] {
            for (name, colour) in Colour::choices() {
                let picture = marked(&page(ground, letters), colour);
                let light = |x, y| {
                    let [red, green, blue, _] = picture.get_pixel(x, y).0;
                    Colour([red, green, blue]).luminance() + 0.05
                };
                let (ground_now, letters_now) = (light(41, 20), light(40, 20));
                let contrast = (ground_now / letters_now).max(letters_now / ground_now);
                assert!(contrast >= 4.5, "{name} on {ground}: {contrast}");
                let [red, green, blue, _] = picture.get_pixel(41, 20).0;
                let tint = red.max(green).max(blue) - red.min(green).min(blue);
                assert!(tint >= 25, "{name} on {ground} cannot be seen: {tint}");
                assert_eq!(picture.get_pixel(41, 5).0[0], ground, "outside");
            }
        }
    }

    /// From a page to a dark window: each side is marked in its own way, up to
    /// the border, give or take a letter.
    #[test]
    fn a_marker_shows_on_each_side_of_two_grounds() {
        for lighter_until in [30_u32, 50] {
            let both = RgbaImage::from_fn(80, 40, |x, y| {
                *page(
                    if x < lighter_until { 250 } else { 20 },
                    if x < lighter_until { 40 } else { 235 },
                )
                .get_pixel(x, y)
            });
            let picture = marked(&both, Colour::GREEN);
            for x in (10..70).filter(|x| x % 5 != 0 && lighter_until.abs_diff(*x) > 3) {
                let [red, green, _, _] = picture.get_pixel(x, 20).0;
                let is_page = x < lighter_until;
                assert!(green > red + 40, "{x} of {lighter_until}: {red} {green}");
                assert_eq!(green > 200, is_page, "{x} of {lighter_until}: {green}");
            }
        }
    }

    /// A photo is not marked in patches, and a thick letter is not a ground.
    #[test]
    fn a_marker_does_not_change_its_mind_for_a_shade_or_a_letter() {
        let grounds = |picture: &RgbaImage| {
            let masked = Masked {
                picture: &Source::whole(picture.clone()),
                mosaics: &[],
            };
            let whole = Frame::new(0, 0, picture.width(), picture.height());
            Grounds::new(&masked, whole, 1.0)
        };
        let shades = RgbaImage::from_fn(400, 60, |x, _| {
            let shade = (90 + x / 5) as u8;
            Rgba([shade, shade, shade, 255])
        });
        assert!(grounds(&shades).others.is_empty());
        let letter = RgbaImage::from_fn(400, 60, |x, _| {
            Rgba(if (20..30).contains(&(x % 40)) {
                [0, 0, 0, 255]
            } else {
                [255; 4]
            })
        });
        let grounds = grounds(&letter);
        assert!((0..400).all(|x| grounds.is_light_at(x, 30)));
    }

    #[test]
    fn a_marker_shows_where_the_picture_is_transparent() {
        let picture = marked(&RgbaImage::new(80, 40), Colour::GREEN);
        assert_eq!(picture.get_pixel(40, 20)[3], 255);
        assert!(picture.get_pixel(40, 20)[1] > 200);
        assert_eq!(picture.get_pixel(40, 5)[3], 0);
        // A dark window that lets the desktop through is dark.
        let glass = RgbaImage::from_pixel(80, 40, Rgba([20, 20, 20, 200]));
        let picture = marked(&glass, Colour::GREEN);
        assert_eq!(picture.get_pixel(40, 20)[3], 200);
        assert!(picture.get_pixel(40, 20)[1] < 120);
    }

    fn copy_of(picture: &RgbaImage, visible: Frame) -> Copy {
        let mut area = Area::new(
            between(Point::new(10.0, 10.0), Point::new(20.0, 20.0)),
            Kind::CallOut,
        );
        area.copy = Some(Enlarged {
            centre: Point::new(50.0, 20.0),
            times: 3,
        });
        let masked = Masked {
            picture: &Source::whole(picture.clone()),
            mosaics: &[],
        };
        Copy::new(&area, 1.0, &masked, visible).unwrap()
    }

    #[test]
    fn an_interface_is_enlarged_in_squares_and_a_photo_smoothly() {
        let interface = RgbaImage::from_fn(80, 40, |x, y| {
            let is_line = x == 15 || y % 8 == 0;
            Rgba(if is_line { [0, 0, 0, 255] } else { [255; 4] })
        });
        let copy = copy_of(&interface, WHOLE);
        assert!(!copy.is_smooth);
        let mut layer = vec![0; 80 * 40 * 4];
        let mut target = PixmapMut::from_bytes(&mut layer, 80, 40).unwrap();
        copy.lay(&mut target, &Source::whole(interface), WHOLE);
        // The pixel 15, 13 of the picture is three by three pixels from 50, 14.
        let seen = |x: usize, y: usize| layer[(y * 80 + x) * 4];
        assert_eq!([49, 50, 52, 53].map(|x| seen(x, 15)), [255, 0, 0, 255]);

        let photo = RgbaImage::from_fn(80, 40, |x, y| {
            Rgba([(x * 3) as u8, (y * 5) as u8, (x + y) as u8, 255])
        });
        let copy = copy_of(&photo, WHOLE);
        assert!(copy.is_smooth);
        // Halfway between two pixels, and never past the edge of the detail.
        let masked = Masked {
            picture: &Source::whole(photo),
            mosaics: &[],
        };
        let seen = |x: f32| {
            let line = copy.line(&masked, 0..=9, copy.between(5.5, 10));
            let (left, right, share) = copy.between(x, 10);
            mix(line[left as usize], line[right as usize], share)[0]
        };
        assert_eq!([5.0, -9.0, 99.0].map(seen), [43.5, 30.0, 57.0]);
    }

    #[test]
    fn a_copy_only_has_what_the_crop_leaves_of_its_detail() {
        let picture = page(200, 0);
        let copy = copy_of(&picture, Frame::new(0, 0, 15, 40));
        assert_eq!(copy.source, Frame::new(10, 10, 5, 10));
        assert_eq!(copy.place.width, 15.0);
        let area = Area::new(copy.place, Kind::CallOut);
        let masked = Masked {
            picture: &Source::whole(picture),
            mosaics: &[],
        };
        let nothing = Copy::new(&area, 1.0, &masked, Frame::new(0, 0, 5, 5));
        assert!(nothing.is_none());
    }
}
