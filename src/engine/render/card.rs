//! A finished capture as a photo: a white frame, wider below, with a caption.

use super::text;
use crate::engine::document::object::Colour;
use iced::{Font, Point};
use image::{RgbaImage, imageops};
use tiny_skia::{FillRule, Paint, Path, PathBuilder, Pixmap, Rect, Transform};

/// The picture inside the border, in points.
pub const PICTURE: (u32, u32) = (150, 90);
/// Around the photo, for its shadow.
pub const MARGIN: u32 = 8;
const BORDER: f32 = 9.0;
/// Under the picture, where the caption is.
const BELOW: f32 = 29.0;
const INK: Colour = Colour([0x44; 3]);
/// The middle of the caption, from the end of the picture.
const CAPTION: f32 = 15.5;
const CAPTION_SIZE: f32 = 12.0;

/// How large a point is on a photo of this whole picture, so that its border
/// looks the same as the one of a small photo.
pub fn unit_for((width, height): (u32, u32)) -> f32 {
    let area = |(width, height): (u32, u32)| width as f32 * height as f32;
    (area((width, height)) / area(PICTURE)).sqrt().max(1.0)
}

/// Where the parts of a photo are, in its pixels.
pub struct Parts {
    pub width: u32,
    pub height: u32,
    /// The space around it, for its shadow.
    pub margin: u32,
    border: u32,
    /// The middle of the caption, from the top.
    pub caption: f32,
    pub caption_size: f32,
}

impl Parts {
    /// Of a photo whose picture has this size, `unit` pixels in a point.
    pub fn new((width, height): (u32, u32), unit: f32) -> Self {
        let pixels = |points: f32| (points * unit).round() as u32;
        let (margin, border) = (pixels(MARGIN as f32), pixels(BORDER));
        let top = margin + border + height;
        Self {
            width: width + 2 * (border + margin),
            height: top + pixels(BELOW) + margin,
            margin,
            border,
            caption: top as f32 + CAPTION * unit,
            caption_size: CAPTION_SIZE * unit,
        }
    }
}

/// `picture` in its white frame, `unit` pixels in a point. A caption that is
/// too long for it is written smaller.
pub fn card(picture: &RgbaImage, caption: &str, font: Font, unit: f32) -> RgbaImage {
    let parts = Parts::new(picture.dimensions(), unit);
    let mut card = Pixmap::new(parts.width, parts.height).expect("a photo has a size");
    let (left, top) = (parts.margin as f32, parts.margin as f32);
    let (right, bottom) = (parts.width as f32 - left, parts.height as f32 - top);

    // A soft shadow, or a white photo would be lost on a white picture.
    // Many thin ones, so that no step shows between them.
    for spread in (1..=16).rev().map(|step| step as f32 * 0.4) {
        fill(
            &mut card,
            &rounded(
                left - spread * 0.6 * unit,
                top - spread * 0.4 * unit,
                right + spread * 0.6 * unit,
                bottom + spread * unit,
                (3.0 + spread) * unit,
            ),
            [0, 0, 0, 6],
        );
    }
    let paper = rounded(left, top, right, bottom, 3.0 * unit);
    fill(&mut card, &paper, [255; 4]);

    // Opaque now where the picture and the caption go, so there is nothing to
    // convert from the premultiplied colours of tiny-skia.
    let mut photo =
        RgbaImage::from_raw(card.width(), card.height(), straight(&card)).expect("the same size");
    let corner = i64::from(parts.margin + parts.border);
    imageops::overlay(&mut photo, picture, corner, corner);

    let middle = Point::new(parts.width as f32 / 2.0, parts.caption);
    let room = right - left - 2.0 * parts.border as f32;
    let long = text::line(caption, font, parts.caption_size, Point::ORIGIN, INK).1;
    let size = parts.caption_size * (room / long.max(1.0)).min(1.0);
    for glyph in text::centred(caption, font, size, middle, INK) {
        write(&mut photo, &glyph);
    }
    photo
}

/// Writes white words around `middle`, on a picture that is opaque.
pub fn write_on(picture: &mut RgbaImage, words: &str, font: Font, size: f32, middle: Point) {
    for glyph in text::centred(words, font, size, middle, Colour::WHITE) {
        write(picture, &glyph);
    }
}

