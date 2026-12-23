//! The picture as everything but the masks may see it.

use super::mosaic::Mosaic;
use crate::engine::document::object::Colour;
use crate::engine::geometry::Frame;
use image::RgbaImage;
use std::sync::Arc;

/// The capture under its masks. What reads the picture to show it elsewhere, or
/// to choose a colour, reads this one: a hidden pixel would leak through it.
pub struct Masked<'a> {
    pub picture: &'a RgbaImage,
    /// In their order: the last one is above the others.
    pub mosaics: &'a [Arc<Mosaic>],
}

/// Enough pixels to know what a part of the picture looks like.
const SAMPLES: usize = 2048;

impl Masked<'_> {
    pub fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        let above = self.mosaics.iter().rev();
        match above.into_iter().find(|mosaic| mosaic.frame.contains(x, y)) {
            Some(mosaic) => {
                let [red, green, blue] = mosaic.tint(x, y).0;
                [red, green, blue, 255]
            }
            None => self.picture.get_pixel(x, y).0,
        }
    }

    /// The masks that hide something in `part`.
    pub fn mosaics_in(&self, part: Frame) -> Vec<Arc<Mosaic>> {
        self.mosaics
            .iter()
            .filter(|mosaic| !mosaic.frame.intersection(part).is_empty())
            .cloned()
            .collect()
    }

    /// Some pixels of `part`, spread over it.
    pub fn samples(&self, part: Frame) -> impl Iterator<Item = (u32, u32)> + use<> {
        let count = part.width as usize * part.height as usize;
        (part.y..part.bottom())
            .flat_map(move |y| (part.x..part.right()).map(move |x| (x, y)))
            // An odd step does not fall in the same columns at each row.
            .step_by(count.div_ceil(SAMPLES) | 1)
    }

    /// The brightness of the ground of `part`, from 0 to 1: the one in the middle
    /// when they are sorted, so that the letters on it do not count. Where there
    /// is nothing to see, it is white.
    pub fn brightness(&self, part: Frame) -> f32 {
        let mut seen: Vec<_> = self
            .samples(part)
            .map(|(x, y)| self.pixel(x, y))
            .filter(|[_, _, _, alpha]| *alpha > 0)
            .map(|[red, green, blue, _]| Colour([red, green, blue]).luminance())
            .collect();
        if seen.is_empty() {
            return 1.0;
        }
        let middle = seen.len() / 2;
        *seen.select_nth_unstable_by(middle, f32::total_cmp).1
    }
}
