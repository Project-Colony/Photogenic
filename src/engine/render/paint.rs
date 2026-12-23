//! Laying an object on the pixels.

use super::mosaic::Mosaic;
use super::text::{Glyph, GlyphInk};
use crate::engine::document::area::Area;
use crate::engine::document::arrow::Arrow;
use crate::engine::document::object::Colour;
use crate::engine::geometry::Frame;
use iced::{Point, Rectangle};
use tiny_skia::{
    FillRule, LineCap, LineJoin, Mask, Paint, Path, PathBuilder, PathSegment, PixmapMut, Rect,
    Stroke, Transform,
};

/// An edge is not needed from the first contrast, and is whole under the
/// second one: 3 is the least that a drawing needs (WCAG 2, 1.4.11).
const EDGE_CONTRASTS: (f32, f32) = (3.0, 1.5);
const EDGE_STRENGTH: f32 = 0.7;
/// The above is for a light ground, from none to all of the edge: elsewhere the
/// colours of the bar are far enough from it, and an edge would look like dirt.
const LIGHT_GROUNDS: (f32, f32) = (0.25, 0.5);
/// On any other ground, an edge is for the shapes that have its very colour.
const SAME_COLOUR: (f32, f32) = (1.7, 1.25);
/// How much of the way around a shape has to be so for an edge, and for a whole
/// one. It then goes all the way around: one that starts and stops along a shape
/// would look broken. Lines of letters cover a fifth of a page, and are not what
/// a shape gets lost on.
const LOST: (f32, f32) = (0.2, 0.35);
/// Such a shape gets a light edge if it is darker than this.
const DARK_INK: f32 = 0.3;

/// The roundness of a rectangle's corners, in thicknesses of its line.
const ROUNDNESS: f32 = 1.5;
/// The distance from an end of a quarter circle to its control point, for a
/// radius of 1.
const QUARTER: f32 = 0.552_284_8;

/// The filled shape of an arrow: a single one, so that its head and its line
/// do not show where they cross. `edge` widens it on each side.
pub fn arrow(arrow: Arrow, stroke: f32, edge: f32) -> Option<Path> {
    let arrow = arrow.shown();
    let mut path = PathBuilder::new();
    path.move_to(arrow.from.x, arrow.from.y);
    path.quad_to(arrow.bend.x, arrow.bend.y, arrow.to.x, arrow.to.y);
    for [left, tip, right] in arrow.heads(stroke) {
        path.move_to(left.x, left.y);
        path.line_to(tip.x, tip.y);
        path.line_to(right.x, right.y);
    }
    stroked(&path.finish()?, stroke + 2.0 * edge)
}

/// The line around an area.
pub fn rectangle(area: Rectangle, stroke: f32, edge: f32) -> Option<Path> {
    stroked(&rounded(area, stroke * ROUNDNESS)?, stroke + 2.0 * edge)
}

pub fn full_rectangle(area: Rectangle, stroke: f32, edge: f32) -> Option<Path> {
    // As large as the same one with a line.
    rounded(
        area.expand(stroke / 2.0 + edge),
        stroke * (ROUNDNESS + 0.5) + edge,
    )
}

pub fn ellipse(area: Rectangle, stroke: f32, edge: f32) -> Option<Path> {
    // A flat one has no curve, and is still a line.
    let area = Rect::from_xywh(area.x, area.y, area.width.max(0.1), area.height.max(0.1))?;
    let mut path = PathBuilder::new();
    path.push_oval(area);
    stroked(&path.finish()?, stroke + 2.0 * edge)
}

/// The two frames of a call-out and the line between them, as one shape.
pub fn call_out(area: &Area, copy: Rectangle, stroke: f32, edge: f32) -> Option<Path> {
    let mut path = PathBuilder::new();
    path.push_path(&rounded(area.area, stroke * ROUNDNESS)?);
    path.push_path(&rounded(copy, stroke * ROUNDNESS)?);
    if let Some([from, to]) = area.link(copy) {
        path.move_to(from.x, from.y);
        path.line_to(to.x, to.y);
    }
    stroked(&path.finish()?, stroke + 2.0 * edge)
}

