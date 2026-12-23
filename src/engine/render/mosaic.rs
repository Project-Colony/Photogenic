//! The squares that replace what a mask hides.
//!
//! An average of the hidden pixels can be turned back into the text it came
//! from. So these squares are invented: their tints come from the pixels just
//! outside the mask, and from chance. A pixel that another mask hides, or that
//! the crop removes, is never read either.

use crate::engine::document::object::{Colour, Mask};
use crate::engine::geometry::Frame;
use image::RgbaImage;

#[derive(Debug, Clone, PartialEq)]
pub struct Mosaic {
    pub frame: Frame,
    columns: u32,
    rows: u32,
    tints: Vec<Colour>,
}

/// The size of a square, in points.
const CELLS: std::ops::RangeInclusive<f32> = 8.0..=32.0;
/// How far from the mask the colours are taken, in pixels.
const BORDER: u32 = 4;
/// Enough pixels to know the colours around a mask of any size.
const SAMPLES: usize = 2048;
/// How far a square goes from the average towards the pixel it was dealt.
const PULL: f32 = 0.35;
/// How much lighter or darker it can be, so that a plain ground shows squares.
const CONTRAST: f32 = 16.0;
const NOTHING_AROUND: [f32; 3] = [128.0; 3];

impl Mosaic {
    /// The whole of `mask` in one colour.
    pub fn block(mask: &Mask, picture: &RgbaImage, colour: Colour) -> Self {
        Self {
            frame: mask.frame(Frame::new(0, 0, picture.width(), picture.height())),
            columns: 1,
            rows: 1,
            tints: vec![colour],
        }
    }

    /// The squares of `mask`. `hidden` has the frame of every mask, this one
    /// included, and `visible` what the crop leaves of the picture.
    pub fn new(
        mask: &Mask,
        picture: &RgbaImage,
        scale: f32,
        visible: Frame,
        hidden: &[Frame],
    ) -> Self {
        let whole = Frame::new(0, 0, picture.width(), picture.height());
        let frame = mask.frame(whole);
        let shortest = frame.width.min(frame.height) as f32;
        let cell = (shortest / 2.0).clamp(CELLS.start() * scale, CELLS.end() * scale);
        // Whole squares only, a little wider or narrower than asked.
        let squares_in = |side: u32| (side as f32 / cell).round().max(1.0) as u32;
        let (columns, rows) = (squares_in(frame.width), squares_in(frame.height));

        let around = colours_around(frame, picture, visible, hidden);
        let average = if around.is_empty() {
            NOTHING_AROUND
        } else {
            let sum = around.iter().fold([0.0; 3], |sum, colour| {
                [0, 1, 2].map(|channel| sum[channel] + colour[channel])
            });
            sum.map(|channel| channel / around.len() as f32)
        };

        let mut chance = Chance(mask.seed);
        let tints = (0..columns * rows)
            .map(|_| {
                let dealt = match around.len() {
                    0 => average,
                    count => around[(chance.share() * count as f32) as usize % count],
                };
                let light = (chance.share() * 2.0 - 1.0) * CONTRAST;
                Colour([0, 1, 2].map(|channel| {
                    let pulled = average[channel] + (dealt[channel] - average[channel]) * PULL;
                    (pulled + light).round().clamp(0.0, 255.0) as u8
                }))
            })
            .collect();
        Self {
            frame,
            columns,
            rows,
            tints,
        }
    }

    /// The tint of a pixel inside [`Self::frame`].
    pub fn tint(&self, x: u32, y: u32) -> Colour {
        let place = |along: u32, squares: u32, side: u32| {
            (u64::from(along) * u64::from(squares) / u64::from(side)) as u32
        };
        let column = place(x - self.frame.x, self.columns, self.frame.width);
        let row = place(y - self.frame.y, self.rows, self.frame.height);
        self.tints[(row * self.columns + column) as usize]
    }
}

