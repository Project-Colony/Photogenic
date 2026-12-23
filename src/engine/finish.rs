//! The last step: the picture is copied, saved, or sent to another program.

use super::clipboard::{self, Announcement, CopyError};
use super::save;
use crate::i18n::{t, t_with};
use crate::trouble;
use image::RgbaImage;
use jiff::ZonedDateTime;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// Where the finished picture goes.
#[derive(Debug, Clone, Default)]
pub struct Wanted {
    pub copy: Option<Copied>,
    pub save: Option<Destination>,
    /// Also to standard output, for the program that started this one.
    pub pipe: bool,
    /// Whether a notification says that it is done.
    pub announce: bool,
}

/// What the clipboard gets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Copied {
    Picture,
    /// The file that is saved, its path and the picture together.
    File,
}

#[derive(Debug, Clone)]
pub enum Destination {
    /// A new file in this folder, named after the time and, when it is given,
    /// after the program that was captured.
    Folder {
        folder: PathBuf,
        program: Option<String>,
    },
    /// The file that the user named, or the next free name.
    File(PathBuf),
    /// This file or none, for a script.
    Exactly(PathBuf),
    /// Already there: the picture has not changed since.
    Saved(PathBuf),
}

/// What became of each, `None` for one that was not asked for. One can fail
/// and the other work: what worked is not lost.
#[derive(Debug, Clone, Default)]
pub struct Finished {
    pub copied: Option<Result<(), CopyError>>,
    /// The file that was written, which can have a number after its name.
    pub saved: Option<Result<PathBuf, SaveError>>,
    pub piped: Option<Result<(), io::ErrorKind>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveError {
    pub path: PathBuf,
    pub kind: io::ErrorKind,
    /// A script or the user gave this name, and no other will do.
    pub is_exact: bool,
}

impl SaveError {
    pub fn message(&self) -> String {
        let path = self.path.display().to_string();
        if self.is_exact && self.kind == io::ErrorKind::AlreadyExists {
            return t_with("output_taken", &[("path", &path)]);
        }
        let has_folder = self.path.parent().is_some_and(Path::is_dir);
        let reason = match self.kind {
            io::ErrorKind::NotFound if self.is_exact && !has_folder => t("cause_no_folder"),
            // A folder that is there and refuses new files, as in /proc.
            io::ErrorKind::NotFound if has_folder => t("cause_refused"),
            kind => trouble::plain(kind),
        };
        t_with("save_failed", &[("path", &path), ("reason", reason)])
    }
}

impl Finished {
    /// The sentences for what failed.
    pub fn problems(&self) -> Vec<String> {
        let copy = match &self.copied {
            Some(Err(error)) => Some(error.message()),
            _ => None,
        };
        let save = match &self.saved {
            Some(Err(error)) => Some(error.message()),
            _ => None,
        };
        let pipe = match &self.piped {
            Some(Err(kind)) => Some(t_with("pipe_failed", &[("reason", trouble::plain(*kind))])),
            _ => None,
        };
        copy.into_iter().chain(save).chain(pipe).collect()
    }

    pub fn file(&self) -> Option<&Path> {
        self.saved.as_ref()?.as_deref().ok()
    }

    pub fn is_copied(&self) -> bool {
        matches!(self.copied, Some(Ok(())))
    }

