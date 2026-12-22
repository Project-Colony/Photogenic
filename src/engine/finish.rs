//! The last step: the picture is copied, saved, or both.

use super::clipboard::{self, CopyError};
use super::save;
use image::RgbaImage;
use jiff::ZonedDateTime;
use std::path::PathBuf;

/// Where the finished picture goes.
#[derive(Debug, Clone, Default)]
pub struct Wanted {
    pub copy: bool,
    pub save: Option<Destination>,
}

#[derive(Debug, Clone)]
pub enum Destination {
    /// A new file in this folder, named after the time.
    Folder(PathBuf),
    /// The file that the user named.
    File(PathBuf),
}

/// What became of each of the two, `None` for one that was not asked for. One
/// can fail and the other work: what worked is not lost.
#[derive(Debug, Clone)]
pub struct Finished {
    pub copied: Option<Result<(), CopyError>>,
    /// The file that was written, which can have a number after its name.
    pub saved: Option<Result<PathBuf, SaveError>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveError {
    pub path: PathBuf,
    pub reason: String,
}

impl SaveError {
    pub fn message(&self) -> String {
        crate::i18n::t_with(
            "save_failed",
            &[
                ("path", &self.path.display().to_string()),
                ("reason", &self.reason),
            ],
        )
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
        copy.into_iter().chain(save).collect()
    }
}

/// Copies and saves `picture`, which comes from `render::flatten`. Waits for
/// the disk and for the desktop: call it from a thread.
pub fn finish(picture: &RgbaImage, wanted: Wanted) -> Finished {
    let time = ZonedDateTime::now();
    let png = save::png(picture).map_err(|error| error.to_string());
    // The copy first: a slow disk must not hold it.
    let copied = wanted.copy.then(|| match &png {
        Ok(png) => clipboard::copy(png),
        Err(reason) => Err(CopyError::Failed(reason.clone())),
    });
    let saved = wanted.save.map(|destination| {
        let path = match destination {
            Destination::Folder(folder) => folder.join(save::file_name(&time)),
            Destination::File(file) => file,
        };
        png.and_then(|png| save::write_new(&path, &png).map_err(|error| error.to_string()))
            .map_err(|reason| SaveError { path, reason })
    });
    Finished { copied, saved }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::open;
    use crate::preferences::tests::Folder;

    #[test]
    fn a_named_file_and_a_folder_both_get_the_picture() {
        let folder = Folder::new("finish");
        let picture = RgbaImage::from_pixel(5, 4, image::Rgba([1, 2, 3, 255]));
        let named = folder.0.join("my picture.png");
        for (destination, expected) in [
            (Destination::File(named.clone()), Some(named.clone())),
            (
                Destination::File(named),
                Some(folder.0.join("my picture-2.png")),
            ),
            (Destination::Folder(folder.0.join("Photogenic")), None),
        ] {
            let finished = finish(
                &picture,
                Wanted {
                    copy: false,
                    save: Some(destination),
                },
            );
            assert!(finished.copied.is_none() && finished.problems().is_empty());
            let file = finished.saved.unwrap().unwrap();
            assert_eq!(open::file(&file).unwrap(), picture);
            assert!(expected.is_none_or(|expected| expected == file));
        }
    }

    #[test]
    fn a_failed_save_names_the_file() {
        let folder = Folder::new("finish-error");
        let blocked = folder.0.join("file");
        std::fs::write(&blocked, "").unwrap();
        let wanted = Wanted {
            copy: false,
            save: Some(Destination::Folder(blocked.clone())),
        };
        let problems = finish(&RgbaImage::new(1, 1), wanted).problems();
        assert_eq!(problems.len(), 1);
        assert!(problems[0].contains(&blocked.display().to_string()));
    }
}
