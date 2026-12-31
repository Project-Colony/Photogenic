//! The picture before anything is drawn on it: the capture without the bands
//! that were cut out, and a torn line where two halves meet.
//!
//! The halves are never joined in memory: a band closes under the hand, and a
//! picture of 200 million pixels cannot be copied at each move.

use crate::engine::document::cuts::{Axis, Cuts};
use crate::engine::geometry::Frame;
use image::RgbaImage;
use std::sync::Arc;

#[derive(Debug, Clone)]
pub struct Source {
    picture: Arc<RgbaImage>,
    cuts: Cuts,
    frame: Frame,
    tears: Option<Tears>,
}

/// The torn lines, in pixels.
#[derive(Debug, Clone, PartialEq)]
struct Tears {
    rows: Vec<u32>,
    columns: Vec<u32>,
    scale: f32,
}

/// From the middle of a tear to its points, and from one point to the next, in
/// points.
const DEPTH: f32 = 3.0;
const PITCH: f32 = 12.0;
/// The line, and the light around it: one of the two shows on any ground.
const LINE: f32 = 1.5;
const LIGHT: f32 = 1.0;
const INK: [u8; 3] = [58, 62, 66];

impl PartialEq for Source {
    fn eq(&self, other: &Self) -> bool {
        self.has_same_picture(other) && self.cuts == other.cuts && self.tears == other.tears
    }
}

impl Source {
    /// `scale` is there when the joins have to be seen.
    pub fn new(picture: Arc<RgbaImage>, cuts: Cuts, scale: Option<f32>) -> Self {
        let left = |axis, length| cuts.left(axis, length);
        let frame = Frame::new(
            0,
            0,
            left(Axis::Columns, picture.width()),
            left(Axis::Rows, picture.height()),
        );
        let tears = scale.filter(|_| !cuts.is_empty()).map(|scale| Tears {
            rows: cuts.joins(Axis::Rows).collect(),
            columns: cuts.joins(Axis::Columns).collect(),
            scale,
        });
        Self {
            picture,
            cuts,
            frame,
            tears,
        }
    }

    /// Nothing is torn at the edge of what is `visible`: the other half is not there.
    pub fn seen_in(mut self, visible: Frame) -> Self {
        if let Some(tears) = &mut self.tears {
            for (axis, joins) in [
                (Axis::Rows, &mut tears.rows),
                (Axis::Columns, &mut tears.columns),
            ] {
                let edges = axis.of(visible);
                joins.retain(|join| *join != edges.start && *join != edges.end);
            }
        }
        self
    }

    fn torn(&self, axis: Axis) -> &[u32] {
        self.tears.as_ref().map_or(&[], |tears| match axis {
            Axis::Rows => &tears.rows,
            Axis::Columns => &tears.columns,
        })
    }

    #[cfg(test)]
    pub fn whole(picture: RgbaImage) -> Self {
        Self::new(Arc::new(picture), Cuts::default(), None)
    }

    pub fn frame(&self) -> Frame {
        self.frame
    }

