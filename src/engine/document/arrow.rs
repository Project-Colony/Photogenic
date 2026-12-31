//! An arrow with one bend, and how the path of a hand becomes one.

use super::object::ObjectId;
use crate::engine::geometry::distance_to_segment;
use iced::{Point, Vector};
use serde::{Deserialize, Serialize};

/// A quadratic curve.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Arrow {
    pub from: Point,
    /// The control point: the curve leaves `from` towards it and reaches `to`
    /// from it, without passing through it.
    pub bend: Point,
    pub to: Point,
    pub heads: Heads,
    pub tie: Option<Tie>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Heads {
    #[default]
    End,
    /// The same arrow once it was turned around.
    Start,
    Both,
    /// A line.
    None,
}

/// The arrow starts in the middle of a badge and follows it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tie {
    pub badge: ObjectId,
    /// How far from that middle the arrow begins to show.
    pub reach: f32,
}

/// A hand is never perfectly straight. Under this share of its length, the
/// distance to the straight line is a tremor and not a bend.
const TREMOR: f32 = 0.04;
/// How open the head is, on each side.
const HEAD_ANGLE: f32 = 35.0;
/// The length of the head, in thicknesses of the line.
const HEAD_LENGTH: f32 = 4.5;
/// The number of segments that stand for the curve when it is searched.
const SEGMENTS: u8 = 24;

impl Arrow {
    pub fn curve(from: Point, bend: Point, to: Point) -> Self {
        Self {
            from,
            bend,
            to,
            heads: Heads::End,
            tie: None,
        }
    }

    pub fn straight(from: Point, to: Point) -> Self {
        Self::curve(from, middle(from, to), to)
    }

    /// The clean curve closest to the path of the pointer.
    pub fn along(path: &[Point]) -> Option<Self> {
        let (from, to) = (*path.first()?, *path.last()?);
        let straight = Self::straight(from, to);
        let stray = path
            .iter()
            .map(|point| distance_to_segment(*point, from, to))
            .fold(0.0, f32::max);

        let steps = path.windows(2).map(|ends| ends[0].distance(ends[1]));
        let length: f32 = steps.clone().sum();
        if stray <= length * TREMOR {
            return Some(straight);
        }

        // Least squares: both ends are known, so only the control point is
        // free. Each point of the path is compared with the point of the curve
        // that is as far along.
        let mut covered = 0.0;
        let (mut pull, mut weights) = (Vector::new(0.0, 0.0), 0.0);
        for (point, step) in path[1..].iter().zip(steps) {
            covered += step;
            let along = covered / length;
            let (start, end) = ((1.0 - along).powi(2), along.powi(2));
            let weight = 2.0 * along * (1.0 - along);
            let ends = Point::new(from.x * start + to.x * end, from.y * start + to.y * end);
            pull += (*point - ends) * weight;
            weights += weight * weight;
        }
        if weights == 0.0 {
            return Some(straight);
        }
        Some(Self {
            bend: Point::ORIGIN + pull * (1.0 / weights),
            ..straight
        })
    }

    /// The point at `along`, from 0 to 1.
    fn at(self, along: f32) -> Point {
        let first = self.from + (self.bend - self.from) * along;
        let second = self.bend + (self.to - self.bend) * along;
        first + (second - first) * along
    }

    /// The point of the curve that a hand can catch to bend it.
    pub fn middle(self) -> Point {
        self.at(0.5)
    }

    /// Bends the arrow so that its middle is at `point`.
    pub fn bent_through(self, point: Point) -> Self {
        let straight = middle(self.from, self.to);
        Self {
            bend: straight + (point - straight) * 2.0,
            ..self
        }
    }

    /// Moves one end. The bend follows, so the arrow keeps its shape.
    pub fn with_ends(self, from: Point, to: Point) -> Self {
        let (old, new) = (self.to - self.from, to - from);
        let length = old.x * old.x + old.y * old.y;
        if length == 0.0 {
            return Self {
                from,
                bend: middle(from, to),
                to,
                ..self
            };
        }
        // A turn and a stretch, written as a complex number.
        let turn = Vector::new(
            (new.x * old.x + new.y * old.y) / length,
            (new.y * old.x - new.x * old.y) / length,
        );
        let bend = self.bend - self.from;
        Self {
            from,
            bend: from
                + Vector::new(
                    bend.x * turn.x - bend.y * turn.y,
                    bend.x * turn.y + bend.y * turn.x,
                ),
            to,
            ..self
        }
    }

    /// Puts the head at the other end. A line and an arrow with two heads have
    /// no direction.
    pub fn turned(self) -> Self {
        let heads = match self.heads {
            Heads::End => Heads::Start,
            Heads::Start => Heads::End,
            other => other,
        };
        Self { heads, ..self }
    }