    pub fn is_piped(&self) -> bool {
        matches!(self.piped, Some(Ok(())))
    }
}

/// What became of a capture that was copied, and saved to `file`.
fn done(file: Option<&Path>) -> String {
    match file {
        Some(file) => t_with("quick_done", &[("path", &file.display().to_string())]),
        None => t("copied").to_string(),
    }
}

/// Copies and saves `picture`, which comes from `render::flatten`. Waits for
/// the disk and for the desktop: call it from a thread.
pub fn finish(picture: &RgbaImage, wanted: Wanted) -> Finished {
    let time = ZonedDateTime::now();
    let png = match save::png(picture) {
        Ok(png) => png,
        Err(error) => {
            let kind = trouble::noted("the picture does not become a PNG", &error);
            return failed(&wanted, kind);
        }
    };

    let mut finished = Finished::default();
    let mut kept = None;
    let mut copy = |what: &clipboard::Copy| {
        let copied = clipboard::copy(what);
        copied.map(|copy| kept = Some(copy))
    };
    // The copy first: a slow disk must not hold it.
    if wanted.copy == Some(Copied::Picture) {
        finished.copied = Some(copy(&clipboard::Copy::Picture(&png)));
    }
    finished.saved = wanted
        .save
        .map(|destination| save_to(destination, &png, &time));
    // Here the file has to exist first.
    if let (Some(Copied::File), Some(Ok(path))) = (wanted.copy, &finished.saved) {
        finished.copied = Some(copy(&clipboard::Copy::File { path, png: &png }));
    }
    if wanted.pipe {
        let mut output = io::stdout().lock();
        let sent = output.write_all(&png).and_then(|()| output.flush());
        finished.piped =
            Some(sent.map_err(|error| trouble::noted("nobody reads the picture", &error)));
    }
    if let Some(kept) = kept.filter(|_| wanted.announce && finished.problems().is_empty()) {
        let file = finished.file();
        kept.announce(&Announcement {
            text: done(file),
            file: file.map(Path::to_path_buf),
        });
    }
    finished
}

fn failed(wanted: &Wanted, kind: io::ErrorKind) -> Finished {
    Finished {
        copied: wanted
            .copy
            .map(|_| Err(CopyError::Failed(kind.to_string()))),
        saved: wanted.save.as_ref().map(|destination| {
            let (Destination::Folder { folder: path, .. }
            | Destination::File(path)
            | Destination::Exactly(path)
            | Destination::Saved(path)) = destination;
            Err(SaveError {
                path: path.clone(),
                kind,
                is_exact: matches!(destination, Destination::Exactly(_)),
            })
        }),
        piped: wanted.pipe.then_some(Err(kind)),
    }
}

fn save_to(
    destination: Destination,
    png: &[u8],
    time: &ZonedDateTime,
) -> Result<PathBuf, SaveError> {
    let is_exact = matches!(destination, Destination::Exactly(_));
    let (path, written) = match destination {
        Destination::Folder { folder, program } => {
            let path = folder.join(save::file_name(time, program.as_deref()));
            let written = save::write_new(&path, png);
            (path, written)
        }
        Destination::File(path) => {
            let written = save::write_new(&path, png);
            (path, written)
        }
        Destination::Exactly(path) => {
            let written = save::write_exactly(&path, png);
            (path, written)
        }
        Destination::Saved(path) => return Ok(path),
    };
    written.map_err(|error| {
        let kind = trouble::noted(&format!("cannot save {}", path.display()), &error);
        SaveError {
            path,
            kind,
            is_exact,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::open;
    use crate::preferences::tests::Folder;

    fn saving(destination: Destination) -> Wanted {
        Wanted {
            save: Some(destination),
            ..Wanted::default()
        }
    }

    #[test]
    fn a_named_file_and_a_folder_both_get_the_picture() {
        let folder = Folder::new("finish");
        let picture = RgbaImage::from_pixel(5, 4, image::Rgba([1, 2, 3, 255]));
        let named = folder.0.join("my picture.png");
        let inside = Destination::Folder {
            folder: folder.0.join("Photogenic"),
            program: Some("kitty".to_string()),
        };
        for (destination, expected) in [
            (Destination::Exactly(named.clone()), Some(named.clone())),
            (
                Destination::File(named.clone()),
                Some(folder.0.join("my picture-2.png")),
            ),
            (inside, None),
        ] {
            let finished = finish(&picture, saving(destination));
            assert!(finished.copied.is_none() && finished.problems().is_empty());
            let file = finished.saved.unwrap().unwrap();
            assert_eq!(open::file(&file).unwrap(), picture);
            assert!(expected.is_none_or(|expected| expected == file));
        }
        let taken = finish(&picture, saving(Destination::Exactly(named)));
        let problem = &taken.problems()[0];
        assert!(problem.contains("my picture.png") && problem.contains("already exists"));

        // A folder is made for the captures, not for a name typed by hand.
        let nowhere = folder.0.join("no such folder").join("a.png");
        let failed = finish(&picture, saving(Destination::Exactly(nowhere)));
        assert!(failed.problems()[0].contains("folder does not exist"));
    }

    #[test]
    fn a_failed_save_names_the_file_and_copies_no_file() {
        let folder = Folder::new("finish-error");
        let blocked = folder.0.join("file");
        std::fs::write(&blocked, "").unwrap();
        let wanted = Wanted {
            copy: Some(Copied::File),
            ..saving(Destination::Folder {
                folder: blocked.clone(),
                program: None,
            })
        };
        let finished = finish(&RgbaImage::new(1, 1), wanted);
        assert!(finished.copied.is_none());
        let problems = finished.problems();
        assert_eq!(problems.len(), 1);
        assert!(problems[0].contains(&blocked.display().to_string()));
    }
}
