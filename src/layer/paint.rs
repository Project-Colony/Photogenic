//! The pixels of a sheet: the frozen screen or nothing, and what is marked on
//! it. A move of the pointer paints only the rows that it changed.

use crate::engine::geometry::Frame;
use iced::Rectangle;
use image::RgbaImage;
use std::ops::Range;
use std::sync::Arc;

/// What is on a sheet, in its pixels.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Marks {
    pub light: Light,
    pub corners: Option<Corners>,
    /// Each above the one before.
    pub stickers: Vec<Sticker>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum Light {
    #[default]
    Everywhere,
    /// The rest is in the dark, `shade` from 0 to 1. An empty frame leaves
    /// everything in the dark.
    Only { frame: Frame, shade: f32 },
}

/// The four corners of the viewfinder.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Corners {
    pub around: Rectangle,
    pub arm: f32,
    pub width: f32,
}

/// A small picture laid on the sheet.
#[derive(Debug, Clone)]
pub struct Sticker {
    pub x: i32,
    pub y: i32,
    pub picture: Arc<RgbaImage>,
}

impl PartialEq for Sticker {
    fn eq(&self, other: &Self) -> bool {
        let is_same = Arc::ptr_eq(&self.picture, &other.picture) || self.picture == other.picture;
        (self.x, self.y) == (other.x, other.y) && is_same
    }
}

/// How dark the line around the corners is, on a frozen screen that is dark around
/// them, and over a desktop that can be white.
const HALO: u32 = 56;
const HALO_OVER_ANYTHING: u32 = 170;

/// A filled part of the sheet: columns, rows, brightness and cover.
struct Bar {
    columns: Range<i32>,
    rows: Range<i32>,
    white: bool,
    cover: u32,
}

impl Corners {
    fn bars(&self, halo: u32) -> Vec<Bar> {
        let Rectangle {
            x,
            y,
            width,
            height,
        } = self.around;
        if width < 2.0 || height < 2.0 {
            return Vec::new();
        }
        let arm = self.arm.min(width / 2.5).min(height / 2.5);
        let mut bars = Vec::new();
        // The halo of all of them first: it must not lie on a line.
        for (white, extra, cover) in [(false, 1.0, halo), (true, 0.0, 255)] {
            let half = self.width / 2.0 + extra;
            for (x, right) in [(x, 1.0), (x + width, -1.0)] {
                for (y, down) in [(y, 1.0), (y + height, -1.0)] {
                    let span = |from: f32, to: f32| {
                        let (low, high) = (from.min(to), from.max(to));
                        low.round() as i32..high.round() as i32
                    };
                    let across = span(x - half * right, x + (arm + extra) * right);
                    let thin_down = span(y - half, y + half);
                    let down = span(y + half * down, y + (arm + extra) * down);
                    let thin_across = span(x - half, x + half);
                    for (columns, rows) in [(across, thin_down), (thin_across, down)] {
                        bars.push(Bar {
                            columns,
                            rows,
                            white,
                            cover,
                        });
                    }
                }
            }
        }
        bars
    }
}

fn join(a: Range<i32>, b: Range<i32>) -> Range<i32> {
    match (a.is_empty(), b.is_empty()) {
        (true, _) => b,
        (_, true) => a,
        _ => a.start.min(b.start)..a.end.max(b.end),
    }
}

/// The rows of a sheet of this `height` that are not the same with `a` as with
/// `b`, or a few more.
pub fn changed(a: &Marks, b: &Marks, height: u32) -> Range<u32> {
    let mut rows = 0..0;
    if a.light != b.light {
        let lit = |light: &Light| match light {
            Light::Only { frame, .. } => frame.y as i32..frame.bottom() as i32,
            Light::Everywhere => 0..height as i32,
        };
        rows = join(lit(&a.light), lit(&b.light));
    }
    if a.corners != b.corners {
        for corners in [&a.corners, &b.corners].into_iter().flatten() {
            let bars = corners.bars(HALO).into_iter().map(|bar| bar.rows);
            rows = bars.fold(rows, join);
        }
    }
    if a.stickers != b.stickers {
        for sticker in a.stickers.iter().chain(&b.stickers) {
            rows = join(rows, sticker.y..sticker.y + sticker.picture.height() as i32);
        }
    }
    let inside = |row: i32| row.clamp(0, height as i32) as u32;
    inside(rows.start)..inside(rows.end)
}