    pub fn has_same_picture(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.picture, &other.picture)
    }

    /// The part, from the corner, where the same picture with other cuts shows
    /// the same.
    pub fn same_as(&self, other: &Self) -> Frame {
        if self.tears.is_some() != other.tears.is_some() {
            // An enlarged copy shows them too, wherever it is.
            return Frame::default();
        }
        let along = |axis: Axis| {
            let whole = axis.of(self.frame);
            let pieces = self.cuts.pieces(axis, whole.clone());
            let others = other.cuts.pieces(axis, axis.of(other.frame));
            let (torn, before) = (self.torn(axis), other.torn(axis));
            if pieces == others && torn == before {
                return whole.end;
            }
            let mut place = 0;
            for (piece, other) in pieces.iter().zip(&others) {
                if piece.start == other.start {
                    place += piece.end.min(other.end) - piece.start;
                }
                if piece != other {
                    break;
                }
            }
            let is_new = |join: &&u32| !(torn.contains(*join) && before.contains(*join));
            let first = torn.iter().chain(before).filter(is_new).min();
            let place = first.map_or(place, |join| place.min(*join));
            place.saturating_sub(self.reach().max(other.reach()))
        };
        Frame::new(0, 0, along(Axis::Columns), along(Axis::Rows))
    }

    /// How far a tear goes from its join.
    fn reach(&self) -> u32 {
        self.tears.as_ref().map_or(0, |tears| {
            ((DEPTH + LINE + LIGHT) * tears.scale).ceil() as u32 + 1
        })
    }

    /// Red, green, blue and alpha.
    pub fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        if self.cuts.is_empty() {
            return self.picture.get_pixel(x, y).0;
        }
        let mut pixel = self
            .picture
            .get_pixel(
                self.cuts.original_pixel(Axis::Columns, x),
                self.cuts.original_pixel(Axis::Rows, y),
            )
            .0;
        if let Some(tears) = &self.tears {
            for (joins, across, along) in [(&tears.rows, y, x), (&tears.columns, x, y)] {
                for join in joins {
                    tears.lay(&mut pixel, across as f32 - *join as f32, along);
                }
            }
        }
        pixel
    }

    /// The pixels of `frame`, in rows.
    pub fn copy(&self, frame: Frame) -> Vec<u8> {
        let row_bytes = self.picture.width() as usize * 4;
        let columns = self.cuts.pieces(Axis::Columns, Axis::Columns.of(frame));
        let rows = self.cuts.pieces(Axis::Rows, Axis::Rows.of(frame));
        let bytes = self.picture.as_raw();
        let mut pixels = Vec::with_capacity(frame.width as usize * frame.height as usize * 4);
        for row in rows.into_iter().flatten() {
            let start = row as usize * row_bytes;
            for piece in &columns {
                let piece = piece.start as usize * 4..piece.end as usize * 4;
                pixels.extend_from_slice(&bytes[start + piece.start..start + piece.end]);
            }
        }
        self.tear(&mut pixels, frame);
        pixels
    }

    fn tear(&self, pixels: &mut [u8], frame: Frame) {
        let Some(tears) = &self.tears else {
            return;
        };
        let reach = self.reach();
        for (axis, joins) in [(Axis::Rows, &tears.rows), (Axis::Columns, &tears.columns)] {
            for join in joins {
                let band = join.saturating_sub(reach)..join + reach;
                let part = axis.cropped(self.frame, band).intersection(frame);
                for (x, y) in (part.y..part.bottom())
                    .flat_map(|y| (part.x..part.right()).map(move |x| (x, y)))
                {
                    let place = (y - frame.y) as usize * frame.width as usize;
                    let start = (place + (x - frame.x) as usize) * 4;
                    let (across, along) = match axis {
                        Axis::Rows => (y, x),
                        Axis::Columns => (x, y),
                    };
                    if let Some(pixel) = pixels[start..].first_chunk_mut::<4>() {
                        tears.lay(pixel, across as f32 - *join as f32, along);
                    }
                }
            }
        }
    }
}

impl Tears {
    /// Lays a tear on the pixel that is `across` pixels after a join, and
    /// `along` pixels from its start.
    fn lay(&self, pixel: &mut [u8; 4], across: f32, along: u32) {
        let (pitch, depth) = (PITCH * self.scale, DEPTH * self.scale);
        let step = ((along as f32 + 0.5) / pitch).fract();
        let line = depth * (4.0 * (step - 0.5).abs() - 1.0);
        // The line goes up and down with a slope of one: the nearest place of it
        // is beside the pixel, not above it.
        let distance = (across + 0.5 - line).abs() * std::f32::consts::FRAC_1_SQRT_2;
        let within = |width: f32| (width * self.scale - distance + 0.5).clamp(0.0, 1.0);
        let light = within(LINE / 2.0 + LIGHT) * 0.85;
        if light > 0.0 {
            mix(pixel, [255; 3], light);
            mix(pixel, INK, within(LINE / 2.0));
        }
    }
}

