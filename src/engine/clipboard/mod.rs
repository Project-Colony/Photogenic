//! Copying the finished picture, and opening a copied one.
//!
//! Every function here waits for the desktop, a few seconds at most: call them
//! from a thread.

#[cfg_attr(target_os = "linux", path = "wayland.rs")]
#[cfg_attr(not(target_os = "linux"), path = "native.rs")]
mod system;

use super::open::OpenError;
use crate::i18n::t;
use std::path::PathBuf;

#[cfg(target_os = "linux")]
pub use system::{KEEPER, keep};
pub use system::{copy, paste};

/// What can be copied.
pub enum Copy<'a> {
    /// A PNG, and nothing else: a program that prefers text must not find any.
    Picture(&'a [u8]),
    /// Files: a folder takes them, a terminal their paths. With the picture when
    /// there is only one, for a chat.
    Files {
        paths: &'a [PathBuf],
        #[cfg_attr(
            not(target_os = "linux"),
            expect(dead_code, reason = "Windows and macOS copy the files alone")
        )]
        png: Option<&'a [u8]>,
    },
    Text(&'a str),
}

/// What a notification says of a copy, once everything is done.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(target_os = "linux", derive(serde::Serialize, serde::Deserialize))]
pub struct Announcement {
    pub text: String,
    /// The file that was saved too.
    pub file: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(
    not(target_os = "linux"),
    expect(dead_code, reason = "only a Wayland desktop refuses, or is silent")
)]
pub enum CopyError {
    /// The desktop has no way to copy without a window, GNOME for one.
    NotOnThisDesktop,
    TimedOut,
    Failed(String),
}

impl CopyError {
    pub fn message(&self) -> String {
        match self {
            Self::NotOnThisDesktop => t("copy_not_on_this_desktop").to_string(),
            Self::TimedOut => t("copy_timed_out").to_string(),
            Self::Failed(reason) => {
                tracing::warn!("no copy: {reason}");
                t("copy_failed").to_string()
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(
    not(target_os = "linux"),
    expect(dead_code, reason = "only a Wayland desktop refuses, or is silent")
)]
pub enum PasteError {
    /// The clipboard is empty, or holds something that is not a picture.
    NoPicture,
    NotOnThisDesktop,
    TimedOut,
    Failed(String),
    /// There is a picture, but it cannot be opened.
    Open(OpenError),
}

impl PasteError {
    pub fn message(&self) -> String {
        match self {
            Self::NoPicture => t("paste_no_picture").to_string(),
            Self::NotOnThisDesktop => t("paste_not_on_this_desktop").to_string(),
            Self::TimedOut => t("paste_timed_out").to_string(),
            Self::Failed(reason) => {
                tracing::warn!("no paste: {reason}");
                t("paste_failed").to_string()
            }
            Self::Open(error) => error.message(),
        }
    }
}