/// The pixels of `rows`, as blue, green, red and alpha, the colours multiplied
/// by alpha: what every Wayland desktop reads.
pub fn paint(ground: Option<&RgbaImage>, width: u32, marks: &Marks, rows: Range<u32>) -> Vec<u8> {
    let halo = match ground {
        Some(_) => HALO,
        None => HALO_OVER_ANYTHING,
    };
    let bars = marks.corners.as_ref();
    let bars = bars.map_or_else(Vec::new, |corners| corners.bars(halo));
    let row_bytes = width as usize * 4;
    let mut painted = vec![0; row_bytes * rows.len()];
    for (y, row) in rows.zip(painted.chunks_exact_mut(row_bytes)) {
        if let Some(ground) = ground {
            let start = y as usize * row_bytes;
            lay_ground(
                row,
                &ground.as_raw()[start..start + row_bytes],
                y,
                marks.light,
            );
        }
        let y = y as i32;
        let pixels = row.as_chunks_mut::<4>().0;
        for bar in bars.iter().filter(|bar| bar.rows.contains(&y)) {
            let inside = |column: i32| column.clamp(0, width as i32) as usize;
            let ink = if bar.white { 255 } else { 0 };
            for pixel in &mut pixels[inside(bar.columns.start)..inside(bar.columns.end)] {
                lay(pixel, [ink; 3], bar.cover);
            }
        }
        for sticker in &marks.stickers {
            let line = y - sticker.y;
            if !(0..sticker.picture.height() as i32).contains(&line) {
                continue;
            }
            let columns = (sticker.x..).zip(
                sticker
                    .picture
                    .rows()
                    .nth(line as usize)
                    .into_iter()
                    .flatten(),
            );
            for (x, pixel) in columns.filter(|(x, _)| (0..width as i32).contains(x)) {
                let [red, green, blue, alpha] = pixel.0;
                lay(&mut pixels[x as usize], [blue, green, red], alpha.into());
            }
        }
    }
    painted
}

/// A row of the frozen screen, darker outside of the light.
fn lay_ground(row: &mut [u8], ground: &[u8], y: u32, light: Light) {
    let copy = |row: &mut [u8], ground: &[u8], strength: u32| {
        let pixels = row.as_chunks_mut::<4>().0.iter_mut();
        for (pixel, [red, green, blue, _]) in pixels.zip(ground.as_chunks::<4>().0) {
            let shaded = |channel: u8| ((u32::from(channel) * strength) >> 8) as u8;
            *pixel = [shaded(*blue), shaded(*green), shaded(*red), 255];
        }
    };
    let Light::Only { frame, shade } = light else {
        copy(row, ground, 256);
        return;
    };
    let dark = ((1.0 - shade) * 256.0).round() as u32;
    let end = row.len();
    let (left, right) = if (frame.y..frame.bottom()).contains(&y) {
        let byte = |column: u32| (column as usize * 4).min(end);
        (byte(frame.x), byte(frame.right()))
    } else {
        (end, end)
    };
    for (bytes, strength) in [(0..left, dark), (left..right, 256), (right..end, dark)] {
        copy(&mut row[bytes.clone()], &ground[bytes], strength);
    }
}

