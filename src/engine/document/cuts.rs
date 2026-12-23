//! Bands taken out of the picture, and where everything goes once what is left
//! is joined.
//!
//! The capture itself never changes. The bands are kept in its own pixels, the
//! original ones, and the rest of the program only knows the picture as it is
//! shown, without them. An object goes from one to the other here.

use super::area::Area;
use super::arrow::Arrow;
use super::object::{Object, Shape};
use crate::engine::geometry::{Frame, between};
use iced::{Point, Rectangle, Vector};
use std::ops::Range;

/// What a band is made of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    Rows,
    Columns,
}

impl Axis {
    pub const BOTH: [Self; 2] = [Self::Rows, Self::Columns];

    /// The pixels of `frame` along it.
    pub fn of(self, frame: Frame) -> Range<u32> {
        match self {
            Self::Rows => frame.y..frame.bottom(),
            Self::Columns => frame.x..frame.right(),
        }
    }

    /// `frame` with this part of it.
    pub fn cropped(self, frame: Frame, part: Range<u32>) -> Frame {
        let length = part.end - part.start;
        match self {
            Self::Rows => Frame::new(frame.x, part.start, frame.width, length),
            Self::Columns => Frame::new(part.start, frame.y, length, frame.height),
        }
    }

    pub fn along(self, point: Point) -> f32 {
        match self {
            Self::Rows => point.y,
            Self::Columns => point.x,
        }
    }
}

/// The bands that are gone, in the pixels of the capture. In their order, and
/// never two that touch: they are one.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Cuts {
    rows: Vec<Range<u32>>,
    columns: Vec<Range<u32>>,
}

/// On which side of a join a place is, when it is right on it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    /// Where something starts.
    After,
    /// Where something ends.
    Before,
}

#[derive(Clone, Copy)]
enum Way {
    /// From the capture to the picture without its bands.
    ToShown,
    ToOriginal,
}

/// What a cut leaves of a shape is not worth keeping under this size, in points.
const SMALLEST: f32 = 8.0;