/// The pixels of the ring around `frame` that the finished picture shows.
fn colours_around(
    frame: Frame,
    picture: &RgbaImage,
    visible: Frame,
    hidden: &[Frame],
) -> Vec<[f32; 3]> {
    let left = frame.x.saturating_sub(BORDER);
    let top = frame.y.saturating_sub(BORDER);
    let ring = Frame::new(
        left,
        top,
        frame.right() + BORDER - left,
        frame.bottom() + BORDER - top,
    )
    .intersection(visible);

    let rows = [
        Frame::new(ring.x, ring.y, ring.width, frame.y.saturating_sub(ring.y)),
        Frame::new(
            ring.x,
            frame.bottom(),
            ring.width,
            ring.bottom().saturating_sub(frame.bottom()),
        ),
        Frame::new(
            ring.x,
            frame.y,
            frame.x.saturating_sub(ring.x),
            frame.height,
        ),
        Frame::new(
            frame.right(),
            frame.y,
            ring.right().saturating_sub(frame.right()),
            frame.height,
        ),
    ]
    .map(|part| part.intersection(ring));
    let count: usize = rows
        .iter()
        .map(|part| part.width as usize * part.height as usize)
        .sum();

    rows.iter()
        .flat_map(|part| {
            (part.y..part.bottom()).flat_map(|y| (part.x..part.right()).map(move |x| (x, y)))
        })
        .step_by(count.div_ceil(SAMPLES).max(1))
        .filter(|(x, y)| !hidden.iter().any(|frame| frame.contains(*x, *y)))
        .map(|(x, y)| picture.get_pixel(x, y).0)
        // The colour of a transparent pixel is not seen, so it means nothing.
        .filter(|[_, _, _, alpha]| *alpha > 0)
        .map(|[red, green, blue, _]| [red, green, blue].map(f32::from))
        .collect()
}

/// SplitMix64: the same draws for the same seed, on every system.
struct Chance(u64);

impl Chance {
    /// From 0 to 1.
    fn share(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        mixed ^= mixed >> 31;
        (mixed >> 40) as f32 / (1_u32 << 24) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::document::object::Cover;
    use crate::engine::geometry::between;
    use iced::Point;
    use image::Rgba;

    fn mosaic(picture: &RgbaImage, area: (f32, f32, f32, f32), visible: Frame) -> Mosaic {
        let mask = Mask {
            area: between(Point::new(area.0, area.1), Point::new(area.2, area.3)),
            cover: Cover::Squares,
            seed: 7,
        };
        let whole = Frame::new(0, 0, picture.width(), picture.height());
        Mosaic::new(&mask, picture, 1.0, visible, &[mask.frame(whole)])
    }

    #[test]
    fn a_plain_ground_still_shows_squares_close_to_it() {
        let picture = RgbaImage::from_pixel(300, 100, Rgba([200, 120, 60, 255]));
        let mosaic = mosaic(
            &picture,
            (20.0, 20.0, 212.0, 68.0),
            Frame::new(0, 0, 300, 100),
        );
        assert_eq!((mosaic.columns, mosaic.rows), (8, 2), "as in the mock-up");
        assert_eq!(mosaic.tints.len(), 16);
        let mut tints = mosaic.tints.clone();
        tints.dedup();
        assert!(tints.len() > 10, "the squares can be told apart");
        for Colour([red, green, blue]) in mosaic.tints {
            assert!(red.abs_diff(200) <= 16 && green.abs_diff(120) <= 16);
            assert!(blue.abs_diff(60) <= 16);
        }
    }

    #[test]
    fn a_mask_with_nothing_visible_around_is_grey() {
        let picture = RgbaImage::from_pixel(100, 100, Rgba([255, 0, 0, 255]));
        let whole = Frame::new(0, 0, 100, 100);
        for mosaic in [
            mosaic(&picture, (0.0, 0.0, 100.0, 100.0), whole),
            mosaic(
                &picture,
                (10.0, 10.0, 60.0, 60.0),
                Frame::new(10, 10, 50, 50),
            ),
        ] {
            for Colour([red, green, blue]) in mosaic.tints {
                assert!(red == green && green == blue && red.abs_diff(128) <= 16);
            }
        }
    }

    #[test]
    fn a_mask_of_one_pixel_and_a_huge_one_work() {
        let picture = RgbaImage::from_pixel(4000, 3000, Rgba([10, 20, 30, 255]));
        let whole = Frame::new(0, 0, 4000, 3000);
        let small = mosaic(&picture, (5.2, 5.2, 5.4, 5.4), whole);
        assert_eq!(small.frame, Frame::new(5, 5, 1, 1));
        small.tint(5, 5);
        let large = mosaic(&picture, (1.0, 1.0, 3999.0, 2999.0), whole);
        large.tint(3998, 2998);
    }

    #[test]
    fn the_draws_are_spread_from_0_to_1() {
        let mut chance = Chance(1);
        let draws: Vec<_> = (0..10_000).map(|_| chance.share()).collect();
        assert!(draws.iter().all(|share| (0.0..1.0).contains(share)));
        let average = draws.iter().sum::<f32>() / 10_000.0;
        assert!((average - 0.5).abs() < 0.02, "{average}");
    }
}
