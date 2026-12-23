//! Photos that stay on the screen, above the windows, on every workspace.
//!
//! They are shown by a small process of their own: one for all of them, without
//! iced, that ends with the last one. A window of Photogenic asks it to show some
//! photos, and to take them away the second time.

#[cfg(target_os = "linux")]
mod pinned;
#[cfg_attr(target_os = "linux", path = "wall.rs")]
#[cfg_attr(not(target_os = "linux"), path = "none.rs")]
mod system;

use crate::i18n::{t, t_with};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[cfg(target_os = "linux")]
pub use system::{SHOWER, run};
pub use system::{ask, take_away};

/// Whether a photo can stay on the screen on this system.
pub const IS_HERE: bool = cfg!(target_os = "linux");

/// How many photos there can be at a time. A whole folder can be chosen on the
/// table by mistake, and nobody could take that many away one by one.
pub const MOST: usize = 8;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Request {
    /// Shows these photos, or takes them away when all of them are there.
    Switch {
        photos: Vec<Photo>,
        dyslexia: bool,
    },
    /// Lays a photo where the hand has let go of it: its middle, in points from
    /// the corner of the screen in use. It can be there already, elsewhere.
    Lay {
        photo: Photo,
        dyslexia: bool,
        at: (f32, f32),
    },
    TakeAway(Vec<PathBuf>),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Photo {
    pub path: PathBuf,
    /// What is written under it.
    pub caption: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Answer {
    Shown,
    TakenAway,
    /// There would be more than [`MOST`]: nothing has changed.
    Full,
    /// The desktop has nothing to lay a photo on.
    NotHere,
    /// One of the photos cannot be opened. The others are shown.
    Unreadable,
    Failed,
}

impl Answer {
    /// The sentence about `count` photos, and whether it is about a problem.
    pub fn message(self, count: usize) -> (String, bool) {
        let words = |one, several| t(if count == 1 { one } else { several }).to_string();
        match self {
            Self::Shown => (words("pin_shown", "pin_shown_several"), false),
            Self::TakenAway => (words("pin_taken_away", "pin_taken_away_several"), false),
            Self::Full => {
                let most = MOST.to_string();
                (t_with("pin_full", &[("most", &most)]), true)
            }
            Self::NotHere => (t("pin_not_here").to_string(), true),
            Self::Unreadable => (words("pin_unreadable", "pin_unreadable_one"), true),
            Self::Failed => (t("pin_failed").to_string(), true),
        }
    }
}
