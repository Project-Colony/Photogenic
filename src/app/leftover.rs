//! The secret that stays behind: a mask on a photo that was already saved, or
//! copied, hides nothing in the first one.

use super::{After, App, Message, Sheet, Way};
use crate::engine::document::Document;
use iced::Task;
use std::path::PathBuf;
use std::sync::Arc;

/// A file, or a copy, that was made of the picture on the table.
pub struct Earlier {
    /// `None` for a copy.
    pub file: Option<PathBuf>,
    /// The picture as it was then.
    pub document: Arc<Document>,
}

/// What still shows what the masks hide now.
#[derive(Clone)]
pub struct Leftover {
    pub files: Vec<PathBuf>,
    pub was_copied: bool,
    /// What the user has asked for. `None` when everything is already kept.
    pub way: Option<Way>,
    pub after: After,
}

impl App {
    /// Ends the work, or asks first what becomes of an earlier photo without the
    /// mask.
    pub(super) fn end(&mut self, way: Way, after: After) -> Task<Message> {
        if let Some(desk) = self.desk_mut() {
            desk.release();
            desk.editor.finish_text();
        }
        let is_the_end = matches!(way, Way::Done | Way::Photo(_)) && !self.is_straight();
        if is_the_end && self.asks_about_the_first(Some(&way), &after) {
            return Task::none();
        }
        self.finish(way, after)
    }

    /// Whether the user has something to answer before `after`. Asked once for
    /// each picture.
    pub(super) fn asks_about_the_first(&mut self, way: Option<&Way>, after: &After) -> bool {
        let Some(document) = self.desk().map(|desk| desk.editor.document()) else {
            return false;
        };
        let shows = |earlier: &&Earlier| document.hides_more_than(&earlier.document);
        let earlier: Vec<_> = self.earlier.iter().filter(shows).collect();
        let files = earlier.iter().filter_map(|earlier| earlier.file.clone());
        let mut files: Vec<_> = files.filter(|file| file.is_file()).collect();
        files.dedup();
        let was_copied = earlier.iter().any(|earlier| earlier.file.is_none());
        if self.has_answered || files.is_empty() && !was_copied {
            return false;
        }
        self.sheet = Some(Sheet::Leftover(Arc::new(Leftover {
            files,
            was_copied,
            way: way.cloned(),
            after: after.clone(),
        })));
        true
    }

    /// `to_bin`: the earlier files go to the bin once the rest is done.
    pub(super) fn answer_leftover(&mut self, leftover: &Leftover, to_bin: bool) -> Task<Message> {
        self.sheet = None;
        self.has_answered = true;
        if to_bin {
            self.to_bin = leftover.files.clone();
        }
        match &leftover.way {
            Some(way) => self.finish(way.clone(), leftover.after.clone()),
            None if to_bin => self.finish(Way::Tidy, leftover.after.clone()),
            None => self.go(leftover.after.clone()),
        }
    }
}
