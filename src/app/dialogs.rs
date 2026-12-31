//! What Photogenic asks of the system outside of its window: the dialogs that
//! pick a file, and its own next start.

use super::Message;
use crate::cli::REGION;
use crate::i18n::t;
use crate::{LATER, programs};
use iced::{Task, window};
use std::io;
use std::path::{Path, PathBuf};

const PICTURES: [&str; 4] = ["png", "jpg", "jpeg", "webp"];

/// `None` when the user gave up.
pub fn picture() -> Task<Option<PathBuf>> {
    let dialog = rfd::AsyncFileDialog::new()
        .set_title(t("dialog_open"))
        .add_filter(t("dialog_pictures"), &PICTURES);
    Task::future(async move { path(dialog.pick_file().await) })
}

pub fn folder() -> Task<Option<PathBuf>> {
    let dialog = rfd::AsyncFileDialog::new().set_title(t("dialog_folder"));
    Task::future(async move { path(dialog.pick_folder().await) })
}

/// The name of a new file. An extension is added when the user gave none.
pub fn new_file(folder: Option<PathBuf>) -> Task<Option<PathBuf>> {
    let mut dialog = rfd::AsyncFileDialog::new()
        .set_title(t("dialog_save"))
        .add_filter("PNG", &["png"])
        .set_file_name("capture.png");
    if let Some(folder) = folder.filter(|folder| folder.is_dir()) {
        dialog = dialog.set_directory(folder);
    }
    Task::future(async move { path(dialog.save_file().await).map(as_png) })
}

fn path(handle: Option<rfd::FileHandle>) -> Option<PathBuf> {
    handle.map(|handle| handle.path().to_path_buf())
}

/// The file holds a PNG, whatever its name says: a name in ".jpg" would lie.
fn as_png(mut path: PathBuf) -> PathBuf {
    let is_png = path
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("png"));
    if !is_png && let Some(name) = path.file_name() {
        let mut name = name.to_owned();
        name.push(".png");
        path.set_file_name(name);
    }
    path
}

/// Covers the screen, or gives it back.
pub fn set_full(is_full: bool) -> Task<Message> {
    let mode = if is_full {
        window::Mode::Fullscreen
    } else {
        window::Mode::Windowed
    };
    window::latest().and_then(move |id| window::set_mode(id, mode))
}

/// Another Photogenic, which captures the screen once this window has left it.
pub fn start_again() -> io::Result<()> {
    let mut program = programs::photogenic();
    program.arg(REGION).env(LATER, "1").spawn().map(|_| ())
}

/// A path with `~` for the home folder.
pub fn short(path: &Path) -> String {
    let below_home = dirs::home_dir().and_then(|home| {
        path.strip_prefix(home)
            .ok()
            .map(|rest| Path::new("~").join(rest))
    });
    below_home.as_deref().unwrap_or(path).display().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_saved_file_always_says_that_it_is_a_png() {
        for (given, kept) in [
            ("a.png", "a.png"),
            ("a.PNG", "a.PNG"),
            ("a", "a.png"),
            ("a.jpg", "a.jpg.png"),
            ("v1.2 final", "v1.2 final.png"),
        ] {
            assert_eq!(as_png(PathBuf::from(given)), PathBuf::from(kept));
        }
    }
}
