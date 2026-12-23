//! A finished capture as a photo: a white border, wider below, with a caption.

use super::text;
use crate::engine::document::object::Colour;
use iced::{Font, Point};
use image::{RgbaImage, imageops};
use tiny_skia::{FillRule, Paint, Path, PathBuilder, Pixmap, Rect, Transform};

/// The picture inside the border, in points.
pub const PICTURE: (u32, u32) = (150, 90);
/// Around the photo, for its shadow.
pub const MARGIN: u32 = 8;
const WIDTH: u32 = 168;
const HEIGHT: u32 = 128;
const BORDER: u32 = 9;
const INK: Colour = Colour([0x44; 3]);
/// The middle of the caption, from the top.
const CAPTION: f32 = 114.5;
const CAPTION_SIZE: f32 = 12.0;

/// `picture` has the size of [`PICTURE`], `scale` times.
pub fn card(picture: &RgbaImage, caption: &str, font: Font, scale: u32) -> RgbaImage {
    let size = |points: u32| (points + 2 * MARGIN) * scale;
    let mut card = Pixmap::new(size(WIDTH), size(HEIGHT)).expect("a photo has a size");
    let at = |points: f32| (points + MARGIN as f32) * scale as f32;

    // A soft shadow, or a white photo would be lost on a white picture.
    // Many thin ones, so that no step shows between them.
    for spread in (1..=16).rev().map(|step| step as f32 * 0.4) {
        fill(
            &mut card,
            &rounded(
                at(-spread * 0.6),
                at(-spread * 0.4),
                at(WIDTH as f32 + spread * 0.6),
                at(HEIGHT as f32 + spread),
                (3.0 + spread) * scale as f32,
            ),
            [0, 0, 0, 6],
        );
    }
    let (right, bottom) = (at(WIDTH as f32), at(HEIGHT as f32));
    let paper = rounded(at(0.0), at(0.0), right, bottom, 3.0 * scale as f32);
    fill(&mut card, &paper, [255; 4]);

    // Opaque now where the picture and the caption go, so there is nothing to
    // convert from the premultiplied colours of tiny-skia.
    let mut photo =
        RgbaImage::from_raw(card.width(), card.height(), straight(&card)).expect("the same size");
    let corner = i64::from((BORDER + MARGIN) * scale);
    imageops::overlay(&mut photo, picture, corner, corner);

    let middle = Point::new(at(WIDTH as f32 / 2.0), at(CAPTION));
    for glyph in text::centred(caption, font, CAPTION_SIZE * scale as f32, middle, INK) {
        write(&mut photo, &glyph);
    }
    photo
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
    let text::GlyphInk::Plain { cover, colour } = &glyph.ink else {
        return;
    };
    for (index, cover) in cover.iter().enumerate() {
        let x = glyph.x + (index as u32 % glyph.width) as i32;
        let y = glyph.y + (index as u32 / glyph.width) as i32;
        if x < 0 || y < 0 {
            continue;
        }
        if let Some(pixel) = photo.get_pixel_mut_checked(x as u32, y as u32) {
            for (channel, ink) in pixel.0.iter_mut().zip(colour.0) {
                let (paper, cover) = (u32::from(*channel), u32::from(*cover));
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
        let photo = card(&picture, "14:07", font, 2);
        let at = |x: u32, y: u32| photo.get_pixel((x + MARGIN) * 2, (y + MARGIN) * 2).0;

        assert_eq!(photo.dimensions(), (368, 288));
        assert_eq!(at(84, 50), [200, 30, 40, 255]);
        assert_eq!(at(4, 60), [255; 4]);
        assert_eq!(photo.get_pixel(0, 0).0[3], 0, "nothing around the shadow");
        let caption = (60..110).flat_map(|x| (104..125).map(move |y| (x, y)));
        assert!(caption.into_iter().any(|(x, y)| at(x, y)[0] < 120));
    }
}
