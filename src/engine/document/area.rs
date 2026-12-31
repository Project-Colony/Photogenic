//! What the rectangle tool draws: a part of the picture, and what is done to
//! it.

use crate::engine::geometry::{Frame, distance_to_segment};
use iced::{Point, Rectangle, Size, Vector};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Area {
    pub area: Rectangle,
    pub kind: Kind,
    /// Only a call-out shows it. Once placed, it is kept while the area is
    /// something else.
    pub copy: Option<Enlarged>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    #[default]
    Outline,
    Full,
    Ellipse,
    /// A marker over a line of text: the letters stay readable.
    Highlight,
    /// Everything that is in no spotlight is darker.
    Spotlight,
    /// The area enlarged beside itself.
    CallOut,
}

/// The enlarged copy of a call-out.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Enlarged {
    pub centre: Point,
    pub times: u32,
}

impl Enlarged {
    pub const TIMES: std::ops::RangeInclusive<u32> = 2..=6;

    /// The place of the copy of `source`, on whole pixels.
    pub fn place(self, source: Size) -> Rectangle {
        let size = source * self.times as f32;
        let corner = self.centre - Vector::new(size.width / 2.0, size.height / 2.0);
        Rectangle::new(Point::new(corner.x.round(), corner.y.round()), size)
    }
}

/// The number of segments that stand for an ellipse when it is searched.
const SEGMENTS: u8 = 48;

impl Area {
    pub fn new(area: Rectangle, kind: Kind) -> Self {
        Self {
            area,
            kind,
            copy: None,
        }
    }

    /// The enlarged copy, for a call-out.
    pub fn enlarged(&self) -> Option<Rectangle> {
        self.copy
            .filter(|_| self.kind == Kind::CallOut)
            .map(|copy| copy.place(self.area.size()))
    }

    /// Whether it has a colour and a thickness.
    pub fn has_ink(&self) -> bool {
        self.kind != Kind::Spotlight
    }

    /// Puts the copy where the picture has room for it: as large as three times
    /// when that fits, beside the area, and inside `visible`.
    pub fn with_copy_beside(mut self, visible: Frame, gap: f32) -> Self {
        const USUAL: u32 = 3;
        let whole = visible.to_rectangle();
        let source = self.area.size();
        // On one side of the area, all of it. The room of two sides is not one.
        let has_room = |size: Size| {
            let (left, top) = (self.area.x - whole.x, self.area.y - whole.y);
            let right = whole.width - left - source.width;
            let bottom = whole.height - top - source.height;
            size.width <= whole.width
                && size.height <= whole.height
                && (size.width + gap <= left.max(right) || size.height + gap <= top.max(bottom))
        };
        let times = if has_room(source * USUAL as f32) {
            USUAL
        } else {
            *Enlarged::TIMES.start()
        };
        let size = source * times as f32;
        let (across, down) = (
            (source.width + size.width) / 2.0 + gap,
            (source.height + size.height) / 2.0 + gap,
        );
        let middle = self.area.center();
        let inside = |centre: Point| {
            let along = |value: f32, start: f32, length: f32, size: f32| {
                let half = size.min(length) / 2.0;
                value.clamp(start + half, start + length - half)
            };
            Point::new(
                along(centre.x, whole.x, whole.width, size.width),
                along(centre.y, whole.y, whole.height, size.height),
            )
        };
        // The first side with enough room, or the one that covers the least.
        let covered = |centre: Point| {
            let corner = centre - Vector::new(size.width / 2.0, size.height / 2.0);
            let copy = Rectangle::new(corner, size).expand(gap / 2.0);
            copy.intersection(&self.area)
                .map_or(0.0, |part| part.area())
        };
        let centre = [
            Vector::new(across, 0.0),
            Vector::new(-across, 0.0),
            Vector::new(0.0, -down),
            Vector::new(0.0, down),
        ]
        .map(|side| inside(middle + side))
        .into_iter()
        .min_by(|a, b| covered(*a).total_cmp(&covered(*b)))
        .unwrap_or(middle);
        self.copy = Some(Enlarged { centre, times });
        self
    }

    /// The line between the area and its copy, `None` when they touch.
    pub fn link(&self, copy: Rectangle) -> Option<[Point; 2]> {
        let (from, to) = (self.area.center(), copy.center());
        // How far along the line leaves a rectangle whose middle is its start.
        let leaves = |size: Size| {
            let way = to - from;
            let across = size.width / 2.0 / way.x.abs().max(0.001);
            let down = size.height / 2.0 / way.y.abs().max(0.001);
            across.min(down)
        };
        let (start, end) = (leaves(self.area.size()), 1.0 - leaves(copy.size()));
        (start < end).then_some([from + (to - from) * start, from + (to - from) * end])
    }

    /// The ellipse in the area as straight lines, back to its first point.
    pub fn ellipse(&self) -> impl Iterator<Item = Point> {
        let (middle, half) = (self.area.center(), self.area.size() * 0.5);
        (0..=SEGMENTS).map(move |step| {
            let turn = f32::from(step) / f32::from(SEGMENTS) * std::f32::consts::TAU;
            middle + Vector::new(half.width * turn.cos(), half.height * turn.sin())
        })
    }

