//! From the choice of a region to the strip that the user has scrolled.

use super::{App, LONG_NOTICE, Message, Stage};
use crate::engine::background;
use crate::engine::capture::CaptureError;
use crate::engine::document::Document;
use crate::engine::span::{Origin, Taken};
use crate::i18n::t;
use crate::quick;
use crate::report::Ended;
use crate::scrolling::{self, Plan, Scrolled};
use iced::{Task, window};
use std::sync::Arc;

/// What the window needs once the strip is there.
#[derive(Debug, Clone)]
pub struct Strip {
    pub plan: Plan,
    pub origin: Origin,
}

pub type Answer = Option<Result<Option<Arc<Scrolled>>, CaptureError>>;

impl App {
    /// The window and the frozen screens leave: what is under them scrolls.
    pub(super) fn scroll(&mut self, plan: Plan, taken: Taken) -> Task<Message> {
        self.stage = Stage::Home { problem: None };
        self.veil = None;
        // The window that closes is not the end of the program.
        let old = self.id.replace(window::Id::unique());
        let closed = old.map_or_else(Task::none, window::close);
        self.is_awaited = true;
        let strip = Strip {
            plan: plan.clone(),
            origin: Origin {
                // It goes on outside of the screen.
                place: None,
                ..taken.origin
            },
        };
        let work = move || scrolling::run(&plan).map(|strip| strip.map(Arc::new));
        let followed = Task::perform(background::run(work), move |answer| {
            Message::Scrolled(strip.clone(), answer)
        });
        Task::batch([closed, followed])
    }

    /// The user has enough of it, or there is a reason to stop.
    pub(super) fn scrolled(&mut self, strip: Strip, answer: Answer) -> Task<Message> {
        // The capture keys work again.
        self.lock = None;
        let lost = || Err(CaptureError::Refused("no answer".to_string()));
        let scrolled = match answer.unwrap_or_else(lost) {
            Ok(Some(scrolled)) => scrolled,
            Ok(None) => return iced::exit(),
            Err(problem) => return self.has_not_scrolled(&problem),
        };
        let Some(scrolled) = Arc::into_inner(scrolled) else {
            return iced::exit();
        };
        let monitor = strip.plan.monitors[0].clone();
        let document = Document::new(Arc::new(scrolled.picture), monitor.scale).with_work();
        let taken = Taken {
            document,
            origin: strip.origin,
        };
        if self.is_straight() {
            return self.end_straight(taken);
        }
        let (id, opened) = window::open(crate::window_settings(true, None));
        self.id = Some(id);
        (self.is_awaited, self.drawn, self.is_full) = (true, None, true);
        self.resize(monitor.size, monitor.scale);
        self.show_taken(taken);
        self.start_readable();
        let said = if let Some(problem) = &scrolled.problem {
            tracing::warn!("the strip has ended: {problem:?}");
            self.warn(t("scroll_cut_short").to_string())
        } else if scrolled.gaps > 0 {
            self.say_for(t("scroll_has_gaps").to_string(), LONG_NOTICE)
        } else if scrolled.is_full {
            self.say_for(t("scroll_full").to_string(), LONG_NOTICE)
        } else {
            Task::none()
        };
        Task::batch([opened.discard(), self.load_photos(false), said])
    }

    fn has_not_scrolled(&mut self, problem: &CaptureError) -> Task<Message> {
        if let Some(request) = self.request.as_ref().filter(|_| self.is_straight()) {
            self.outcome.set(quick::fail(request, &problem.message()));
            return iced::exit();
        }
        self.outcome.set(Ended::Failed);
        self.stage = Stage::Home {
            problem: Some(problem.message()),
        };
        let (id, opened) = window::open(crate::window_settings(false, None));
        self.id = Some(id);
        (self.is_awaited, self.drawn, self.is_full) = (true, None, false);
        opened.discard()
    }
}
