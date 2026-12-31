//! What can be drawn on a picture.

use super::area::{Area, Kind};
use super::arrow::Arrow;
use super::badge::Badge;
use crate::engine::geometry::{Frame, between, distance_to_segment};
use crate::engine::render::text;
use colony_ui::theme::ACCENT_OVERRIDES;
use iced::{Font, Padding, Point, Rectangle, Size, Vector};
use serde::{Deserialize, Serialize};
use std::hash::{BuildHasher, RandomState};
use std::sync::LazyLock;

/// Never used twice in a document, and larger for a newer object.
pub type ObjectId = u64;

#[derive(Debug, Clone, PartialEq)]
pub struct Object {
    pub id: ObjectId,
    pub shape: Shape,
    /// Not used by a spotlight, nor by a mask that invents its colours.
    pub ink: Ink,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Shape {
    Arrow(Arrow),
    Area(Area),
    Text(Text),
    Number(Badge),
    Mask(Mask),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Text {
    /// The top left corner of the first line.
    pub at: Point,
    pub content: String,
    /// Kept with the text, so that a change of the dyslexia preference does
    /// not alter what was already placed.
    pub font: Font,
    pub dress: Dress,
    /// Where the lines are cut. `None` is as wide as what was typed.
    pub width: Option<f32>,
}

/// What makes a text readable whatever is under it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Dress {
    Plain,
    /// A line around the letters.
    #[default]
    Outline,
    /// A ground in the colour of the ink.
    Pill,
}

impl Dress {
    /// The ground around the letters, for letters of this size.
    pub fn padding(self, size: f32) -> Size {
        match self {
            Self::Pill => Size::new(size * 0.5, size * 0.16),
            Self::Plain | Self::Outline => Size::ZERO,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Mask {
    pub area: Rectangle,
    pub cover: Cover,
    /// Chooses the tints. Kept, so that they stay the same from one frame to
    /// the next and in the file.
    pub seed: u64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Cover {
    /// Squares of invented colours.
    #[default]
    Squares,
    /// One block, in the colour of the ink.
    Block,
}

impl Mask {
    pub fn new(area: Rectangle, cover: Cover) -> Self {
        Self {
            area,
            cover,
            // A different value at each call. The secret does not rest on it:
            // no hidden pixel takes part in the tints.
            seed: RandomState::new().hash_one(()),
        }
    }

    /// The pixels that are replaced: every one that the area touches.
    pub fn frame(&self, picture: Frame) -> Frame {
        Frame::covering(self.area, picture)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ink {
    pub colour: Colour,
    pub thickness: Thickness,
}

impl Default for Ink {
    fn default() -> Self {
        Self {
            colour: Colour::WHITE,
            thickness: Thickness::Medium,
        }
    }
}

/// Red, green and blue. It does not follow the theme: a finished picture has
/// to look the same everywhere.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Colour(pub [u8; 3]);

impl Colour {
    pub const WHITE: Self = Self([255; 3]);
    pub const GREEN: Self = Self([0x21, 0xa0, 0x4d]);
    pub const YELLOW: Self = Self([0xc8, 0xa8, 0x32]);
    pub const NEAR_BLACK: Self = Self([20, 24, 22]);

    /// White, then the Colony accents, each with the key of its name in the
    /// interface. Without amber: in a picture, it looks like the yellow.
    pub fn choices() -> impl Iterator<Item = (&'static str, Self)> {
        let accents = ACCENT_OVERRIDES
            .iter()
            .filter(|accent| accent.key != "amber");
        let accents = accents.map(|accent| {
            let [_, red, green, blue] = accent.color.to_be_bytes();
            let colour = Self([red, green, blue]);
            // The Colony green is too pale for a white digit. This one is the
            // green of the design.
            let is_green = accent.key == "green";
            (
                accent.label_key,
                if is_green { Self::GREEN } else { colour },
            )
        });
        [("colour_white", Self::WHITE)].into_iter().chain(accents)
    }

    /// The colour for a digit on this one: white as long as it can be read.
    pub fn for_text_on_it(self) -> Self {
        // 3 to 1 is the least contrast for large letters (WCAG 2, 1.4.3).
        if 1.05 / (self.luminance() + 0.05) >= 3.0 {
            Self::WHITE
        } else {
            Self::NEAR_BLACK
        }
    }

    /// How bright it looks, from 0 to 1 (WCAG 2). Asked for every pixel of an
    /// edge, so the powers are worked out once.
    pub fn luminance(self) -> f32 {
        static LINEAR: LazyLock<[f32; 256]> = LazyLock::new(|| {
            std::array::from_fn(|channel| {
                let share = channel as f32 / 255.0;
                if share <= 0.04045 {
                    share / 12.92
                } else {
                    ((share + 0.055) / 1.055).powf(2.4)
                }
            })
        });
        let [red, green, blue] = self.0.map(|channel| LINEAR[usize::from(channel)]);
        0.2126 * red + 0.7152 * green + 0.0722 * blue
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Thickness {
    Fine,
    #[default]
    Medium,
    Thick,
}

/// The sizes below are in points: `scale` is the number of pixels in one, 1.5
/// for a capture of a screen set to 150 %.
impl Thickness {
    pub const ALL: [Self; 3] = [Self::Fine, Self::Medium, Self::Thick];

    fn pick(self, sizes: [f32; 3], scale: f32) -> f32 {
        sizes[self as usize] * scale
    }

    pub fn stroke(self, scale: f32) -> f32 {
        self.pick([3.0, 6.0, 12.0], scale)
    }

    pub fn text_size(self, scale: f32) -> f32 {
        self.pick([18.0, 28.0, 48.0], scale)
    }

    /// The height of a marker, for a line of text.
    pub fn marker(self, scale: f32) -> f32 {
        self.pick([18.0, 26.0, 44.0], scale)
    }

    pub fn badge_radius(self, scale: f32) -> f32 {
        self.pick([14.0, 20.0, 32.0], scale)
    }
}

impl Object {
    /// The space it takes in the picture, its thickness included.
    pub fn bounds(&self, scale: f32) -> Rectangle {
        let stroke = self.ink.thickness.stroke(scale);
        match &self.shape {
            Shape::Arrow(arrow) => {
                let points: Vec<_> = arrow.outline(stroke).flatten().collect();
                around(&points).expand(stroke / 2.0)
            }
            Shape::Area(area) => area.bounds(stroke / 2.0),
            Shape::Text(text) => {
                let padding = text.dress.padding(self.ink.thickness.text_size(scale));
                Rectangle::new(text.at, text::measure(text, self.ink.thickness, scale))
                    .expand(Padding::from([padding.height, padding.width]))
            }
            Shape::Number(badge) => {
                let radius = self.ink.thickness.badge_radius(scale);
                Rectangle::new(
                    badge.at - Vector::new(radius, radius),
                    Size::new(radius * 2.0, radius * 2.0),
                )
            }
            Shape::Mask(mask) => mask.area,
        }
    }

    /// Whether the object is at `point`, give or take `reach`.
    pub fn is_at(&self, point: Point, reach: f32, scale: f32) -> bool {
        let stroke = self.ink.thickness.stroke(scale);
        let around_line = stroke / 2.0 + reach;
        match &self.shape {
            Shape::Arrow(arrow) => arrow.outline(stroke).any(|line| {
                line.windows(2)
                    .any(|ends| distance_to_segment(point, ends[0], ends[1]) <= around_line)
            }),
            Shape::Area(area) => area.is_at(point, around_line),
            Shape::Number(badge) => {
                badge.at.distance(point) <= self.ink.thickness.badge_radius(scale) + reach
            }
            Shape::Text(_) | Shape::Mask(_) => self.bounds(scale).expand(reach).contains(point),
        }
    }

    /// Whether a colour changes something in it.
    pub fn has_colour(&self) -> bool {
        match &self.shape {
            Shape::Area(area) => area.has_ink(),
            Shape::Mask(mask) => mask.cover == Cover::Block,
            _ => true,
        }
    }

    pub fn has_thickness(&self) -> bool {
        match &self.shape {
            Shape::Area(area) => {
                !matches!(area.kind, Kind::Full | Kind::Spotlight | Kind::Highlight)
            }
            Shape::Mask(_) => false,
            _ => true,
        }
    }

    pub fn moved(&self, by: Vector) -> Self {
        let mut object = self.clone();
        match &mut object.shape {
            Shape::Arrow(arrow) => *arrow = arrow.moved(by),
            Shape::Area(area) => *area = area.moved(by),
            Shape::Text(text) => text.at += by,
            Shape::Number(badge) => badge.at += by,
            Shape::Mask(mask) => mask.area = mask.area + by,
        }
        object
    }
}

/// The smallest rectangle that holds every point.
fn around(points: &[Point]) -> Rectangle {
    let Some(first) = points.first() else {
        return Rectangle::default();
    };
    points.iter().fold(between(*first, *first), |area, point| {
        area.union(&between(*point, *point))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn object(shape: Shape) -> Object {
        Object {
            id: 1,
            shape,
            ink: Ink::default(),
        }
    }

    #[test]
    fn a_rectangle_is_caught_by_its_line_only() {
        let area = between(Point::new(100.0, 100.0), Point::new(300.0, 200.0));
        let rectangle = object(Shape::Area(Area::new(area, Kind::Outline)));
        assert!(rectangle.is_at(Point::new(104.0, 150.0), 2.0, 1.0));
        assert!(rectangle.is_at(Point::new(200.0, 196.0), 2.0, 1.0));
        assert!(!rectangle.is_at(Point::new(200.0, 150.0), 2.0, 1.0));
        assert!(!rectangle.is_at(Point::new(90.0, 150.0), 2.0, 1.0));

        let mask = object(Shape::Mask(Mask::new(area, Cover::Squares)));
        assert!(mask.is_at(Point::new(200.0, 150.0), 2.0, 1.0));
    }

    #[test]
    fn an_arrow_is_caught_along_its_bend() {
        let arrow = object(Shape::Arrow(Arrow::curve(
            Point::new(0.0, 0.0),
            Point::new(100.0, 0.0),
            Point::new(100.0, 100.0),
        )));
        assert!(arrow.is_at(Point::new(75.0, 25.0), 1.0, 1.0));
        assert!(
            !arrow.is_at(Point::new(50.0, 50.0), 6.0, 1.0),
            "the straight way between its ends is empty"
        );
    }

    #[test]
    fn a_digit_can_be_read_on_every_colour() {
        assert_eq!(Colour::WHITE.for_text_on_it(), Colour::NEAR_BLACK);
        assert_eq!(Colour::GREEN.for_text_on_it(), Colour::WHITE);
        assert_eq!(
            Colour([0xc8, 0xa8, 0x32]).for_text_on_it(),
            Colour::NEAR_BLACK
        );
    }

    #[test]
    fn the_choices_are_white_and_the_accents() {
        let choices: Vec<_> = Colour::choices().collect();
        assert_eq!(choices.len(), ACCENT_OVERRIDES.len(), "all but amber");
        assert_eq!(
            choices[1],
            ("settings_accent_red", Colour([0xe0, 0x55, 0x55]))
        );
    }

    #[test]
    fn the_yellow_of_the_marker_is_the_one_of_the_bar() {
        let yellow = Colour::choices().find(|(name, _)| *name == "settings_accent_yellow");
        assert_eq!(yellow.unwrap().1, Colour::YELLOW);
    }

    #[test]
    fn two_masks_do_not_have_the_same_tints() {
        let area = Rectangle::default();
        let seed = || Mask::new(area, Cover::Squares).seed;
        assert_ne!(seed(), seed());
    }
}
