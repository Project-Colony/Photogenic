//! Places in the picture, counted in its pixels.
//!
//! Points and shapes use iced's `Point` and `Rectangle`. What selects pixels
//! (a capture, a crop, a mask) is a [`Frame`], which only knows whole pixels:
//! an edge on half a pixel would blur the text under it.

use iced::{Point, Rectangle, Size, Vector};

/// A pixel, by its column and its row. Negative on the left of a picture or
/// above it: the hand that holds a button can leave the screen.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Pixel {
    pub x: i32,
    pub y: i32,
}

impl Pixel {
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }

    /// The pixel under a place of the picture.
    pub fn under(place: Point) -> Self {
        Self::new(place.x.floor() as i32, place.y.floor() as i32)
    }

    pub fn plus(self, x: i32, y: i32) -> Self {
        Self::new(self.x.saturating_add(x), self.y.saturating_add(y))
    }

    /// The nearest pixel of `limits`, which has at least one.
    pub fn within(self, limits: Frame) -> Self {
        let along = |value: i32, start: u32, length: u32| {
            value.clamp(start as i32, (start + length.max(1)) as i32 - 1)
        };
        Self::new(
            along(self.x, limits.x, limits.width),
            along(self.y, limits.y, limits.height),
        )
    }

    pub fn is_in(self, frame: Frame) -> bool {
        self.x >= 0 && self.y >= 0 && frame.contains(self.x as u32, self.y as u32)
    }
}

/// A rectangle of whole pixels.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Frame {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

impl Frame {
    pub const fn new(x: u32, y: u32, width: u32, height: u32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub fn right(self) -> u32 {
        self.x + self.width
    }

    pub fn bottom(self) -> u32 {
        self.y + self.height
    }

    pub fn is_empty(self) -> bool {
        self.width == 0 || self.height == 0
    }

    pub fn contains(self, x: u32, y: u32) -> bool {
        (self.x..self.right()).contains(&x) && (self.y..self.bottom()).contains(&y)
    }

    /// The part common to both, empty when they do not meet.
    pub fn intersection(self, other: Self) -> Self {
        let x = self.x.max(other.x);
        let y = self.y.max(other.y);
        Self {
            x,
            y,
            width: self.right().min(other.right()).saturating_sub(x),
            height: self.bottom().min(other.bottom()).saturating_sub(y),
        }
    }

    /// Whether every pixel of `other` is in this one.
    pub fn holds(self, other: Self) -> bool {
        self.intersection(other) == other
    }

    /// The smallest frame with both in it.
    pub fn union(self, other: Self) -> Self {
        let (x, y) = (self.x.min(other.x), self.y.min(other.y));
        Self::new(
            x,
            y,
            self.right().max(other.right()) - x,
            self.bottom().max(other.bottom()) - y,
        )
    }

    /// The same pixels, counted from the corner of `part` on. They have to be
    /// in it.
    pub fn counted_in(self, part: Self) -> Self {
        Self::new(self.x - part.x, self.y - part.y, self.width, self.height)
    }

    /// The opposite: `self` is counted from the corner of `part`.
    pub fn placed_in(self, part: Self) -> Self {
        Self::new(self.x + part.x, self.y + part.y, self.width, self.height)
    }

    /// Every pixel that `area` touches, within `limits`.
    pub fn covering(area: Rectangle, limits: Self) -> Self {
        let clamp = |value: f32, low: u32, high: u32| (value.max(0.0) as u32).clamp(low, high);
        let x = clamp(area.x.floor(), limits.x, limits.right());
        let y = clamp(area.y.floor(), limits.y, limits.bottom());
        let right = clamp((area.x + area.width).ceil(), x, limits.right());
        let bottom = clamp((area.y + area.height).ceil(), y, limits.bottom());
        Self::new(x, y, right - x, bottom - y)
    }

    pub fn to_rectangle(self) -> Rectangle {
        Rectangle {
            x: self.x as f32,
            y: self.y as f32,
            width: self.width as f32,
            height: self.height as f32,
        }
    }
}

/// The rectangle between two opposite corners, in any order.
pub fn between(a: Point, b: Point) -> Rectangle {
    Rectangle::new(
        Point::new(a.x.min(b.x), a.y.min(b.y)),
        Size::new((a.x - b.x).abs(), (a.y - b.y).abs()),
    )
}

/// `to`, moved so that the rectangle it makes with `from` is a square.
pub fn squared(from: Point, to: Point) -> Point {
    let side = (to.x - from.x).abs().max((to.y - from.y).abs());
    from + Vector::new(side.copysign(to.x - from.x), side.copysign(to.y - from.y))
}

/// The distance from `point` to the segment between `a` and `b`.
pub fn distance_to_segment(point: Point, a: Point, b: Point) -> f32 {
    let along = b - a;
    let length = along.x * along.x + along.y * along.y;
    if length == 0.0 {
        return point.distance(a);
    }
    let from_a = point - a;
    let share = ((from_a.x * along.x + from_a.y * along.y) / length).clamp(0.0, 1.0);
    point.distance(a + along * share)
}

/// A part of a rectangle that can be caught to change its size.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grip {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    Top,
    Bottom,
    Left,
    Right,
}

