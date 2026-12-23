//! What does not cover the picture but changes it: the marker, the spotlights
//! and the enlarged copy of a detail. They read the picture under its masks.

use super::masked::Masked;
use super::mosaic::Mosaic;
use super::paint::{covered, lay, places, premultiplied, rounded};
use crate::engine::document::area::Area;
use crate::engine::document::object::Colour;
use crate::engine::geometry::Frame;
use iced::Rectangle;
use image::RgbaImage;
use std::sync::Arc;
use tiny_skia::{Path, PixmapMut};

/// A marker over a line of text. It multiplies the colours of a light ground,
/// so black letters stay black, and adds light to a dark one, so white letters
/// stay white.
#[derive(PartialEq)]
pub struct Highlight {
    pub area: Rectangle,
    path: Path,
    tint: Colour,
    is_on_light: bool,
}

/// The average brightness from which a ground is light.
const LIGHT: f32 = 0.2;

impl Highlight {
    pub fn new(
        area: Rectangle,
        colour: Colour,
        scale: f32,
        picture: &Masked,
        visible: Frame,
    ) -> Option<Self> {
        let is_on_light = picture.brightness(Frame::covering(area, visible)) >= LIGHT;
        // White would change nothing: a marker is yellow then.
        let colour = if colour == Colour::WHITE {
            Colour::YELLOW
        } else {
            colour
        };
        Some(Self {
            area,
            path: rounded(area, 4.0 * scale)?,
            tint: if is_on_light {
                pale(colour)
            } else {
                deep(colour)
            },
            is_on_light,
        })
    }

    /// Marks `pixels`, which are the ones of `frame`.
    pub fn lay(&self, pixels: &mut [u8], frame: Frame) {
        let cover = covered(frame, [&self.path]);
        let pixels = pixels.as_chunks_mut::<4>().0.iter_mut();
        for (pixel, cover) in pixels.zip(cover.data()).filter(|(_, cover)| **cover > 0) {
            for (channel, tint) in pixel.iter_mut().zip(self.tint.0) {
                let (seen, tint) = (u32::from(*channel), u32::from(tint));
                let marked = if self.is_on_light {
                    seen * tint / 255
                } else {
                    255 - (255 - seen) * (255 - tint) / 255
                };
                let cover = u32::from(*cover);
                *channel = ((seen * (255 - cover) + marked * cover + 127) / 255) as u8;
            }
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

    pub fn lay(&self, layer: &mut PixmapMut, picture: &RgbaImage, frame: Frame) {
        let picture = Masked {
            picture,
            mosaics: &self.mosaics,
        };
        let cover = covered(frame, [&self.path]);
        let layer = layer.data_mut();
        for (x, y, start) in places(frame, Frame::covering(self.place, frame)) {
            let cover = cover.data()[start / 4];
            if cover == 0 {
                continue;
            }
            // The middle of the pixel, counted in the source.
            let along = |at: u32, start: f32| (at as f32 + 0.5 - start) / self.times as f32;
            let seen = self.seen(&picture, along(x, self.place.x), along(y, self.place.y));
            let [red, green, blue, alpha] = premultiplied(seen);
            let share = |channel: u8| (u32::from(channel) * u32::from(cover) / 255) as u8;
            let pixel = (&mut layer[start..start + 4])
                .try_into()
                .expect("a pixel has four bytes");
            lay(pixel, [red, green, blue, alpha].map(share));
        }
    }

    /// The colour at a place of the source. Nothing around the source is read:
    /// the crop can hide it.
    fn seen(&self, picture: &Masked, x: f32, y: f32) -> [u8; 4] {
        let at = |x: f32, y: f32| {
            let within = |value: f32, length: u32| value.clamp(0.0, (length - 1) as f32) as u32;
            picture.pixel(
                self.source.x + within(x, self.source.width),
                self.source.y + within(y, self.source.height),
            )
        };
        if !self.is_smooth {
            return at(x, y);
        }
        // Between the middles of the four pixels around.
        let (x, y) = (x - 0.5, y - 0.5);
        let (left, top) = (x.floor(), y.floor());
        let (across, down) = (x - left, y - top);
        let row = |y| (at(left, y), at(left + 1.0, y));
        let ((a, b), (c, d)) = (row(top), row(top + 1.0));
        std::array::from_fn(|channel| {
            let [a, b, c, d] = [a, b, c, d].map(|pixel| f32::from(pixel[channel]));
            let (above, below) = (a + (b - a) * across, c + (d - c) * across);
            (above + (below - above) * down).round() as u8
        })
    }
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
