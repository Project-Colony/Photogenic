//! Whether two objects of a picture touch, by what is drawn and not by the
//! rectangle around it: the one of a long arrow holds most of a picture.

use crate::engine::document::area::Kind;
use crate::engine::document::object::{Object, Shape};
use crate::engine::geometry::distance_to_segment;
use crate::engine::render::text;
use iced::{Point, Rectangle, Size};

/// The thin edge that a shape can get, in points, and a little more.
const EDGE: f32 = 2.5;

/// What an object draws.
pub struct Traces {
    parts: Vec<Part>,
    /// Around all of them.
    bounds: Rectangle,
    /// A detail that is shown again elsewhere.
    source: Option<Rectangle>,
}

enum Part {
    /// From one point to the other, and this far around.
    Line(Point, Point, f32),
    Block(Rectangle),
}

impl Traces {
    pub fn of(object: &Object, scale: f32) -> Self {
        let edge = EDGE * scale;
        let stroke = object.ink.thickness.stroke(scale);
        let half = stroke / 2.0 + edge;
        let line = |points: &[Point]| -> Vec<Part> {
            let ends = points.windows(2);
            ends.map(|ends| Part::Line(ends[0], ends[1], half))
                .collect()
        };
        let bounds = object.bounds(scale).expand(edge);
        let mut source = None;
        let parts = match &object.shape {
            Shape::Arrow(arrow) => {
                let lines = arrow.outline(stroke);
                lines.flat_map(|points| line(&points)).collect()
            }
            Shape::Area(area) => match area.kind {
                Kind::Outline | Kind::Spotlight => line(&around(area.area)),
                Kind::Ellipse => line(&area.ellipse().collect::<Vec<_>>()),
                Kind::Full | Kind::Highlight => vec![Part::Block(bounds)],
                Kind::CallOut => {
                    source = Some(area.area);
                    let copy = area.enlarged();
                    let link = copy.and_then(|copy| area.link(copy));
                    let mut parts = line(&around(area.area));
                    parts.extend(link.map(|[from, to]| Part::Line(from, to, half)));
                    parts.extend(copy.map(|copy| Part::Block(copy.expand(half))));
                    parts
                }
            },
            Shape::Number(badge) => {
                let radius = object.ink.thickness.badge_radius(scale) + edge;
                vec![Part::Line(badge.at, badge.at, radius)]
            }
            Shape::Text(_) | Shape::Mask(_) => vec![Part::Block(bounds)],
        };
        Self {
            parts,
            bounds,
            source,
        }
    }

    pub fn touch(&self, other: &Self) -> bool {
        self.bounds.intersects(&other.bounds)
            && self
                .parts
                .iter()
                .any(|part| other.parts.iter().any(|other| part.touches(other)))
    }

    pub fn are_in(&self, area: Rectangle) -> bool {
        let area = Part::Block(area);
        self.parts.iter().any(|part| part.touches(&area))
    }

    /// Whether `other` lies on a detail that this one shows again.
    pub fn show_again(&self, other: &Self) -> bool {
        self.source.is_some_and(|source| other.are_in(source))
    }
}

impl Part {
    fn touches(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Block(a), Self::Block(b)) => a.intersects(b),
            (Self::Line(from, to, reach), Self::Block(block))
            | (Self::Block(block), Self::Line(from, to, reach)) => {
                let sides = around(*block);
                block.contains(*from)
                    || sides
                        .windows(2)
                        .any(|side| distance([*from, *to], [side[0], side[1]]) <= *reach)
            }
            (Self::Line(a, b, reach), Self::Line(c, d, other)) => {
                distance([*a, *b], [*c, *d]) <= reach + other
            }
        }
    }
}

/// The corners, back to the first one.
fn around(area: Rectangle) -> [Point; 5] {
    let Size { width, height } = area.size();
    let at = |x: f32, y: f32| Point::new(area.x + x, area.y + y);
    let first = at(0.0, 0.0);
    [
        first,
        at(width, 0.0),
        at(width, height),
        at(0.0, height),
        first,
    ]
}

/// Between two lines.
fn distance([a, b]: [Point; 2], [c, d]: [Point; 2]) -> f32 {
    let side = |from: Point, to: Point, point: Point| {
        let (way, away) = (to - from, point - from);
        way.x * away.y - way.y * away.x
    };
    let cross = side(a, b, c) * side(a, b, d) < 0.0 && side(c, d, a) * side(c, d, b) < 0.0;
    if cross {
        return 0.0;
    }
    [
        distance_to_segment(a, c, d),
        distance_to_segment(b, c, d),
        distance_to_segment(c, a, b),
        distance_to_segment(d, a, b),
    ]
    .into_iter()
    .fold(f32::INFINITY, f32::min)
}

/// Whether some of the letters of a text are outside of `visible`.
pub fn has_words_out_of(object: &Object, scale: f32, visible: Rectangle) -> bool {
    let Shape::Text(words) = &object.shape else {
        return false;
    };
    let size = text::measure(words, object.ink.thickness, scale);
    !Rectangle::new(words.at, size).is_within(&visible.expand(1.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::document::area::Area;
    use crate::engine::document::arrow::Arrow;
    use crate::engine::document::object::Ink;
    use crate::engine::geometry::between;

    fn traces(shape: Shape) -> Traces {
        let object = Object {
            id: 1,
            shape,
            ink: Ink::default(),
        };
        Traces::of(&object, 1.0)
    }

    fn arrow(from: (f32, f32), to: (f32, f32)) -> Traces {
        let [from, to] = [from, to].map(|(x, y)| Point::new(x, y));
        traces(Shape::Arrow(Arrow::straight(from, to)))
    }

    fn area(kind: Kind) -> Traces {
        let area = between(Point::new(100.0, 100.0), Point::new(300.0, 200.0));
        traces(Shape::Area(Area::new(area, kind)))
    }

    #[test]
    fn an_arrow_touches_what_its_line_goes_over() {
        let long = arrow((0.0, 0.0), (800.0, 600.0));
        assert!(!long.touch(&arrow((600.0, 50.0), (700.0, 100.0))));
        assert!(long.touch(&arrow((600.0, 50.0), (300.0, 500.0))));
        assert!(long.are_in(between(Point::new(390.0, 280.0), Point::new(420.0, 320.0))));
        assert!(!long.are_in(between(Point::new(500.0, 20.0), Point::new(790.0, 330.0))));
        // One that ends beside a line, as close as its thickness.
        assert!(arrow((50.0, 150.0), (94.0, 150.0)).touch(&area(Kind::Outline)));
    }

    #[test]
    fn what_is_inside_a_frame_does_not_touch_it() {
        let inside = between(Point::new(150.0, 130.0), Point::new(250.0, 170.0));
        for (kind, touches) in [
            (Kind::Outline, false),
            (Kind::Ellipse, false),
            (Kind::Full, true),
            (Kind::Highlight, true),
        ] {
            assert_eq!(area(kind).are_in(inside), touches, "{kind:?}");
        }
        let whole = between(Point::new(0.0, 0.0), Point::new(900.0, 900.0));
        assert!(area(Kind::Outline).are_in(whole));
    }
}
