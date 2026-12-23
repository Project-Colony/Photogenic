//! Opening a picture: as it is, or with what can still be changed in it.

use super::{App, Message};
use crate::engine::background;
use crate::engine::document::Document;
use crate::engine::negative::{Drawer, FormError, Found, Sealed};
use crate::engine::{open, unfinished};
use crate::i18n::t;
use iced::Task;
use image::RgbaImage;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// A picture that is ready for the table.
pub struct Shown {
    pub document: Document,
    /// The file that it comes from.
    pub file: Option<PathBuf>,
    /// The file of the work that a stopped program has left.
    pub work: Option<PathBuf>,
    /// Why something that was drawn on it once cannot be changed.
    pub note: Option<Note>,
}

/// The key of a sentence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Note {
    /// As it has to be.
    Fact(&'static str),
    Problem(&'static str),
}

impl Note {
    /// A mask or the crop took something else with it.
    fn of(sealed: &Sealed) -> Option<Self> {
        sealed.has_laid.then_some(Self::Fact("negative_partly"))
    }
}

impl Shown {
    /// A picture without a file: pasted, or sent by another program.
    pub fn plain(picture: RgbaImage) -> Arc<Self> {
        Arc::new(Self {
            document: Document::new(Arc::new(picture), 1.0),
            file: None,
            work: None,
            note: None,
        })
    }
}

impl App {
    pub(super) fn open(&mut self, path: PathBuf) -> Task<Message> {
        let number = self.expect_a_picture();
        let drawer = self.drawer.clone();
        let work = move || read(&path, drawer.as_ref()).map(Arc::new);
        Task::perform(background::run(work), move |answer| {
            Message::Opened(number, answer)
        })
    }
}

fn read(path: &Path, drawer: Option<&Drawer>) -> Result<Shown, String> {
    if unfinished::is_unfinished(path) {
        return match unfinished::open(path) {
            Ok(sealed) => Ok(Shown {
                note: Note::of(&sealed),
                document: sealed.document,
                file: None,
                work: Some(path.to_path_buf()),
            }),
            Err(FormError::Newer) => Err(t("work_newer").to_string()),
            Err(FormError::Damaged) => {
                // It would be on top of the pile at each start.
                unfinished::discard(path);
                Err(t("work_damaged").to_string())
            }
        };
    }
    let (picture, bytes) = open::with_bytes(path).map_err(|problem| problem.message())?;
    let found = drawer.map_or(Found::Nothing, |drawer| drawer.find(path, &bytes));
    let note = match found {
        Found::Negative(sealed) => {
            return Ok(Shown {
                note: Note::of(&sealed),
                document: sealed.document,
                file: Some(path.to_path_buf()),
                work: None,
            });
        }
        Found::Nothing => None,
        Found::Flat => Some(Note::Fact("negative_flat")),
        Found::Changed => Some(Note::Problem("negative_changed")),
        Found::Newer => Some(Note::Problem("negative_newer")),
        Found::Damaged => Some(Note::Problem("negative_damaged")),
    };
    Ok(Shown {
        document: Document::new(Arc::new(picture), 1.0),
        file: Some(path.to_path_buf()),
        work: None,
        note,
    })
}