fn lay(pixel: &mut [u8; 4], [blue, green, red]: [u8; 3], cover: u32) {
    let through = 255 - cover;
    for (channel, ink) in pixel.iter_mut().zip([blue, green, red, 255]) {
        let mixed = u32::from(ink) * cover + u32::from(*channel) * through;
        *channel = ((mixed + 127) / 255) as u8;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use iced::{Point, Size};
    use image::Rgba;

    const SIDE: u32 = 60;

    fn ground() -> RgbaImage {
        RgbaImage::from_fn(SIDE, SIDE, |x, y| Rgba([100, x as u8, y as u8, 255]))
    }

    fn only(frame: Frame) -> Light {
        Light::Only { frame, shade: 0.5 }
    }

    fn corners(x: f32, y: f32) -> Option<Corners> {
        Some(Corners {
            around: Rectangle::new(Point::new(x, y), Size::new(20.0, 16.0)),
            arm: 6.0,
            width: 2.0,
        })
    }

    fn sticker(x: i32, y: i32) -> Sticker {
        Sticker {
            x,
            y,
            picture: Arc::new(RgbaImage::from_pixel(5, 7, Rgba([255, 0, 0, 128]))),
        }
    }

    #[test]
    fn the_light_and_the_marks_are_where_they_belong() {
        let marks = Marks {
            light: only(Frame::new(10, 12, 20, 16)),
            corners: corners(10.0, 12.0),
            stickers: vec![sticker(40, 40)],
        };
        let painted = paint(Some(&ground()), SIDE, &marks, 0..SIDE);
        let at = |x: usize, y: usize| {
            let start = (y * SIDE as usize + x) * 4;
            <[u8; 4]>::try_from(&painted[start..start + 4]).unwrap()
        };
        assert_eq!(at(20, 20), [20, 20, 100, 255], "lit");
        assert_eq!(at(40, 20), [10, 20, 50, 255], "in the dark");
        assert_eq!(at(20, 50), [25, 10, 50, 255]);
        assert_eq!(at(10, 12), [255; 4], "a corner");
        assert_eq!(at(10, 17), [255; 4], "its arm");
        assert_eq!(at(29, 27), [255; 4], "the opposite one");
        assert_eq!(at(41, 41)[2], 153, "half of the red of the sticker");
        assert_eq!(at(45, 41), [20, 22, 50, 255], "beside it");
    }

    #[test]
    fn without_a_ground_only_the_marks_can_be_seen() {
        let marks = Marks {
            corners: corners(10.0, 12.0),
            ..Marks::default()
        };
        let painted = paint(None, SIDE, &marks, 0..SIDE);
        let covers: Vec<_> = painted
            .as_chunks::<4>()
            .0
            .iter()
            .map(|pixel| pixel[3])
            .collect();
        assert!(covers.contains(&255) && covers.contains(&(HALO_OVER_ANYTHING as u8)));
        let nothing = covers.iter().filter(|cover| **cover == 0).count();
        assert!(nothing > covers.len() * 8 / 10);
        // Two arms never lie on one another, which would show on the halo.
        assert!(
            covers
                .iter()
                .all(|cover| [0, 255, HALO_OVER_ANYTHING as u8].contains(cover))
        );
    }

    /// Painting only what changed has to give the same sheet as painting
    /// everything, whatever goes in and out of sight.
    #[test]
    fn the_rows_that_changed_are_enough() {
        let ground = ground();
        let states = [
            Marks::default(),
            Marks {
                light: only(Frame::new(5, 5, 10, 10)),
                corners: corners(5.0, 5.0),
                stickers: vec![sticker(20, 18)],
            },
            Marks {
                light: only(Frame::new(5, 5, 12, 40)),
                corners: corners(30.0, 38.0),
                stickers: vec![sticker(-3, -3), sticker(58, 57)],
            },
            Marks {
                light: only(Frame::default()),
                ..Marks::default()
            },
            Marks {
                corners: corners(-4.0, -4.0),
                ..Marks::default()
            },
        ];
        for before in &states {
            for after in &states {
                let mut sheet = paint(Some(&ground), SIDE, before, 0..SIDE);
                let rows = changed(before, after, SIDE);
                let start = rows.start as usize * SIDE as usize * 4;
                let painted = paint(Some(&ground), SIDE, after, rows);
                sheet[start..start + painted.len()].copy_from_slice(&painted);
                assert!(sheet == paint(Some(&ground), SIDE, after, 0..SIDE));
            }
            assert!(changed(before, before, SIDE).is_empty());
        }
    }
}
