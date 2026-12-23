//! The variants of the tools: what a second press on a tool offers.

use super::area::Kind;
use super::arrow::Heads;
use super::badge::Count;
use super::object::{Cover, Dress, Shape};
use serde::{Deserialize, Serialize};

/// What the crop tool does.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Trim {
    /// Keeps a rectangle.
    #[default]
    Frame,
    /// Takes a band out, and joins what is on both sides of it.
    Band,
}

/// One of them, with the tool it belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Variant {
    Arrow(Heads),
    Area(Kind),
    Text(Dress),
    Number(Count),
    Mask(Cover),
    Crop(Trim),
}

impl Variant {
    /// The one that `shape` has. An arrow that was turned around has no variant
    /// of its own.
    pub fn of(shape: &Shape) -> Self {
        match shape {
            Shape::Arrow(arrow) if arrow.heads == Heads::Start => Self::Arrow(Heads::End),
            Shape::Arrow(arrow) => Self::Arrow(arrow.heads),
            Shape::Area(area) => Self::Area(area.kind),
            Shape::Text(text) => Self::Text(text.dress),
            Shape::Number(badge) => Self::Number(badge.count),
            Shape::Mask(mask) => Self::Mask(mask.cover),
        }
    }
}

/// The ones in use, for the next objects.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Variants {
    pub arrow: Heads,
    pub area: Kind,
    pub text: Dress,
    pub number: Count,
    pub mask: Cover,
    pub crop: Trim,
}

impl Variants {
    pub fn set(&mut self, variant: Variant) {
        match variant {
            Variant::Arrow(heads) => self.arrow = heads,
            Variant::Area(kind) => self.area = kind,
            Variant::Text(dress) => self.text = dress,
            Variant::Number(count) => self.number = count,
            Variant::Mask(cover) => self.mask = cover,
            Variant::Crop(trim) => self.crop = trim,
        }
    }
}
