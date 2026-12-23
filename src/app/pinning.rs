//! Photos that go from the pile or the table to the screen.

use super::{App, Message};
use crate::dates;
use crate::engine::photos::Photo as File;
use crate::engine::{background, unfinished};
use crate::i18n::{self, t};
use crate::on_screen::{self, Answer, Request};
use iced::{Point, Task};
use jiff::ZonedDateTime;
use std::path::PathBuf;

impl App {
    /// `at` is where the hand has let go of the photo, in the window.
    pub(super) fn keep_on_screen(&mut self, path: PathBuf, at: Option<Point>) -> Task<Message> {
        if unfinished::is_unfinished(&path) {
            return self.warn(t("work_not_finished").to_string());
        }
        // Only a window that covers the screen knows where it is.
        let at = at.filter(|_| self.is_full).map(|at| (at.x, at.y));
        let locale = i18n::locale();
        let dyslexia = colony_ui::is_dyslexia_font();
        let work = move || {
            let today = ZonedDateTime::now().date();
            let taken = File::read(path.clone()).map(|file| file.taken);
            let caption = taken.map(|taken| dates::caption(taken, today, locale));
            on_screen::ask(&Request {
                photo: std::path::absolute(&path).unwrap_or(path),
                caption: caption.unwrap_or_default(),
                dyslexia,
                at,
            })
        };
        Task::perform(background::run(work), |answer| {
            Message::Kept(answer.unwrap_or(Answer::Failed))
        })
    }

    pub(super) fn is_kept(&mut self, answer: Answer) -> Task<Message> {
        let (said, is_problem) = answer.message();
        if is_problem {
            return self.warn(said.to_string());
        }
        // A photo lies under a window that covers the screen.
        let said = if answer == Answer::Shown && self.is_full {
            t("pin_shown_behind")
        } else {
            said
        };
        self.say(said.to_string())
    }
}
