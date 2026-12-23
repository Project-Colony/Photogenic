//! An arrow with one bend, and how the path of a hand becomes one.

use crate::engine::geometry::distance_to_segment;
use iced::{Point, Vector};

/// A quadratic curve. The head is at `to`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Arrow {
    pub from: Point,
    /// The control point: the curve leaves `from` towards it and reaches `to`
    /// from it, without passing through it.
    pub bend: Point,
    pub to: Point,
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
    pub fn straight(from: Point, to: Point) -> Self {
        Self {
            from,
            bend: middle(from, to),
            to,
        }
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
            return Self::straight(from, to);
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
        }
    }

    pub fn moved(self, by: Vector) -> Self {
        Self {
            from: self.from + by,
            bend: self.bend + by,
            to: self.to + by,
        }
    }

    /// The two far ends of the head, for a line of this thickness.
    pub fn head(self, stroke: f32) -> [Point; 2] {
        let mut back = self.bend - self.to;
        if back.x.hypot(back.y) < 0.01 {
            back = self.from - self.to;
        }
        let length = back.x.hypot(back.y).max(0.01);
        let size = (stroke * HEAD_LENGTH).min(self.from.distance(self.to) / 2.0);
        let back = back * (size / length);
        [HEAD_ANGLE, -HEAD_ANGLE].map(|angle| {
            let (sin, cos) = angle.to_radians().sin_cos();
            self.to + Vector::new(back.x * cos - back.y * sin, back.x * sin + back.y * cos)
        })
    }

    /// The curve and the head as straight lines, close enough to search them.
    pub fn outline(self, stroke: f32) -> [Vec<Point>; 2] {
        let curve = (0..=SEGMENTS)
            .map(|step| self.at(f32::from(step) / f32::from(SEGMENTS)))
            .collect();
        let [left, right] = self.head(stroke);
        [curve, vec![left, self.to, right]]
    }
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
        let drawn = Arrow {
            from: Point::new(560.0, 168.0),
            bend: Point::new(650.0, 180.0),
            to: Point::new(716.0, 244.0),
        };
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
        let drawn = Arrow {
            from: Point::new(0.0, 0.0),
            bend: Point::new(200.0, 0.0),
            to: Point::new(200.0, 200.0),
        };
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
        let head = Arrow::straight(still[0], still[0]).head(6.0);
        assert!(head.iter().all(|point| near(*point, still[0], 0.1)));
    }

    #[test]
    fn the_head_opens_backwards_from_the_end_of_the_curve() {
        let arrow = Arrow {
            from: Point::new(0.0, 0.0),
            bend: Point::new(100.0, 0.0),
            to: Point::new(100.0, 100.0),
        };
        // It arrives downwards, so both ends of the head are above.
        for end in arrow.head(6.0) {
            assert!(end.y < 100.0 && near(end, arrow.to, 27.1));
        }
    }

    #[test]
    fn an_arrow_keeps_its_shape_when_an_end_moves() {
        let arrow = Arrow {
            from: Point::new(0.0, 0.0),
            bend: Point::new(50.0, -30.0),
            to: Point::new(100.0, 0.0),
        };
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