/// An area with round corners, as a filled shape.
pub fn rounded(area: Rectangle, radius: f32) -> Option<Path> {
    let (left, top) = (area.x, area.y);
    let (right, bottom) = (area.x + area.width, area.y + area.height);
    let radius = radius.min(area.width / 2.0).min(area.height / 2.0);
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
    path.finish()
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

/// Places all around a shape, enough of them to know what it lies on.
pub fn around(path: &Path) -> Vec<Point> {
    let bounds = path.bounds();
    let step = ((bounds.width() + bounds.height()) / 300.0).max(3.0);
    let mut places = Vec::new();
    let mut start = Point::ORIGIN;
    let mut last = Point::ORIGIN;
    let point = |point: tiny_skia::Point| Point::new(point.x, point.y);
    let between = |a: Point, b: Point, share: f32| a + (b - a) * share;
    for segment in path.segments() {
        // Every kind of line as a curve with two bends.
        let (a, b, end) = match segment {
            PathSegment::MoveTo(to) => {
                (start, last) = (point(to), point(to));
                continue;
            }
            PathSegment::LineTo(to) => (last, point(to), point(to)),
            PathSegment::QuadTo(bend, to) => {
                let (bend, to) = (point(bend), point(to));
                (
                    between(last, bend, 2.0 / 3.0),
                    between(to, bend, 2.0 / 3.0),
                    to,
                )
            }
            PathSegment::CubicTo(a, b, to) => (point(a), point(b), point(to)),
            PathSegment::Close => (last, start, start),
        };
        let length = last.distance(a) + a.distance(b) + b.distance(end);
        let count = (length / step).ceil().max(1.0) as u16;
        places.extend((1..=count).map(|rank| {
            let share = f32::from(rank) / f32::from(count);
            let (one, two, three) = (
                between(last, a, share),
                between(a, b, share),
                between(b, end, share),
            );
            between(between(one, two, share), between(two, three, share), share)
        }));
        last = end;
    }
    places
}

/// How much of an edge a shape needs because it has the colour of what is
/// `around` it, from 0 to 1. One answer for the whole shape.
pub fn lost(ink: Colour, around: impl Iterator<Item = Colour>) -> f32 {
    let ink = ink.luminance();
    let (mut lost, mut count) = (0.0, 0.0_f32);
    for seen in around {
        lost += share_of(contrast(ink, seen.luminance()), SAME_COLOUR);
        count += 1.0;
    }
    share_of(lost / count.max(1.0), LOST)
}

fn contrast(ink: f32, seen: f32) -> f32 {
    (ink.max(seen) + 0.05) / (ink.min(seen) + 0.05)
}

/// Where `value` is on the way from `none` to `whole`, from 0 to 1.
fn share_of(value: f32, (none, whole): (f32, f32)) -> f32 {
    ((value - none) / (whole - none)).clamp(0.0, 1.0)
}

/// What is seen of a pixel that lets the paper through.
pub fn on_white([red, green, blue, alpha]: [u8; 4]) -> Colour {
    Colour([red, green, blue].map(|channel| share(channel, alpha) + (255 - alpha)))
}

/// An edge around a shape, where its colour is too close to what is below: a
/// white arrow stays visible on a white page. `path` and `glyphs` are the
/// shape made wider, and the shape itself is to be laid above. `lost` is what
/// [`lost`] says of the shape.
///
/// Each pixel only looks at itself, in `pixels` where the masks have already
/// replaced what they hide. So the edge tells nothing of a hidden pixel.
pub fn edge(
    layer: &mut PixmapMut,
    pixels: &[u8],
    frame: Frame,
    ink: Colour,
    path: Option<&Path>,
    glyphs: &[Glyph],
    lost: f32,
) {
    if path.is_none() && glyphs.is_empty() {
        return;
    }
    let mut cover = covered(frame, path);
    for glyph in glyphs {
        let GlyphInk::Plain { cover: letter, .. } = &glyph.ink else {
            continue;
        };
        for (target, source) in common_pixels(frame, glyph) {
            let covered = &mut cover.data_mut()[target];
            *covered = letter[source].max(*covered);
        }
    }

    let ink = ink.luminance();
    let layer = layer.data_mut().as_chunks_mut::<4>().0.iter_mut();
    let below = pixels.as_chunks::<4>().0;
    for ((above, below), cover) in layer.zip(below).zip(cover.data()) {
        if *cover == 0 {
            continue;
        }
        // Without a colour of its own, a transparent pixel counts as white.
        let through = 255 - above[3];
        let Colour(ground) = on_white(*below);
        let seen: [u8; 3] = std::array::from_fn(|channel| {
            above[channel].saturating_add(share(ground[channel], through))
        });
        let seen = Colour(seen).luminance();
        let contrast = contrast(ink, seen);
        // Another object below it is not in `lost`, and has its own edges.
        let on_itself = match above[3] {
            0 => lost,
            _ => lost.max(share_of(contrast, SAME_COLOUR)),
        };
        let mut on_light = share_of(contrast, EDGE_CONTRASTS) * share_of(seen, LIGHT_GROUNDS);
        if ink < DARK_INK {
            // Its light edge does not turn dark on the way.
            on_light *= 1.0 - on_itself;
        }
        let needed = on_light.max(on_itself);
        let alpha = (f32::from(*cover) * needed * EDGE_STRENGTH).round() as u8;
        let [red, green, blue] = if on_itself > on_light && ink < DARK_INK {
            Colour::WHITE.0
        } else {
            Colour::NEAR_BLACK.0
        };
        lay(above, premultiplied([red, green, blue, alpha]));
    }
}

/// Lays `path` on `layer`, which shows `frame` of the picture.
pub fn fill(layer: &mut PixmapMut, frame: Frame, path: &Path, colour: Colour) {
    let [red, green, blue] = colour.0;
    let mut paint = Paint::default();
    paint.set_color_rgba8(red, green, blue, 255);
    layer.fill_path(path, &paint, FillRule::Winding, shift(frame), None);
}

/// How much of each pixel of `frame` is in `paths`.
pub fn covered<'a>(frame: Frame, paths: impl IntoIterator<Item = &'a Path>) -> Mask {
    let mut cover = Mask::new(frame.width, frame.height).expect("a tile has at least one pixel");
    for path in paths {
        cover.fill_path(path, FillRule::Winding, true, shift(frame));
    }
    cover
}