impl Grip {
    /// Corners first: on a small rectangle they win over the edges between
    /// them.
    pub const ALL: [Self; 8] = [
        Self::TopLeft,
        Self::TopRight,
        Self::BottomLeft,
        Self::BottomRight,
        Self::Top,
        Self::Bottom,
        Self::Left,
        Self::Right,
    ];

    fn moves_left(self) -> bool {
        matches!(self, Self::TopLeft | Self::BottomLeft | Self::Left)
    }

    fn moves_right(self) -> bool {
        matches!(self, Self::TopRight | Self::BottomRight | Self::Right)
    }

    fn moves_top(self) -> bool {
        matches!(self, Self::TopLeft | Self::TopRight | Self::Top)
    }

    fn moves_bottom(self) -> bool {
        matches!(self, Self::BottomLeft | Self::BottomRight | Self::Bottom)
    }

    /// Where the grip is drawn on `area`.
    pub fn place(self, area: Rectangle) -> Point {
        let along = |low: bool, high: bool| match (low, high) {
            (true, _) => 0.0,
            (_, true) => 1.0,
            _ => 0.5,
        };
        Point::new(
            area.x + area.width * along(self.moves_left(), self.moves_right()),
            area.y + area.height * along(self.moves_top(), self.moves_bottom()),
        )
    }

    /// `area` once the grip is at `to`. The other sides stay, and the grip may
    /// cross them. `square` keeps both sides equal when a corner is moved.
    pub fn resize(self, area: Rectangle, to: Point, square: bool) -> Rectangle {
        let far = Point::new(
            if self.moves_left() {
                area.x + area.width
            } else {
                area.x
            },
            if self.moves_top() {
                area.y + area.height
            } else {
                area.y
            },
        );
        let near = Point::new(
            if self.moves_left() || self.moves_right() {
                to.x
            } else {
                area.x + area.width
            },
            if self.moves_top() || self.moves_bottom() {
                to.y
            } else {
                area.y + area.height
            },
        );
        let is_corner = !matches!(self, Self::Top | Self::Bottom | Self::Left | Self::Right);
        between(
            far,
            if square && is_corner {
                squared(far, near)
            } else {
                near
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_takes_every_pixel_it_touches_and_stays_in_the_picture() {
        let picture = Frame::new(0, 0, 100, 50);
        let area = between(Point::new(10.2, 5.0), Point::new(20.1, 7.9));
        assert_eq!(Frame::covering(area, picture), Frame::new(10, 5, 11, 3));

        let outside = between(Point::new(-30.0, -4.0), Point::new(500.0, 900.0));
        assert_eq!(Frame::covering(outside, picture), picture);

        let away = between(Point::new(200.0, 60.0), Point::new(300.0, 90.0));
        assert!(Frame::covering(away, picture).is_empty());
        let before = between(Point::new(-30.0, -30.0), Point::new(-10.0, -10.0));
        assert!(Frame::covering(before, picture).is_empty());
    }

    #[test]
    fn frames_that_do_not_meet_share_nothing() {
        let left = Frame::new(0, 0, 10, 10);
        assert_eq!(
            left.intersection(Frame::new(5, 5, 10, 10)),
            Frame::new(5, 5, 5, 5)
        );
        assert!(left.intersection(Frame::new(10, 0, 5, 5)).is_empty());
        assert!(left.intersection(Frame::new(40, 40, 5, 5)).is_empty());
    }

    #[test]
    fn a_grip_moves_its_own_sides_and_can_cross_the_others() {
        let area = Rectangle::new(Point::new(10.0, 10.0), Size::new(20.0, 10.0));

        assert_eq!(
            Grip::Right.resize(area, Point::new(50.0, 99.0), false),
            Rectangle::new(Point::new(10.0, 10.0), Size::new(40.0, 10.0))
        );
        assert_eq!(
            Grip::TopLeft.resize(area, Point::new(40.0, 5.0), false),
            Rectangle::new(Point::new(30.0, 5.0), Size::new(10.0, 15.0)),
            "the left side went past the right one"
        );
        assert_eq!(
            Grip::BottomRight.resize(area, Point::new(40.0, 12.0), true),
            Rectangle::new(Point::new(10.0, 10.0), Size::new(30.0, 30.0))
        );
        for grip in Grip::ALL {
            assert_eq!(grip.resize(area, grip.place(area), false), area, "{grip:?}");
        }
    }

    #[test]
    fn the_distance_to_a_segment_stops_at_its_ends() {
        let (a, b) = (Point::new(0.0, 0.0), Point::new(10.0, 0.0));
        assert_eq!(distance_to_segment(Point::new(5.0, 3.0), a, b), 3.0);
        assert_eq!(distance_to_segment(Point::new(14.0, 3.0), a, b), 5.0);
        assert_eq!(distance_to_segment(Point::new(3.0, 4.0), a, a), 5.0);
    }
}
