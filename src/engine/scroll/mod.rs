//! A picture longer than the screen, made while the user scrolls.

mod bars;
mod fit;
mod motion;
mod page;
mod sides;
mod stays;
mod strip;
mod votes;

use crate::i18n::t;
use serde::Serialize;

pub use strip::{Step, Strip};

/// Why a strip is not all of the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Missing {
    /// Parts that went by too fast.
    Gaps,
    /// What comes after the largest size.
    Rest,
    /// The screen stopped answering.
    Screen,
}

impl Missing {
    pub fn sentence(self) -> &'static str {
        t(match self {
            Self::Gaps => "scroll_has_gaps",
            Self::Rest => "scroll_full",
            Self::Screen => "scroll_cut_short",
        })
    }
}

/// One sentence after the other.
pub fn sentences(missing: &[Missing]) -> String {
    let sentences: Vec<_> = missing.iter().map(|missing| missing.sentence()).collect();
    sentences.join(" ")
}