/// From the picture to the pixels of `frame`.
fn shift(frame: Frame) -> Transform {
    Transform::from_translate(-(frame.x as f32), -(frame.y as f32))
}

/// Replaces the pixels under `mosaic`, in a picture of `frame`. They are
/// overwritten and not mixed: nothing is left of them.
pub fn cover(pixels: &mut [u8], frame: Frame, mosaic: &Mosaic) {
    for (x, y, start) in places(frame, mosaic.frame) {
        let [red, green, blue] = mosaic.tint(x, y).0;
        pixels[start..start + 4].copy_from_slice(&[red, green, blue, 255]);
    }
}

/// Lays a mask over what was drawn before it: nothing is left of that in
/// `layer`, nor in `pixels`, which become again those of `ground`. It has the
/// picture with the masks, as dark as the spotlights leave it.
pub fn mask(pixels: &mut [u8], layer: &mut [u8], ground: &[u8], frame: Frame, mask: Frame) {
    for (_, _, start) in places(frame, mask) {
        let pixel = start..start + 4;
        pixels[pixel.clone()].copy_from_slice(&ground[pixel.clone()]);
        layer[pixel].fill(0);
    }
}

/// The pixels of `part` in a picture of `frame`, with where each one starts in
/// its bytes.
fn places(frame: Frame, part: Frame) -> impl Iterator<Item = (u32, u32, usize)> {
    let common = frame.intersection(part);
    (common.y..common.bottom()).flat_map(move |y| {
        let row = (y - frame.y) * frame.width;
        (common.x..common.right()).map(move |x| (x, y, (row + x - frame.x) as usize * 4))
    })
}

pub fn glyph(layer: &mut PixmapMut, frame: Frame, glyph: &Glyph) {
    let pixels = layer.data_mut().as_chunks_mut::<4>().0;
    for (target, source) in common_pixels(frame, glyph) {
        let over = match &glyph.ink {
            GlyphInk::Plain { cover, colour } => {
                let [red, green, blue] = colour.0;
                premultiplied([red, green, blue, cover[source]])
            }
            GlyphInk::Coloured(colours) => premultiplied(colours.as_chunks::<4>().0[source]),
        };
        lay(&mut pixels[target], over);
    }
}

/// The pixels that `frame` and `glyph` share, as their ranks in the one and in
/// the other.
fn common_pixels(frame: Frame, glyph: &Glyph) -> impl Iterator<Item = (usize, usize)> + use<> {
    let (width, frame_width) = (i64::from(glyph.width), i64::from(frame.width));
    let left = i64::from(glyph.x) - i64::from(frame.x);
    let top = i64::from(glyph.y) - i64::from(frame.y);
    let columns = (-left).max(0)..width.min(frame_width - left);
    let rows = (-top).max(0)..i64::from(glyph.height).min(i64::from(frame.height) - top);
    rows.flat_map(move |row| {
        columns.clone().map(move |column| {
            let target = (top + row) * frame_width + left + column;
            (target as usize, (row * width + column) as usize)
        })
    })
}

/// Lays a premultiplied pixel above another.
pub fn lay(pixel: &mut [u8; 4], over: [u8; 4]) {
    let through = 255 - over[3];
    *pixel =
        std::array::from_fn(|channel| over[channel].saturating_add(share(pixel[channel], through)));
}

pub fn premultiplied([red, green, blue, alpha]: [u8; 4]) -> [u8; 4] {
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
