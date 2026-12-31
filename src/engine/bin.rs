//! Photos to the system's bin and back. Nothing is deleted for good.

use super::save::beside;
use crate::i18n::{t, t_with};
use crate::trouble;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Whether a photo can come back from here. The bin of Windows keeps notes that
/// only it can change: there, it does that itself.
pub const CAN_PUT_BACK: bool = cfg!(unix);

/// A photo in the bin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Binned {
    /// Where it was.
    pub photo: PathBuf,
    /// Where it is.
    trashed: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BinError {
    pub photo: PathBuf,
    pub kind: io::ErrorKind,
    pub was_leaving: bool,
}

impl BinError {
    pub fn message(&self) -> String {
        let key = if self.was_leaving {
            "bin_failed"
        } else {
            "put_back_failed"
        };
        let path = self.photo.display().to_string();
        let reason = match self.kind {
            // Neither its disk nor the home folder has one for it.
            io::ErrorKind::Unsupported | io::ErrorKind::CrossesDevices if self.was_leaving => {
                t("cause_no_bin")
            }
            kind => trouble::plain(kind),
        };
        t_with(key, &[("path", &path), ("reason", reason)])
    }
}

/// Moves `photo` to the bin of its disk.
pub fn put_in(photo: &Path) -> Result<Binned, BinError> {
    dua_trash::trash(photo)
        .map(|item| Binned {
            photo: photo.to_path_buf(),
            trashed: item.trashed_path,
        })
        .map_err(|error| BinError {
            photo: photo.to_path_buf(),
            kind: trouble::noted(&format!("{} is not in the bin", photo.display()), &error),
            was_leaving: true,
        })
}

/// Moves it back where it was, or next to it when its name has been taken since.
/// Answers with its place.
pub fn put_back(binned: &Binned) -> Result<PathBuf, BinError> {
    let back = move_back(binned).map_err(|error| BinError {
        photo: binned.photo.clone(),
        kind: trouble::noted(
            &format!("{} is still in the bin", binned.photo.display()),
            &error,
        ),
        was_leaving: false,
    })?;
    // The note of the bin on what it no longer has. Without it nothing is lost.
    if let Some(note) = note_of(&binned.trashed) {
        let _ = fs::remove_file(note);
    }
    Ok(back)
}

fn move_back(binned: &Binned) -> io::Result<PathBuf> {
    if let Some(folder) = binned.photo.parent() {
        fs::create_dir_all(folder)?;
    }
    for path in beside(&binned.photo) {
        // A second name for the same file, which is refused when it is taken: a
        // rename would replace what has it.
        match fs::hard_link(&binned.trashed, &path) {
            Ok(()) => {
                fs::remove_file(&binned.trashed)?;
                return Ok(path);
            }
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            // The disks of cameras have no second names.
            Err(_) if path.symlink_metadata().is_err() => {
                fs::rename(&binned.trashed, &path)?;
                return Ok(path);
            }
            Err(error) => return Err(error),
        }
    }
    unreachable!("the names have no end")
}

/// "Trash/files/a.png" has its note in "Trash/info/a.png.trashinfo" (rules of
/// freedesktop.org).
fn note_of(trashed: &Path) -> Option<PathBuf> {
    let files = trashed.parent()?;
    let mut name = trashed.file_name()?.to_owned();
    name.push(".trashinfo");
    (files.file_name()? == "files").then(|| files.with_file_name("info").join(name))
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use crate::preferences::tests::Folder;

    /// What is in the bin of the tests: they run in a home folder of their own.
    fn is_noted(binned: &Binned) -> bool {
        note_of(&binned.trashed).is_some_and(|note| note.exists())
    }

    #[test]
    fn a_photo_goes_to_the_bin_and_comes_back() {
        let folder = Folder::new("bin");
        let photo = folder.0.join("photos").join("été 1.png");
        fs::create_dir_all(photo.parent().unwrap()).unwrap();
        fs::write(&photo, "one").unwrap();

        let binned = put_in(&photo).unwrap();
        assert!(!photo.exists() && is_noted(&binned));
        // Its folder can have gone too.
        fs::remove_dir(photo.parent().unwrap()).unwrap();
        assert_eq!(put_back(&binned), Ok(photo.clone()));
        assert_eq!(fs::read(&photo).unwrap(), b"one");
        assert!(!binned.trashed.exists() && !is_noted(&binned));
    }

    #[test]
    fn a_photo_that_comes_back_replaces_nothing() {
        let folder = Folder::new("bin-taken");
        let photo = folder.0.join("a.png");
        fs::write(&photo, "one").unwrap();
        let binned = put_in(&photo).unwrap();
        fs::write(&photo, "two").unwrap();

        let back = put_back(&binned).unwrap();
        assert_eq!(back, folder.0.join("a-2.png"));
        assert_eq!(fs::read(&photo).unwrap(), b"two");
        assert_eq!(fs::read(&back).unwrap(), b"one");

        // Emptied in the meantime, or never there.
        let gone = put_back(&binned).unwrap_err();
        assert_eq!(
            (gone.kind, gone.was_leaving),
            (io::ErrorKind::NotFound, false)
        );
        assert_eq!(fs::read_dir(&folder.0).unwrap().count(), 2);
        let missing = put_in(&folder.0.join("b.png")).unwrap_err();
        assert!(missing.was_leaving && missing.message().contains("b.png"));
    }
}
