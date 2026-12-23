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

    /// The average brightness of `part`, from 0 to 1. A transparent pixel counts
    /// as white.
    pub fn brightness(&self, part: Frame) -> f32 {
        let (sum, count) = self
            .samples(part)
            .map(|(x, y)| {
                let [red, green, blue, alpha] = self.pixel(x, y);
                let alpha = f32::from(alpha) / 255.0;
                Colour([red, green, blue]).luminance() * alpha + 1.0 - alpha
            })
            .fold((0.0, 0_u16), |(sum, count), seen| (sum + seen, count + 1));
        sum / f32::from(count.max(1))
    }
}