    /// Whether it is at `point`. A shape without a ground is only its line, or
    /// nothing inside it could be caught. `reach` has half of the line in it.
    pub fn is_at(&self, point: Point, reach: f32) -> bool {
        let edge = || {
            let inside = Rectangle::new(
                self.area.position() + Vector::new(reach, reach),
                Size::new(
                    self.area.width - 2.0 * reach,
                    self.area.height - 2.0 * reach,
                ),
            );
            self.area.expand(reach).contains(point) && !inside.contains(point)
        };
        match self.kind {
            Kind::Outline | Kind::Spotlight => edge(),
            Kind::Full | Kind::Highlight => self.area.expand(reach).contains(point),
            Kind::Ellipse => {
                let points: Vec<_> = self.ellipse().collect();
                points
                    .windows(2)
                    .any(|ends| distance_to_segment(point, ends[0], ends[1]) <= reach)
            }
            Kind::CallOut => {
                let is_on_link = |[a, b]: [Point; 2]| distance_to_segment(point, a, b) <= reach;
                let link = self.enlarged().and_then(|copy| self.link(copy));
                self.is_on_copy(point, reach) || edge() || link.is_some_and(is_on_link)
            }
        }
    }

    pub fn is_on_copy(&self, point: Point, reach: f32) -> bool {
        self.enlarged()
            .is_some_and(|copy| copy.expand(reach).contains(point))
    }

    pub fn bounds(&self, half: f32) -> Rectangle {
        let area = match self.enlarged() {
            Some(copy) => self.area.union(&copy),
            None => self.area,
        };
        area.expand(half)
    }

    pub fn moved(mut self, by: Vector) -> Self {
        self.area = self.area + by;
        if let Some(copy) = &mut self.copy {
            copy.centre += by;
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::geometry::between;

    fn call_out(from: (f32, f32), to: (f32, f32)) -> Area {
        let area = between(Point::new(from.0, from.1), Point::new(to.0, to.1));
        Area::new(area, Kind::CallOut)
    }

    #[test]
    fn the_copy_goes_where_there_is_room() {
        let visible = Frame::new(0, 0, 1000, 600);
        let whole = visible.to_rectangle();
        for (from, to) in [
            ((100.0, 100.0), (180.0, 150.0)),
            ((900.0, 20.0), (980.0, 60.0)),
            ((400.0, 500.0), (560.0, 590.0)),
            ((10.0, 300.0), (990.0, 340.0)),
        ] {
            let area = call_out(from, to).with_copy_beside(visible, 20.0);
            let copy = area.enlarged().unwrap();
            assert!(copy.intersection(&area.area).is_none(), "{area:?} {copy:?}");
            if copy.width <= whole.width {
                assert!(copy.is_within(&whole.expand(1.0)), "{copy:?}");
            }
        }
        // Nothing beside it is free: it covers a part, and is still there.
        let large = call_out((0.0, 0.0), (900.0, 500.0)).with_copy_beside(visible, 20.0);
        assert_eq!(large.copy.unwrap().times, 2);
        assert!(large.link(large.enlarged().unwrap()).is_none());
    }

    /// The room on the left and the one on the right do not add up: a copy goes
    /// on one side.
    #[test]
    fn a_smaller_copy_beside_a_detail_in_the_middle_does_not_cover_it() {
        let visible = Frame::new(0, 0, 1920, 1080);
        let area = call_out((494.0, 530.0), (957.0, 800.0)).with_copy_beside(visible, 36.0);
        assert_eq!(area.copy.unwrap().times, 2);
        assert!(area.enlarged().unwrap().intersection(&area.area).is_none());

        // Every place and size: the detail is only covered when a copy of twice
        // its size has no side to go to, and no larger copy had one.
        let gap = 36.0;
        for (step, times) in (0..9).flat_map(|step| [(step, 2.0), (step, 3.0)]) {
            let (width, height) = (60.0 + 90.0 * step as f32, 40.0 + 55.0 * step as f32);
            for (column, row) in (0..12).flat_map(|column| (0..12).map(move |row| (column, row))) {
                let (left, top) = (160.0 * column as f32, 90.0 * row as f32);
                let (right, bottom) = (1920.0 - left - width, 1080.0 - top - height);
                if right < 0.0 || bottom < 0.0 {
                    continue;
                }
                let has_room = (width * times <= 1920.0 && height * times <= 1080.0)
                    && (width * times + gap <= left.max(right)
                        || height * times + gap <= top.max(bottom));
                let area = call_out((left, top), (left + width, top + height));
                let area = area.with_copy_beside(visible, gap);
                let copy = area.enlarged().unwrap();
                if has_room {
                    assert!(copy.intersection(&area.area).is_none(), "{area:?}");
                    assert!(area.copy.unwrap().times as f32 >= times, "{area:?}");
                }
            }
        }
    }

    #[test]
    fn the_link_stops_at_both_edges() {
        let mut area = call_out((100.0, 100.0), (140.0, 120.0));
        area.copy = Some(Enlarged {
            centre: Point::new(320.0, 110.0),
            times: 2,
        });
        let [start, end] = area.link(area.enlarged().unwrap()).unwrap();
        assert!((start.x - 140.0).abs() < 0.01 && (end.x - 280.0).abs() < 0.01);
        assert!(area.is_at(Point::new(200.0, 111.0), 2.0), "the link");
        assert!(area.is_at(Point::new(320.0, 110.0), 2.0), "the copy");
        assert!(!area.is_at(Point::new(120.0, 110.0), 2.0), "inside");
    }

    #[test]
    fn an_ellipse_is_caught_by_its_line_only() {
        let area = between(Point::new(100.0, 100.0), Point::new(300.0, 200.0));
        let ellipse = Area::new(area, Kind::Ellipse);
        assert!(ellipse.is_at(Point::new(200.0, 101.0), 3.0));
        assert!(!ellipse.is_at(Point::new(102.0, 102.0), 3.0), "the corner");
        assert!(!ellipse.is_at(Point::new(200.0, 150.0), 3.0));
        assert!(Area::new(area, Kind::Full).is_at(Point::new(200.0, 150.0), 3.0));
    }
}
