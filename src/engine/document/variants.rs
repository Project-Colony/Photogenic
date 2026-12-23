//! The variants of the tools: what a second press on a tool offers.

use super::area::Kind;
use super::arrow::Heads;
use super::badge::Count;
use super::object::{Cover, Dress};
use serde::{Deserialize, Serialize};

/// One of them, with the tool it belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Variant {
    Arrow(Heads),
    Area(Kind),
    Text(Dress),
    Number(Count),
    Mask(Cover),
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
}

impl Variants {
    pub fn set(&mut self, variant: Variant) {
        match variant {
            Variant::Arrow(heads) => self.arrow = heads,
            Variant::Area(kind) => self.area = kind,
            Variant::Text(dress) => self.text = dress,
            Variant::Number(count) => self.number = count,
            Variant::Mask(cover) => self.mask = cover,
        }
    }
}