/// Lays a colour that covers this share of a pixel, which can be transparent.
fn mix(pixel: &mut [u8; 4], ink: [u8; 3], share: f32) {
    let under = f32::from(pixel[3]) / 255.0 * (1.0 - share);
    let whole = share + under;
    if whole <= 0.0 {
        return;
    }
    for (channel, ink) in pixel.iter_mut().zip(ink) {
        let mixed = (f32::from(ink) * share + f32::from(*channel) * under) / whole;
        *channel = mixed.round() as u8;
    }
    pixel[3] = (whole * 255.0).round() as u8;
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    fn picture() -> Arc<RgbaImage> {
        Arc::new(RgbaImage::from_fn(120, 200, |x, y| {
            Rgba([x as u8, y as u8, (x * y) as u8, 255])
        }))
    }

    fn cuts() -> Cuts {
        Cuts::default()
            .with(Axis::Rows, 40..70)
            .with(Axis::Rows, 90..100)
            .with(Axis::Columns, 50..60)
    }

    #[test]
    fn the_halves_meet_and_nothing_of_a_band_is_left() {
        let source = Source::new(picture(), cuts(), None);
        assert_eq!(source.frame(), Frame::new(0, 0, 110, 160));
        for (x, y, original) in [
            (0, 39, (0, 39)),
            (0, 40, (0, 70)),
            (49, 89, (49, 119)),
            (50, 90, (60, 130)),
        ] {
            assert_eq!(source.pixel(x, y)[..2], [original.0, original.1]);
        }
    }

    #[test]
    fn a_pixel_alone_is_the_same_as_in_a_copy() {
        for scale in [None, Some(1.0), Some(1.5)] {
            let source = Source::new(picture(), cuts(), scale);
            let frame = Frame::new(7, 11, 90, 140);
            let copy = source.copy(frame);
            for (index, pixel) in copy.as_chunks::<4>().0.iter().enumerate() {
                let index = index as u32;
                let (x, y) = (frame.x + index % 90, frame.y + index / 90);
                assert_eq!(source.pixel(x, y), *pixel, "{x}, {y} at {scale:?}");
            }
        }
    }

    #[test]
    fn a_tear_can_be_seen_on_any_ground() {
        for ground in [0, 58, 128, 255] {
            let plain = RgbaImage::from_pixel(60, 60, Rgba([ground, ground, ground, 255]));
            let cuts = Cuts::default().with(Axis::Rows, 20..30);
            let source = Source::new(Arc::new(plain), cuts, Some(1.0));
            for x in 0..60 {
                let differs = |y| source.pixel(x, y)[0].abs_diff(ground) > 60;
                assert!((14..26).any(differs), "{ground} at {x}");
                assert!((0..12).chain(28..50).all(|y| !differs(y)));
            }
        }
    }

    #[test]
    fn half_a_tear_is_not_left_at_the_edge() {
        let whole = Source::new(picture(), cuts(), Some(1.0));
        let plain = Source::new(picture(), cuts(), None);
        let cropped = whole.clone().seen_in(Frame::new(0, 40, 50, 120));
        for (x, y) in (40..55).flat_map(|y| (0..50).map(move |x| (x, y))) {
            assert_eq!(cropped.pixel(x, y), plain.pixel(x, y), "{x}, {y}");
        }
        assert_eq!(cropped.pixel(20, 59), whole.pixel(20, 59));
        // What was drawn before is only kept up to there.
        assert!(cropped.same_as(&whole).bottom() < 40);
        assert_eq!(cropped.same_as(&cropped.clone()), cropped.frame());
    }

    #[test]
    fn what_is_before_a_new_band_is_the_same() {
        let of = |cuts, scale| Source::new(picture(), cuts, scale);
        let before = of(cuts(), None);
        let same = |cuts: Cuts, scale| {
            let source = of(cuts, scale);
            let same = source.same_as(&before);
            for (x, y) in (0..same.bottom()).flat_map(|y| (0..same.right()).map(move |x| (x, y))) {
                assert_eq!(source.pixel(x, y), before.pixel(x, y));
            }
            same
        };
        assert_eq!(same(cuts(), None), Frame::new(0, 0, 110, 160));
        let one_more = cuts().with(Axis::Rows, 100..110);
        assert_eq!(same(one_more, None), Frame::new(0, 0, 110, 100));
        let wider = cuts().with(Axis::Rows, 40..45);
        assert_eq!(same(wider, None), Frame::new(0, 0, 110, 40));
        assert!(same(cuts(), Some(1.0)).is_empty(), "a copy can show a tear");
    }
}