impl Cuts {
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty() && self.columns.is_empty()
    }

    fn bands(&self, axis: Axis) -> &Vec<Range<u32>> {
        match axis {
            Axis::Rows => &self.rows,
            Axis::Columns => &self.columns,
        }
    }

    /// How many rows, or columns, are left of so many.
    pub fn left(&self, axis: Axis, of: u32) -> u32 {
        let gone = self.bands(axis).iter().map(|band| band.end - band.start);
        of - gone.sum::<u32>()
    }

    /// Where the two halves meet, in the picture as it is shown.
    pub fn joins(&self, axis: Axis) -> impl Iterator<Item = u32> {
        self.bands(axis).iter().scan(0, |gone, band| {
            let join = band.start - *gone;
            *gone += band.end - band.start;
            Some(join)
        })
    }

    /// With one more band, given as it is shown. One that touches it becomes a
    /// part of it.
    pub fn with(&self, axis: Axis, shown: Range<u32>) -> Self {
        let mut new = self.original(axis, shown);
        let mut cuts = self.clone();
        let bands = match axis {
            Axis::Rows => &mut cuts.rows,
            Axis::Columns => &mut cuts.columns,
        };
        bands.retain(|band| {
            let is_apart = band.end < new.start || new.end < band.start;
            if !is_apart {
                new = new.start.min(band.start)..new.end.max(band.end);
            }
            is_apart
        });
        let place = bands.partition_point(|band| band.start < new.start);
        bands.insert(place, new);
        cuts
    }

    /// Without the band behind a join, counted from the start.
    pub fn without(&self, axis: Axis, join: usize) -> Self {
        let mut cuts = self.clone();
        let bands = match axis {
            Axis::Rows => &mut cuts.rows,
            Axis::Columns => &mut cuts.columns,
        };
        if join < bands.len() {
            bands.remove(join);
        }
        cuts
    }

    /// The pixel of the capture that is shown there.
    pub fn original_pixel(&self, axis: Axis, shown: u32) -> u32 {
        let bands = self.bands(axis).iter();
        bands.fold(shown, |place, band| {
            if place >= band.start {
                place + (band.end - band.start)
            } else {
                place
            }
        })
    }

    /// From the first to the last pixel of a part that is not empty, with the
    /// bands between them.
    fn original(&self, axis: Axis, shown: Range<u32>) -> Range<u32> {
        let last = self.original_pixel(axis, shown.end - 1);
        self.original_pixel(axis, shown.start)..last + 1
    }

    /// The pixels of the capture that make this part of the picture: one piece
    /// more for each join in it.
    pub fn pieces(&self, axis: Axis, shown: Range<u32>) -> Vec<Range<u32>> {
        let mut start = shown.start;
        let joins = self.joins(axis).filter(|join| shown.contains(join));
        let ends: Vec<_> = joins.chain([shown.end]).collect();
        let mut pieces = Vec::with_capacity(ends.len());
        for end in ends {
            if start < end {
                let first = self.original_pixel(axis, start);
                pieces.push(first..first + (end - start));
            }
            start = end;
        }
        pieces
    }

    /// Everything of the capture between the corners of `shown`.
    pub fn frame_to_original(&self, shown: Frame) -> Frame {
        if shown.is_empty() {
            return Frame::default();
        }
        let rows = self.original(Axis::Rows, Axis::Rows.of(shown));
        let columns = self.original(Axis::Columns, Axis::Columns.of(shown));
        let frame = Axis::Rows.cropped(Frame::default(), rows);
        Axis::Columns.cropped(frame, columns)
    }

    /// What is shown of a part of the capture. It can be empty.
    pub fn frame_to_shown(&self, original: Frame) -> Frame {
        let along = |axis: Axis| {
            let part = axis.of(original);
            let shown = |place: u32| self.moved(axis, place as f32, Side::After, Way::ToShown);
            shown(part.start) as u32..shown(part.end) as u32
        };
        let frame = Axis::Rows.cropped(Frame::default(), along(Axis::Rows));
        Axis::Columns.cropped(frame, along(Axis::Columns))
    }

    fn moved(&self, axis: Axis, value: f32, side: Side, way: Way) -> f32 {
        let mut value = value;
        let mut gone = 0.0;
        for band in self.bands(axis) {
            let (start, end) = (band.start as f32, band.end as f32);
            match way {
                Way::ToShown => {
                    if value <= start {
                        break;
                    }
                    // Inside the band, there is only the join.
                    gone += value.min(end) - start;
                }
                Way::ToOriginal => {
                    if value > start || value == start && side == Side::After {
                        value += end - start;
                    } else {
                        break;
                    }
                }
            }
        }
        value - gone
    }

    fn point(&self, point: Point, way: Way) -> Point {
        Point::new(
            self.moved(Axis::Columns, point.x, Side::After, way),
            self.moved(Axis::Rows, point.y, Side::After, way),
        )
    }

    fn area(&self, area: Rectangle, way: Way) -> Rectangle {
        let along = |axis, start: f32, length: f32| {
            let from = self.moved(axis, start, Side::After, way);
            let to = self.moved(axis, start + length, Side::Before, way);
            (from, to.max(from))
        };
        let (left, right) = along(Axis::Columns, area.x, area.width);
        let (top, bottom) = along(Axis::Rows, area.y, area.height);
        between(Point::new(left, top), Point::new(right, bottom))
    }

    fn object(&self, object: &Object, scale: f32, way: Way) -> Object {
        // What has no parts is never torn: it goes with its middle.
        let whole = |object: &Object| {
            let middle = object.bounds(scale).center();
            object.moved(self.point(middle, way) - middle)
        };
        let shape = match &object.shape {
            Shape::Text(_) | Shape::Number(_) => return whole(object),
            Shape::Arrow(arrow) => Shape::Arrow(Arrow {
                from: self.point(arrow.from, way),
                bend: self.point(arrow.bend, way),
                to: self.point(arrow.to, way),
                ..*arrow
            }),
            Shape::Area(area) => {
                let mut moved = Area {
                    area: self.area(area.area, way),
                    ..*area
                };
                if let Some(copy) = &mut moved.copy {
                    copy.centre = self.point(copy.centre, way);
                }
                Shape::Area(moved)
            }
            Shape::Mask(mask) => {
                let mut mask = mask.clone();
                mask.area = self.area(mask.area, way);
                Shape::Mask(mask)
            }
        };
        Object {
            shape,
            ..object.clone()
        }
    }

    pub fn to_original(&self, shown: &Object, scale: f32) -> Object {
        self.object(shown, scale, Way::ToOriginal)
    }

    /// `None` for what goes with a band, or when nothing useful is left of it. A
    /// mask stays as long as it hides a pixel.
    pub fn to_shown(&self, original: &Object, scale: f32) -> Option<Object> {
        let (from, to) = match &original.shape {
            Shape::Arrow(arrow) => (arrow.from, arrow.to),
            Shape::Area(area) => corners(area.area),
            Shape::Mask(mask) => corners(mask.area),
            Shape::Text(_) | Shape::Number(_) => {
                let middle = original.bounds(scale).center();
                (middle, middle)
            }
        };
        let is_in_a_band = Axis::BOTH.into_iter().any(|axis| {
            let (a, b) = (axis.along(from), axis.along(to));
            let (first, last) = (a.min(b), a.max(b));
            let holds = |band: &Range<u32>| {
                first >= band.start as f32 && last <= band.end as f32 && first < band.end as f32
            };
            self.bands(axis).iter().any(holds)
        });
        if is_in_a_band {
            return None;
        }
        let shown = self.object(original, scale, Way::ToShown);
        let is_left = match (&original.shape, &shown.shape) {
            (Shape::Arrow(before), Shape::Arrow(after)) => {
                let length = after.from.distance(after.to);
                length >= SMALLEST * scale || length >= before.from.distance(before.to)
            }
            (Shape::Area(before), Shape::Area(after)) => {
                let shortest = |area: Rectangle| area.width.min(area.height);
                let length = shortest(after.area);
                length >= SMALLEST * scale || length >= shortest(before.area)
            }
            _ => true,
        };
        is_left.then_some(shown)
    }
}

