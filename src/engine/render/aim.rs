//! What helps the hand to aim: the loupe, and the small labels that follow the
//! pointer. They are pictures, so that a window of iced and a bare surface of
//! the desktop show the same.

use super::card::{fill, rounded, straight, write};
use super::text;
use crate::engine::document::object::Colour;
use crate::engine::geometry::Pixel;
use iced::{Font, Point};
use image::{Rgba, RgbaImage};
use tiny_skia::Pixmap;

/// How many times the loupe enlarges, in points for one pixel.
const ENLARGED: u32 = 8;
/// The pixels across the loupe. Odd: one of them is in the middle.
const ACROSS: u32 = 17;
const RADIUS: f32 = (ENLARGED * ACROSS) as f32 / 2.0;
/// Around the loupe, for its ring.
const RING: f32 = 3.0;
const MARGIN: f32 = RING + 1.5;
const LABEL_GAP: f32 = 5.0;
/// The size of the letters of a label, and its height.
const LETTERS: f32 = 12.0;
const LABEL: f32 = 24.0;

/// The colours and the letters of the bar.
#[derive(Debug, Clone, Copy)]
pub struct Glass {
    pub ground: [u8; 4],
    pub ink: Colour,
    pub muted: Colour,
    pub font: Font,
    pub bold: Font,
    pub warning: Colour,
    pub accent: Colour,
    pub on_accent: Colour,
    /// Pixels in a point of the screen.
    pub pixels: f32,
    /// The same for a point of the text, which can be larger.
    pub scale: f32,
}

/// `#3C334F`.
pub fn hex([red, green, blue, _]: [u8; 4]) -> String {
    format!("#{red:02X}{green:02X}{blue:02X}")
}

/// The pixels around `at`, enlarged, with the one in the middle outlined and
/// its colour written under them, then `words`. `seen` gives the colour of a
/// pixel, and nothing outside of every screen.
pub fn loupe(
    seen: impl Fn(Pixel) -> Option<[u8; 4]>,
    at: Pixel,
    words: Option<&str>,
    glass: &Glass,
) -> RgbaImage {
    let scale = glass.scale;
    let side = |points: f32| (points * scale).ceil() as u32;
    let half = (ACROSS / 2) as i32;
    let across = 0..ACROSS as i32;
    let cells: Vec<_> = across
        .clone()
        .flat_map(|y| across.clone().map(move |x| at.plus(x - half, y - half)))
        .map(seen)
        .collect();
    let colour = cells[cells.len() / 2];
    let hex = colour.map_or_else(|| "-".to_string(), hex);
    let label = match words {
        Some(words) => label(&[(words, true), (&hex, false)], colour, glass),
        None => label(&[(&hex, true)], colour, glass),
    };

    let middle = RADIUS + MARGIN;
    let disc = side(2.0 * middle);
    let below = disc + side(LABEL_GAP);
    let mut picture = RgbaImage::new(disc.max(label.width()), below + label.height());
    let left = (picture.width() - disc) / 2;
    for (x, y) in (0..disc).flat_map(|y| (0..disc).map(move |x| (x, y))) {
        let place = |pixel: u32| (pixel as f32 + 0.5) / scale - middle;
        let (x_points, y_points) = (place(x), place(y));
        let distance = x_points.hypot(y_points);
        // How much of this pixel is within a radius: a smooth edge.
        let within = |radius: f32| ((radius - distance) * scale + 0.5).clamp(0.0, 1.0);
        if within(RADIUS + MARGIN) == 0.0 {
            continue;
        }
        let cell = |points: f32| {
            let along = (points + RADIUS) / ENLARGED as f32;
            let index = along.floor().clamp(0.0, (ACROSS - 1) as f32);
            // From the nearest edge of the cell, in points.
            let edge = (along - index).min(index + 1.0 - along) * ENLARGED as f32;
            (index as usize, edge)
        };
        let ((column, x_edge), (row, y_edge)) = (cell(x_points), cell(y_points));
        let colour = cells[row * ACROSS as usize + column];
        let mut ink = colour.map_or(glass.ground, |[red, green, blue, _]| {
            [red, green, blue, 255]
        });
        // Between two cells, a line that can hardly be seen.
        if x_edge.min(y_edge) * scale < 0.5 {
            ink = mixed(ink, [0, 0, 0], 0.14);
        }
        let from_middle = x_points.abs().max(y_points.abs()) - ENLARGED as f32 / 2.0;
        if (0.0..1.5).contains(&from_middle) {
            ink = [255; 4];
        } else if (1.5..2.5).contains(&from_middle) {
            ink = mixed(ink, [0, 0, 0], 0.55);
        }
        let ring = 1.0 - within(RADIUS);
        ink = mixed(ink, [255; 3], ring);
        // A dark line outside, for a white page.
        let halo = 1.0 - within(RADIUS + RING);
        ink = mixed(ink, [0, 0, 0], halo);
        let shown = within(RADIUS + RING) + 0.35 * (within(middle) - within(RADIUS + RING));
        let alpha = (shown * 255.0).round() as u8;
        picture.put_pixel(left + x, y, Rgba([ink[0], ink[1], ink[2], alpha]));
    }
    let x = (picture.width() - label.width()) / 2;
    image::imageops::replace(&mut picture, &label, x.into(), below.into());
    picture
}

fn mixed(ink: [u8; 4], other: [u8; 3], part: f32) -> [u8; 4] {
    let mix = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * part).round() as u8;
    [
        mix(ink[0], other[0]),
        mix(ink[1], other[1]),
        mix(ink[2], other[2]),
        ink[3],
    ]
}

