//! Photos that stay on the screen, above the windows, on every workspace.
//!
//! They are shown by a small process of their own: one for all of them, without
//! iced, that ends with the last one. A window of Photogenic asks it to show a
//! photo, and to take it away the second time.

#[cfg(target_os = "linux")]
mod pinned;
#[cfg_attr(target_os = "linux", path = "wall.rs")]
#[cfg_attr(not(target_os = "linux"), path = "none.rs")]
mod system;

use crate::i18n::t;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub use system::ask;
#[cfg(target_os = "linux")]
pub use system::{SHOWER, run};

/// Whether a photo can stay on the screen on this system.
pub const IS_HERE: bool = cfg!(target_os = "linux");

/// A photo to show, or to take away when it is there.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Request {
    pub photo: PathBuf,
    /// What is written under it.
    pub caption: String,
    /// In the font for dyslexia.
    pub dyslexia: bool,
    /// Where the hand has put its middle, in points from the corner of the
    /// screen in use. `None` for a corner of that screen.
    pub at: Option<(f32, f32)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Answer {
    Shown,
    TakenAway,
    /// The desktop has nothing to lay a photo on.
    NotHere,
    /// The photo cannot be opened.
    Unreadable,
    Failed,
}

impl Answer {
    /// The sentence for the user, and whether it is about a problem.
    pub fn message(self) -> (&'static str, bool) {
        match self {
            Self::Shown => (t("pin_shown"), false),
            Self::TakenAway => (t("pin_taken_away"), false),
            Self::NotHere => (t("pin_not_here"), true),
            Self::Unreadable => (t("pin_unreadable"), true),
            Self::Failed => (t("pin_failed"), true),
        }
    }
}
