//! Laying an object on the pixels.

use super::mosaic::Mosaic;
use super::text::{Glyph, GlyphInk};
use crate::engine::document::arrow::Arrow;
use crate::engine::document::object::Colour;
use crate::engine::geometry::Frame;
use iced::{Point, Rectangle};
use tiny_skia::{
    FillRule, LineCap, LineJoin, Paint, Path, PathBuilder, PixmapMut, Stroke, Transform,
};

/// The roundness of a rectangle's corners, in thicknesses of its line.
const ROUNDNESS: f32 = 1.5;
/// The distance from an end of a quarter circle to its control point, for a
/// radius of 1.
const QUARTER: f32 = 0.552_284_8;

/// The filled shape of an arrow: a single one, so that its head and its line
/// do not show where they cross.
pub fn arrow(arrow: Arrow, stroke: f32) -> Option<Path> {
    let mut path = PathBuilder::new();
    path.move_to(arrow.from.x, arrow.from.y);
    path.quad_to(arrow.bend.x, arrow.bend.y, arrow.to.x, arrow.to.y);
    let [left, right] = arrow.head(stroke);
    path.move_to(left.x, left.y);
    path.line_to(arrow.to.x, arrow.to.y);
    path.line_to(right.x, right.y);
    stroked(&path.finish()?, stroke)
}

pub fn rectangle(area: Rectangle, stroke: f32) -> Option<Path> {
    let (left, top) = (area.x, area.y);
    let (right, bottom) = (area.x + area.width, area.y + area.height);
    let radius = (stroke * ROUNDNESS)
        .min(area.width / 2.0)
        .min(area.height / 2.0);
    let rest = radius * (1.0 - QUARTER);

    let mut path = PathBuilder::new();
    path.move_to(left + radius, top);
    path.line_to(right - radius, top);
    path.cubic_to(right - rest, top, right, top + rest, right, top + radius);
    path.line_to(right, bottom - radius);
    path.cubic_to(
        right,
        bottom - rest,
        right - rest,
        bottom,
        right - radius,
        bottom,
    );
    path.line_to(left + radius, bottom);
    path.cubic_to(
        left + rest,
        bottom,
        left,
        bottom - rest,
        left,
        bottom - radius,
    );
    path.line_to(left, top + radius);
    path.cubic_to(left, top + rest, left + rest, top, left + radius, top);
    path.close();
    stroked(&path.finish()?, stroke)
}

pub fn circle(centre: Point, radius: f32) -> Option<Path> {
    PathBuilder::from_circle(centre.x, centre.y, radius)
}

fn stroked(path: &Path, width: f32) -> Option<Path> {
    let stroke = Stroke {
        width,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Stroke::default()
    };
    path.stroke(&stroke, 1.0)
}

/// Lays `path` on `layer`, which shows `frame` of the picture.
pub fn fill(layer: &mut PixmapMut, frame: Frame, path: &Path, colour: Colour) {
    let [red, green, blue] = colour.0;
    let mut paint = Paint::default();
    paint.set_color_rgba8(red, green, blue, 255);
    let shift = Transform::from_translate(-(frame.x as f32), -(frame.y as f32));
    layer.fill_path(path, &paint, FillRule::Winding, shift, None);
}

pub fn mosaic(layer: &mut PixmapMut, frame: Frame, mosaic: &Mosaic) {
    cover(layer.data_mut(), frame, mosaic);
}

/// Replaces the pixels under `mosaic`, in a picture of `frame`. They are
/// overwritten and not mixed: nothing is left of them.
pub fn cover(pixels: &mut [u8], frame: Frame, mosaic: &Mosaic) {
    let common = frame.intersection(mosaic.frame);
    for y in common.y..common.bottom() {
        let start = ((y - frame.y) * frame.width + common.x - frame.x) as usize * 4;
        let row = &mut pixels[start..start + common.width as usize * 4];
        for (x, pixel) in (common.x..).zip(row.as_chunks_mut::<4>().0) {
            let [red, green, blue] = mosaic.tint(x, y).0;
            *pixel = [red, green, blue, 255];
        }
    }
}

pub fn glyph(layer: &mut PixmapMut, frame: Frame, glyph: &Glyph) {
    let [left, top] = [
        i64::from(glyph.x) - i64::from(frame.x),
        i64::from(glyph.y) - i64::from(frame.y),
    ];
    let columns = (-left).max(0)..i64::from(glyph.width).min(i64::from(frame.width) - left);
    let rows = (-top).max(0)..i64::from(glyph.height).min(i64::from(frame.height) - top);
    let pixels = layer.data_mut().as_chunks_mut::<4>().0;
    for row in rows {
        for column in columns.clone() {
            let source = (row * i64::from(glyph.width) + column) as usize;
            let over = match &glyph.ink {
                GlyphInk::Plain { cover, colour } => {
                    let [red, green, blue] = colour.0;
                    premultiplied([red, green, blue, cover[source]])
                }
                GlyphInk::Coloured(colours) => premultiplied(colours.as_chunks::<4>().0[source]),
            };
            let target = (top + row) * i64::from(frame.width) + left + column;
            let pixel = &mut pixels[target as usize];
            let through = 255 - over[3];
            *pixel = std::array::from_fn(|channel| {
                over[channel].saturating_add(share(pixel[channel], through))
            });
        }
    }
}

fn premultiplied([red, green, blue, alpha]: [u8; 4]) -> [u8; 4] {
    [
        share(red, alpha),
        share(green, alpha),
        share(blue, alpha),
        alpha,
    ]
}

/// `value` times `part` out of 255.
fn share(value: u8, part: u8) -> u8 {
    ((u32::from(value) * u32::from(part) + 127) / 255) as u8
}

/// Lays the drawn objects on the pixels of the picture. A pixel without any
/// object over it keeps its exact value, transparent or not.
pub fn compose(pixels: &mut [u8], layer: &[u8]) {
    let layer = layer.as_chunks::<4>().0;
    for (below, above) in pixels.as_chunks_mut::<4>().0.iter_mut().zip(layer) {
        match above[3] {
            0 => {}
            255 => *below = *above,
            cover => {
                let through = u32::from(255 - cover) * u32::from(below[3]);
                let alpha = u32::from(cover) * 255 + through;
                for channel in 0..3 {
                    let sum =
                        u32::from(above[channel]) * 255 * 255 + u32::from(below[channel]) * through;
                    below[channel] = ((sum + alpha / 2) / alpha).min(255) as u8;
                }
                below[3] = ((alpha + 127) / 255) as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn composing_keeps_what_is_not_covered_and_mixes_the_rest() {
        let mut pixels = [
            [10, 20, 30, 40],
            [10, 20, 30, 255],
            [200, 100, 0, 255],
            [200, 100, 0, 0],
        ]
        .concat();
        // Premultiplied: half of white.
        let layer = [[0; 4], [9, 8, 7, 255], [128; 4], [128; 4]].concat();
        compose(&mut pixels, &layer);
        assert_eq!(
            pixels,
            [
                [10, 20, 30, 40],
                [9, 8, 7, 255],
                [228, 178, 128, 255],
                [255, 255, 255, 128],
            ]
            .concat()
        );
    }
}