    /// The part that is drawn: an arrow tied to a badge begins beside it. It
    /// is the same curve, cut.
    pub fn shown(self) -> Self {
        const STEPS: u8 = 64;
        let Some(tie) = self.tie else {
            return self;
        };
        let is_out = |along: f32| self.at(along).distance(self.from) >= tie.reach;
        let steps = (1..=STEPS).map(|step| f32::from(step) / f32::from(STEPS));
        let mut out = steps.clone().find(|along| is_out(*along)).unwrap_or(1.0);
        let mut inside = out - 1.0 / f32::from(STEPS);
        for _ in 0..12 {
            let between = (inside + out) / 2.0;
            if is_out(between) {
                out = between;
            } else {
                inside = between;
            }
        }
        Self {
            from: self.at(out),
            bend: self.bend + (self.to - self.bend) * out,
            ..self
        }
    }

    pub fn moved(self, by: Vector) -> Self {
        Self {
            from: self.from + by,
            bend: self.bend + by,
            to: self.to + by,
            ..self
        }
    }

    /// The lines of the heads, for a line of this thickness: from one far end
    /// to the other, by the tip.
    pub fn heads(self, stroke: f32) -> impl Iterator<Item = [Point; 3]> {
        let at_the_end = matches!(self.heads, Heads::End | Heads::Both);
        let at_the_start = matches!(self.heads, Heads::Start | Heads::Both);
        let size = (stroke * HEAD_LENGTH).min(self.from.distance(self.to) / 2.0);
        [
            (at_the_end, self.to, self.from),
            (at_the_start, self.from, self.to),
        ]
        .into_iter()
        .filter(|(is_there, ..)| *is_there)
        .map(move |(_, tip, other)| head(tip, self.bend, other, size))
    }

    /// The curve and its heads as straight lines, close enough to search them.
    pub fn outline(self, stroke: f32) -> impl Iterator<Item = Vec<Point>> {
        let shown = self.shown();
        let curve = (0..=SEGMENTS)
            .map(|step| shown.at(f32::from(step) / f32::from(SEGMENTS)))
            .collect();
        std::iter::once(curve).chain(shown.heads(stroke).map(Vec::from))
    }
}

/// A head at `tip`, along a curve that comes from `bend` and starts at
/// `other`.
fn head(tip: Point, bend: Point, other: Point, size: f32) -> [Point; 3] {
    let mut back = bend - tip;
    if back.x.hypot(back.y) < 0.01 {
        back = other - tip;
    }
    let back = back * (size / back.x.hypot(back.y).max(0.01));
    let [left, right] = [HEAD_ANGLE, -HEAD_ANGLE].map(|angle| {
        let (sin, cos) = angle.to_radians().sin_cos();
        tip + Vector::new(back.x * cos - back.y * sin, back.x * sin + back.y * cos)
    });
    [left, tip, right]
}

fn middle(a: Point, b: Point) -> Point {
    a + (b - a) * 0.5
}

