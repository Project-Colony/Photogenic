//! The last step: the picture is copied, saved, or sent to another program.

use super::bin::{self, BinError, Binned};
use super::clipboard::{self, Announcement, CopyError};
use super::render::card;
use super::save;
use crate::i18n::{t, t_with};
use crate::trouble;
use iced::Font;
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
    /// Said with it: something is not as it should be.
    pub note: Option<String>,
    /// Also as a photo, in a white frame with this line under it. The copy is
    /// this one, and it is saved beside the other file.
    pub photo: Option<Caption>,
    /// Earlier files of the same picture that go to the bin once the rest is
    /// done.
    pub bin: Vec<PathBuf>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Caption {
    pub words: String,
    pub font: Font,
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
    /// The same picture in its white frame.
    pub photo: Option<Result<PathBuf, SaveError>>,
    pub binned: Vec<Result<Binned, BinError>>,
    /// A file that had to go to the bin is still where it was.
    pub leaves_a_file: bool,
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
        let saves = [&self.saved, &self.photo].into_iter().flatten();
        let saves = saves.filter_map(|saved| saved.as_ref().err().map(SaveError::message));
        let bin = self.binned.iter();
        let bin = bin.filter_map(|binned| binned.as_ref().err().map(BinError::message));
        let pipe = match &self.piped {
            Some(Err(kind)) => Some(t_with("pipe_failed", &[("reason", trouble::plain(*kind))])),
            _ => None,
        };
        copy.into_iter()
            .chain(saves)
            .chain(pipe)
            .chain(bin)
            .collect()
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

    let photo = wanted.photo.as_ref().map(|caption| {
        let unit = card::unit_for(picture.dimensions());
        save::png(&card::card(picture, &caption.words, caption.font, unit))
    });
    let photo = match photo.transpose() {
        Ok(photo) => photo,
        Err(error) => {
            let kind = trouble::noted("the photo does not become a PNG", &error);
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
        let shown = photo.as_ref().unwrap_or(&png);
        finished.copied = Some(copy(&clipboard::Copy::Picture(shown)));
    }
    finished.saved = wanted
        .save
        .map(|destination| save_to(destination, &png, &time));
    // Here the file has to exist first.
    if let (Some(Copied::File), Some(Ok(path))) = (wanted.copy, &finished.saved) {
        let files = clipboard::Copy::Files {
            paths: std::slice::from_ref(path),
            png: Some(&png),
        };
        finished.copied = Some(copy(&files));
    }
    if let (Some(photo), Some(Ok(path))) = (&photo, &finished.saved) {
        let path = as_photo(path);
        finished.photo = Some(written(&path, save::write_new(&path, photo), false));
    }
    if wanted.pipe {
        let mut output = io::stdout().lock();
        let sent = output.write_all(&png).and_then(|()| output.flush());
        finished.piped =
            Some(sent.map_err(|error| trouble::noted("nobody reads the picture", &error)));
    }
    if finished.problems().is_empty() {
        finished.binned = wanted.bin.iter().map(|file| bin::put_in(file)).collect();
    }
    let binned = finished.binned.iter().filter(|binned| binned.is_ok());
    finished.leaves_a_file = binned.count() < wanted.bin.len();
    if let Some(kept) = kept.filter(|_| wanted.announce && finished.problems().is_empty()) {
        let file = finished.file();
        let said = [Some(done(file)), wanted.note];
        let said: Vec<_> = said.into_iter().flatten().collect();
        kept.announce(&Announcement {
            text: said.join("\n"),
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
        leaves_a_file: !wanted.bin.is_empty(),
        ..Finished::default()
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
    self::written(&path, written, is_exact)
}

fn written(
    path: &Path,
    written: io::Result<PathBuf>,
    is_exact: bool,
) -> Result<PathBuf, SaveError> {
    written.map_err(|error| SaveError {
        path: path.to_path_buf(),
        kind: trouble::noted(&format!("cannot save {}", path.display()), &error),
        is_exact,
    })
}

/// "capture.png" has its photo in "capture-photo.png".
fn as_photo(path: &Path) -> PathBuf {
    let mut name = path.file_stem().unwrap_or_default().to_owned();
    name.push("-photo.png");
    path.with_file_name(name)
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
    #[test]
    fn a_photo_is_saved_beside_the_picture_that_it_shows() {
        let folder = Folder::new("finish-photo");
        let picture = RgbaImage::from_pixel(300, 180, image::Rgba([1, 2, 3, 255]));
        let wanted = Wanted {
            photo: Some(Caption {
                words: "14:07".to_string(),
                font: crate::engine::render::text::annotation_font(),
            }),
            ..saving(Destination::File(folder.0.join("a.png")))
        };
        let finished = finish(&picture, wanted);
        assert_eq!(finished.problems(), Vec::<String>::new());
        assert_eq!(open::file(finished.file().unwrap()).unwrap(), picture);
        let photo = finished.photo.unwrap().unwrap();
        assert_eq!(photo, folder.0.join("a-photo.png"));
        let photo = open::file(&photo).unwrap();
        assert!(photo.width() > 300 && photo.height() > 180 + 40);
    }

    /// The bin of the tests is the one of a home folder of their own.
    #[cfg(target_os = "linux")]
    #[test]
    fn an_earlier_file_goes_to_the_bin_only_once_the_new_one_is_there() {
        let folder = Folder::new("finish-bin");
        let picture = RgbaImage::new(5, 4);
        let first = folder.0.join("first.png");
        std::fs::write(&first, "a secret").unwrap();
        let wanted = |to: PathBuf| Wanted {
            bin: vec![first.clone()],
            ..saving(Destination::Exactly(to))
        };
        let failed = finish(&picture, wanted(folder.0.join("missing").join("a.png")));
        assert!(!failed.problems().is_empty() && first.exists());

        let done = finish(&picture, wanted(folder.0.join("a.png")));
        assert!(done.problems().is_empty() && !first.exists());
        assert_eq!(done.binned.len(), 1);
    }
}