/// Words on a pill of dark glass, each with whether it is the one that counts.
/// `swatch` is a colour to show before them.
pub fn label(words: &[(&str, bool)], swatch: Option<[u8; 4]>, glass: &Glass) -> RgbaImage {
    let scale = glass.scale;
    let (side, gap) = (11.0 * scale, 8.0 * scale);
    let size = (LETTERS * scale).round();
    let height = (LABEL * scale).round();
    // The middle of the letters, not of their line, is in the middle.
    let top = (height - size * text::LINE_HEIGHT) / 2.0;
    let mut x = side;
    let dot = swatch.map(|colour| {
        let radius = 4.5 * scale;
        let dot = (x + radius, radius, colour);
        x += 2.0 * radius + gap * 0.75;
        dot
    });
    let mut glyphs = Vec::new();
    for (index, (words, counts)) in words.iter().enumerate() {
        let (font, ink) = if *counts {
            (glass.bold, glass.ink)
        } else {
            (glass.font, glass.muted)
        };
        let (line, width) = text::line(words, font, size, Point::new(x, top), ink);
        glyphs.extend(line);
        x += width + if index + 1 < words.len() { gap } else { side };
    }

    let (width, height) = (x.ceil() as u32, height as u32);
    let mut pill = Pixmap::new(width.max(1), height.max(1)).expect("a label has a size");
    let (right, bottom) = (width as f32, height as f32);
    let shape = rounded(0.0, 0.0, right, bottom, bottom / 2.0);
    fill(&mut pill, &shape, glass.ground);
    if let Some((x, radius, colour)) = dot {
        let middle = bottom / 2.0;
        let round = |radius: f32| {
            rounded(
                x - radius,
                middle - radius,
                x + radius,
                middle + radius,
                radius,
            )
        };
        fill(
            &mut pill,
            &round(radius + scale.min(1.0)),
            [255, 255, 255, 120],
        );
        fill(
            &mut pill,
            &round(radius),
            [colour[0], colour[1], colour[2], 255],
        );
    }
    let mut pill = RgbaImage::from_raw(width, height, straight(&pill)).expect("the same size");
    for glyph in &glyphs {
        write(&mut pill, glyph);
    }
    pill
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn glass(scale: f32) -> Glass {
        text::load_fonts();
        Glass {
            ground: [13, 20, 16, 242],
            ink: Colour::WHITE,
            muted: Colour([190; 3]),
            font: colony_ui::ui_font(),
            bold: text::annotation_font(),
            warning: Colour([240, 120, 110]),
            accent: Colour::GREEN,
            on_accent: Colour::WHITE,
            pixels: scale,
            scale,
        }
    }

    /// Each pixel of the screen has a colour of its own here, so that one
    /// pixel too far would be seen.
    fn colour_of(pixel: Pixel) -> Option<[u8; 4]> {
        (pixel.x >= 0).then_some([pixel.x as u8, pixel.y as u8, 7, 255])
    }

    #[test]
    fn the_loupe_shows_the_pixels_where_they_are() {
        for scale in [1.0, 1.25, 2.0] {
            let picture = loupe(colour_of, Pixel::new(100, 60), None, &glass(scale));
            // The middle of a cell, counted from the one in the middle.
            let cell = |x: i32, y: i32| {
                let along = |index: i32| {
                    let points = RADIUS + MARGIN + (index * ENLARGED as i32) as f32;
                    (points * scale) as u32
                };
                picture.get_pixel(along(x), along(y)).0
            };
            assert_eq!(cell(0, 0), [100, 60, 7, 255], "at {scale}");
            assert_eq!(cell(3, -2), [103, 58, 7, 255]);
            assert_eq!(cell(-5, 4), [95, 64, 7, 255]);
            assert_eq!(picture.get_pixel(0, 0).0[3], 0, "it is round");
            // The outline is around the pixel, never on it.
            let edge = ((RADIUS + MARGIN + ENLARGED as f32 / 2.0 + 0.75) * scale) as u32;
            let middle = ((RADIUS + MARGIN) * scale) as u32;
            assert_eq!(picture.get_pixel(edge, middle).0, [255; 4]);
        }
    }

    #[test]
    fn outside_of_the_screens_there_is_no_colour() {
        let picture = loupe(colour_of, Pixel::new(1, 60), None, &glass(1.0));
        let middle = (RADIUS + MARGIN) as u32;
        assert_eq!(picture.get_pixel(middle, middle).0, [1, 60, 7, 255]);
        let outside = picture.get_pixel(middle - 4 * ENLARGED, middle).0;
        assert_eq!(outside[..3], [13, 20, 16]);
    }

    /// The words can be wider than the disc, which stays in the middle.
    #[test]
    fn the_size_goes_under_the_loupe() {
        let at = Pixel::new(100, 60);
        let alone = loupe(colour_of, at, None, &glass(1.0));
        let wide = loupe(colour_of, at, Some("2560 x 1440"), &glass(1.0));
        assert!(wide.width() > alone.width());
        assert_eq!(wide.height(), alone.height());
        let left = (wide.width() - alone.width()) / 2;
        let middle = (RADIUS + MARGIN) as u32;
        assert_eq!(wide.get_pixel(left + middle, middle).0, [100, 60, 7, 255]);
    }

    #[test]
    fn a_colour_is_written_as_the_web_does() {
        assert_eq!(hex([60, 51, 79, 255]), "#3C334F");
        assert_eq!(hex([0, 0, 0, 0]), "#000000");
        let label = label(&[("#3C334F", true)], Some([60, 51, 79, 255]), &glass(1.0));
        let bright = label.pixels().filter(|pixel| pixel.0[1] > 200).count();
        assert!(bright > 60, "the letters are there");
    }
}