pub(super) fn rounded(left: f32, top: f32, right: f32, bottom: f32, radius: f32) -> Path {
    let mut path = PathBuilder::new();
    path.move_to(left + radius, top);
    path.line_to(right - radius, top);
    path.quad_to(right, top, right, top + radius);
    path.line_to(right, bottom - radius);
    path.quad_to(right, bottom, right - radius, bottom);
    path.line_to(left + radius, bottom);
    path.quad_to(left, bottom, left, bottom - radius);
    path.line_to(left, top + radius);
    path.quad_to(left, top, left + radius, top);
    path.close();
    path.finish().unwrap_or_else(|| {
        PathBuilder::from_rect(Rect::from_xywh(0.0, 0.0, 1.0, 1.0).expect("a unit square"))
    })
}

pub(super) fn fill(target: &mut Pixmap, path: &Path, [red, green, blue, alpha]: [u8; 4]) {
    let mut paint = Paint {
        anti_alias: true,
        ..Paint::default()
    };
    paint.set_color_rgba8(red, green, blue, alpha);
    target.fill_path(path, &paint, FillRule::Winding, Transform::identity(), None);
}

pub(super) fn straight(pixels: &Pixmap) -> Vec<u8> {
    pixels
        .pixels()
        .iter()
        .flat_map(|pixel| {
            let color = pixel.demultiply();
            [color.red(), color.green(), color.blue(), color.alpha()]
        })
        .collect()
}

/// Lays a letter on pixels that are opaque, or nearly.
pub(super) fn write(photo: &mut RgbaImage, glyph: &text::Glyph) {
    for rank in 0..glyph.width * glyph.height {
        let [red, green, blue, cover] = match &glyph.ink {
            text::GlyphInk::Plain { cover, colour } => {
                let [red, green, blue] = colour.0;
                [red, green, blue, cover[rank as usize]]
            }
            text::GlyphInk::Coloured(pixels) => pixels.as_chunks::<4>().0[rank as usize],
        };
        let x = glyph.x + (rank % glyph.width) as i32;
        let y = glyph.y + (rank / glyph.width) as i32;
        let (Ok(x), Ok(y)) = (u32::try_from(x), u32::try_from(y)) else {
            continue;
        };
        if let Some(pixel) = photo.get_pixel_mut_checked(x, y) {
            for (channel, ink) in pixel.0.iter_mut().zip([red, green, blue]) {
                let (paper, cover) = (u32::from(*channel), u32::from(cover));
                *channel = ((paper * (255 - cover) + u32::from(ink) * cover) / 255) as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_photo_has_its_picture_its_border_and_its_caption() {
        let picture = RgbaImage::from_pixel(300, 180, image::Rgba([200, 30, 40, 255]));
        let font = text::annotation_font();
        let photo = card(&picture, "14:07", font, 2.0);
        let at = |x: u32, y: u32| photo.get_pixel((x + MARGIN) * 2, (y + MARGIN) * 2).0;

        assert_eq!(photo.dimensions(), (368, 288));
        assert_eq!(at(84, 50), [200, 30, 40, 255]);
        assert_eq!(at(4, 60), [255; 4]);
        assert_eq!(photo.get_pixel(0, 0).0[3], 0, "nothing around the shadow");
        let caption = (60..110).flat_map(|x| (104..125).map(move |y| (x, y)));
        assert!(caption.into_iter().any(|(x, y)| at(x, y)[0] < 120));
    }
    #[test]
    fn a_whole_capture_has_the_frame_of_a_small_photo() {
        let font = text::annotation_font();
        for (width, height) in [(1500, 900), (500, 40), (300, 4000)] {
            let picture = RgbaImage::from_pixel(width, height, image::Rgba([9, 99, 9, 255]));
            let unit = unit_for((width, height));
            let words = "a line that is a lot longer than the picture is wide";
            let photo = card(&picture, words, font, unit);
            let parts = Parts::new((width, height), unit);
            let corner = parts.margin + parts.border;
            assert_eq!(photo.dimensions(), (parts.width, parts.height));
            // Every pixel of the picture is there, as it was.
            let inside = imageops::crop_imm(&photo, corner, corner, width, height);
            assert!(inside.to_image() == picture, "{width}");
            // Nothing is written on the shadow, nor outside of the frame.
            let row = parts.caption as u32;
            let written: Vec<_> = (0..parts.width)
                .filter(|x| {
                    let [red, .., alpha] = photo.get_pixel(*x, row).0;
                    alpha == 255 && red < 200
                })
                .collect();
            let (first, last) = (written[0], written[written.len() - 1]);
            assert!(first >= corner && last <= parts.width - corner, "{width}");
        }
        assert_eq!(unit_for((1500, 900)), 10.0);
    }
}