fn corners(area: Rectangle) -> (Point, Point) {
    let corner = area.position();
    (corner, corner + Vector::new(area.width, area.height))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::document::area::Kind;
    use crate::engine::document::object::{Cover, Ink, Mask};

    /// Three bands of rows and one of columns, each given as it was shown then.
    fn cuts() -> Cuts {
        Cuts::default()
            .with(Axis::Rows, 100..200)
            .with(Axis::Rows, 300..350)
            .with(Axis::Rows, 20..30)
            .with(Axis::Columns, 50..60)
    }

    #[test]
    fn bands_are_kept_in_the_pixels_of_the_capture() {
        let cuts = cuts();
        assert_eq!(cuts.rows, [20..30, 100..200, 400..450]);
        assert_eq!(cuts.joins(Axis::Rows).collect::<Vec<_>>(), [20, 90, 290]);
        assert_eq!(cuts.left(Axis::Rows, 1000), 840);
        assert_eq!(cuts.left(Axis::Columns, 80), 70);
        let rows = [0, 19, 20, 89, 90, 289, 290];
        let rows = rows.map(|row| cuts.original_pixel(Axis::Rows, row));
        assert_eq!(rows, [0, 19, 30, 99, 200, 399, 450]);
    }

    #[test]
    fn a_part_is_made_of_the_pieces_between_its_joins() {
        let cuts = cuts();
        let pieces = |part| cuts.pieces(Axis::Rows, part);
        assert_eq!(pieces(0..840), [0..20, 30..100, 200..400, 450..1000]);
        assert_eq!(pieces(20..90), vec![30..100]);
        assert_eq!(pieces(85..95), [95..100, 200..205]);
        assert_eq!(Cuts::default().pieces(Axis::Rows, 3..9), vec![3..9]);
    }

    #[test]
    fn bands_that_touch_are_one_and_a_band_over_a_join_takes_it() {
        // Right at a join, before it and after it.
        for band in [90..95, 80..90] {
            let cuts = cuts().with(Axis::Rows, band);
            assert_eq!(cuts.rows.len(), 3);
        }
        let all = cuts().with(Axis::Rows, 10..300);
        assert_eq!(all.rows, vec![10..460]);
        assert!(all.without(Axis::Rows, 0).rows.is_empty());
        assert_eq!(all.without(Axis::Rows, 7), all);
    }

    #[test]
    fn a_frame_comes_back_with_the_bands_inside_it() {
        let cuts = cuts();
        let shown = Frame::new(10, 40, 60, 300);
        let original = cuts.frame_to_original(shown);
        assert_eq!(original, Frame::new(10, 50, 70, 450));
        assert_eq!(cuts.frame_to_shown(original), shown);
        // Up to a join and from it, nothing of the band.
        let before = cuts.frame_to_original(Frame::new(0, 0, 10, 20));
        assert_eq!(before, Frame::new(0, 0, 10, 20));
        let after = cuts.frame_to_original(Frame::new(0, 20, 10, 5));
        assert_eq!(after, Frame::new(0, 30, 10, 5));
        assert!(cuts.frame_to_shown(Frame::new(0, 110, 9, 60)).is_empty());
    }

    fn area(top: f32, bottom: f32) -> Object {
        let area = between(Point::new(5.0, top), Point::new(45.0, bottom));
        Object {
            id: 1,
            shape: Shape::Area(Area::new(area, Kind::Outline)),
            ink: Ink::default(),
        }
    }

    fn shown_rows(object: Object) -> Option<(f32, f32)> {
        let shown = cuts().to_shown(&object, 1.0)?;
        let area = shown.bounds(1.0).shrink(3.0);
        Some((area.y, area.y + area.height))
    }

    #[test]
    fn what_is_in_a_band_goes_with_it_and_the_rest_closes_up() {
        assert_eq!(shown_rows(area(2.0, 15.0)), Some((2.0, 15.0)));
        assert_eq!(shown_rows(area(110.0, 190.0)), None, "in the band");
        assert_eq!(shown_rows(area(500.0, 600.0)), Some((340.0, 440.0)));
        assert_eq!(shown_rows(area(50.0, 500.0)), Some((40.0, 340.0)), "across");
        assert_eq!(shown_rows(area(50.0, 150.0)), Some((40.0, 90.0)));
        assert_eq!(shown_rows(area(95.0, 190.0)), None, "five pixels are left");
    }

    #[test]
    fn a_mask_hides_the_same_pixels_of_the_capture() {
        let whole = Frame::new(0, 0, 80, 1000);
        let left = Frame::new(0, 0, 70, 840);
        let cuts = cuts();
        for step in 0..400_u16 {
            let top = f32::from(step) * 1.17;
            let bottom = top + f32::from(step % 90) * 1.3 + 1.0;
            let Shape::Area(area) = area(top, bottom).shape else {
                unreachable!()
            };
            let mask = Mask::new(area.area, Cover::Squares);
            let hidden = mask.frame(whole);
            let object = Object {
                id: 1,
                shape: Shape::Mask(mask),
                ink: Ink::default(),
            };
            let shown = cuts.to_shown(&object, 1.0).map(|object| object.shape);
            let shown = match shown {
                Some(Shape::Mask(mask)) => mask.frame(left),
                _ => Frame::default(),
            };
            for row in 0..left.height {
                let original = cuts.original_pixel(Axis::Rows, row);
                assert_eq!(
                    shown.contains(10, row),
                    hidden.contains(10, original),
                    "{top} to {bottom}, row {row}"
                );
            }
        }
    }

    #[test]
    fn a_place_that_is_shown_goes_there_and_back() {
        let cuts = cuts();
        for step in 0..600_u16 {
            let place = Point::new(f32::from(step % 70) + 0.25, f32::from(step) * 1.25);
            let original = cuts.point(place, Way::ToOriginal);
            assert_eq!(cuts.point(original, Way::ToShown), place);
        }
    }
}