/// `to`, turned around `from` to the nearest multiple of 15 degrees.
pub fn at_a_round_angle(from: Point, to: Point) -> Point {
    let line = to - from;
    let step = 15.0_f32.to_radians();
    let angle = (line.y.atan2(line.x) / step).round() * step;
    let length = line.x.hypot(line.y);
    from + Vector::new(length * angle.cos(), length * angle.sin())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: Point, b: Point, within: f32) -> bool {
        a.distance(b) <= within
    }

    #[test]
    fn a_shaky_line_becomes_a_straight_arrow() {
        let path: Vec<_> = (0..=50)
            .map(|step| {
                let x = step as f32 * 10.0;
                Point::new(x, if step % 2 == 0 { 6.0 } else { -6.0 })
            })
            .collect();
        let arrow = Arrow::along(&path).unwrap();
        assert_eq!(arrow, Arrow::straight(path[0], path[50]));
    }

    /// The arrow of the mock-up, drawn by a hand that trembles by two pixels.
    #[test]
    fn a_curved_path_gives_back_its_curve() {
        let drawn = Arrow::curve(
            Point::new(560.0, 168.0),
            Point::new(650.0, 180.0),
            Point::new(716.0, 244.0),
        );
        let path: Vec<_> = (0..=60)
            .map(|step| {
                let tremor = [0.0, 2.0, 0.0, -2.0][step % 4] * f32::from(step != 60);
                drawn.at(step as f32 / 60.0) + Vector::new(0.0, tremor)
            })
            .collect();
        let arrow = Arrow::along(&path).unwrap();
        assert!(near(arrow.bend, drawn.bend, 6.0), "{arrow:?}");
        assert_eq!((arrow.from, arrow.to), (drawn.from, drawn.to));
    }

    /// The speed of the hand must not change the curve.
    #[test]
    fn many_points_in_one_place_do_not_pull_the_curve() {
        let drawn = Arrow::curve(
            Point::new(0.0, 0.0),
            Point::new(200.0, 0.0),
            Point::new(200.0, 200.0),
        );
        let even: Vec<_> = (0..=40).map(|step| drawn.at(step as f32 / 40.0)).collect();
        let mut slow_start = vec![even[1]; 300];
        slow_start.splice(0..0, [even[0]]);
        slow_start.extend(&even[2..]);

        let (even, slow) = (
            Arrow::along(&even).unwrap(),
            Arrow::along(&slow_start).unwrap(),
        );
        assert!(near(even.bend, slow.bend, 12.0), "{even:?} {slow:?}");
    }

    #[test]
    fn a_path_that_does_not_move_is_a_point_and_not_an_error() {
        assert_eq!(Arrow::along(&[]), None);
        let still = [Point::new(5.0, 5.0); 3];
        assert_eq!(
            Arrow::along(&still),
            Some(Arrow::straight(still[0], still[0]))
        );
        let heads = Arrow::straight(still[0], still[0]).heads(6.0);
        assert!(heads.flatten().all(|point| near(point, still[0], 0.1)));
    }

    #[test]
    fn the_head_opens_backwards_from_the_end_of_the_curve() {
        let arrow = Arrow::curve(
            Point::new(0.0, 0.0),
            Point::new(100.0, 0.0),
            Point::new(100.0, 100.0),
        );
        // It arrives downwards, so both ends of the head are above.
        let heads: Vec<_> = arrow.heads(6.0).collect();
        let [[left, tip, right]] = heads[..] else {
            panic!("{heads:?}");
        };
        assert_eq!(tip, arrow.to);
        for end in [left, right] {
            assert!(end.y < 100.0 && near(end, arrow.to, 27.1));
        }
    }

    #[test]
    fn an_arrow_has_its_heads_where_it_says() {
        let arrow = Arrow::curve(
            Point::new(0.0, 0.0),
            Point::new(100.0, 0.0),
            Point::new(100.0, 100.0),
        );
        let tips = |heads| -> Vec<_> {
            let arrow = Arrow { heads, ..arrow };
            arrow.heads(6.0).map(|[_, tip, _]| tip).collect()
        };
        assert_eq!(tips(Heads::End), [arrow.to]);
        assert_eq!(tips(Heads::Start), [arrow.from]);
        assert_eq!(tips(Heads::Both), [arrow.to, arrow.from]);
        assert_eq!(tips(Heads::None), []);
        assert_eq!(arrow.turned().turned(), arrow);
        assert_eq!(arrow.turned().heads, Heads::Start);
    }

    /// What shows of a tied arrow lies on the curve that was drawn.
    #[test]
    fn a_tied_arrow_starts_beside_its_badge_on_the_same_curve() {
        let whole = Arrow::curve(
            Point::new(0.0, 0.0),
            Point::new(150.0, 0.0),
            Point::new(200.0, 160.0),
        );
        let tie = |reach| Some(Tie { badge: 1, reach });
        let arrow = Arrow {
            tie: tie(30.0),
            ..whole
        };
        let shown = arrow.shown();
        assert!((shown.from.distance(whole.from) - 30.0).abs() < 0.1);
        assert_eq!(shown.to, whole.to);
        let curve: Vec<_> = (0..=500)
            .map(|step| whole.at(step as f32 / 500.0))
            .collect();
        for step in 0..=10 {
            let at = shown.at(step as f32 / 10.0);
            assert!(curve.iter().any(|point| near(*point, at, 0.6)), "{at:?}");
        }
        // Its end is still under the badge.
        let short = Arrow {
            tie: tie(900.0),
            ..whole
        };
        assert!(near(short.shown().from, whole.to, 0.1));
    }

    #[test]
    fn an_arrow_keeps_its_shape_when_an_end_moves() {
        let arrow = Arrow::curve(
            Point::new(0.0, 0.0),
            Point::new(50.0, -30.0),
            Point::new(100.0, 0.0),
        );
        let turned = arrow.with_ends(arrow.from, Point::new(0.0, 200.0));
        assert!(
            near(turned.bend, Point::new(60.0, 100.0), 0.01),
            "{turned:?}"
        );
    }

    #[test]
    fn the_middle_goes_where_it_is_pulled() {
        let arrow = Arrow::straight(Point::new(0.0, 0.0), Point::new(100.0, 0.0));
        let pulled = Point::new(40.0, 35.0);
        assert!(near(arrow.bent_through(pulled).middle(), pulled, 0.001));
    }

    #[test]
    fn a_round_angle_keeps_the_length() {
        let to = at_a_round_angle(Point::ORIGIN, Point::new(100.0, 4.0));
        assert!(near(to, Point::new(100.08, 0.0), 0.01), "{to:?}");
        let diagonal = at_a_round_angle(Point::ORIGIN, Point::new(-70.0, -74.0));
        assert!((diagonal.x - diagonal.y).abs() < 0.01, "{diagonal:?}");
    }
}
