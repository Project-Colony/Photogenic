//! Photos that go from the pile or the table to the screen.

use super::{App, Message};
use crate::dates;
use crate::engine::photos::Photo as File;
use crate::engine::{background, unfinished};
use crate::i18n::{self, t};
use crate::on_screen::{self, Answer, MOST, Photo, Request};
use iced::{Point, Task};
use jiff::ZonedDateTime;
use std::path::PathBuf;

impl App {
    /// A photo that the hand has taken out of the row, or that P was pressed on.
    /// `at` is where the hand has let go of it, in the window.
    pub(super) fn keep_on_screen(&mut self, path: PathBuf, at: Option<Point>) -> Task<Message> {
        // Only a window that covers the screen knows where it is.
        let at = at.filter(|_| self.is_full);
        self.ask_for_the_screen(vec![path], at)
    }

    pub(super) fn keep_picked(&mut self) -> Task<Message> {
        let picked = self.table_of_photos.picked_photos().into_iter();
        let paths = picked.map(|photo| photo.path.clone()).collect();
        self.ask_for_the_screen(paths, None)
    }

    fn ask_for_the_screen(&mut self, mut paths: Vec<PathBuf>, at: Option<Point>) -> Task<Message> {
        let had_work = !paths.is_empty();
        paths.retain(|path| !unfinished::is_unfinished(path));
        let count = paths.len();
        if count == 0 {
            return if had_work {
                self.warn(t("work_not_finished").to_string())
            } else {
                Task::none()
            };
        }
        if count > MOST {
            // Not even their dates are read.
            return self.is_kept(Answer::Full, count);
        }
        let locale = i18n::locale();
        let dyslexia = colony_ui::is_dyslexia_font();
        let work = move || {
            let today = ZonedDateTime::now().date();
            let photo = |path: PathBuf| {
                let taken = File::read(path.clone()).map(|file| file.taken);
                let caption = taken.map(|taken| dates::caption(taken, today, locale));
                Photo {
                    path: std::path::absolute(&path).unwrap_or(path),
                    caption: caption.unwrap_or_default(),
                }
            };
            let mut photos: Vec<_> = paths.into_iter().map(photo).collect();
            let request = match at {
                Some(at) => Request::Lay {
                    photo: photos.swap_remove(0),
                    dyslexia,
                    at: (at.x, at.y),
                },
                None => Request::Switch { photos, dyslexia },
            };
            on_screen::ask(&request)
        };
        Task::perform(background::run(work), move |answer| {
            Message::Kept(answer.unwrap_or(Answer::Failed), count)
        })
    }

    pub(super) fn is_kept(&mut self, answer: Answer, count: usize) -> Task<Message> {
        let (said, is_problem) = answer.message(count);
        if is_problem {
            return self.warn(said);
        }
        // A photo lies under a window that covers the screen.
        if answer == Answer::Shown && self.is_full {
            let key = if count == 1 {
                "pin_shown_behind"
            } else {
                "pin_shown_behind_several"
            };
            return self.say(t(key).to_string());
        }
        self.say(said)
    }
}
