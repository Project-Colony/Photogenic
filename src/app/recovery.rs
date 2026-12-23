//! Keeping the work in progress for the day the program stops, and taking it up
//! again.

use super::{App, Message};
use crate::engine::document::Document;
use crate::engine::{background, unfinished};
use iced::Task;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

/// A hand that draws changes the picture at each move: this waits for it.
const PAUSE: Duration = Duration::from_millis(800);
/// Writing one of 100 million pixels takes seconds: once it has been written, this
/// many of them add a second to the pause, beyond the first `USUAL` ones.
const A_SECOND: u64 = 1_000_000;
const USUAL: u64 = 40_000_000;

/// Before the work on so many pixels is written. All of it could be lost until the
/// first time.
fn pause(pixels: u64, is_written: bool) -> Duration {
    let more = if is_written {
        pixels.saturating_sub(USUAL) / A_SECOND
    } else {
        0
    };
    PAUSE + Duration::from_secs(more)
}

/// What is written of the picture on the table.
#[derive(Default)]
pub struct Recovery {
    bench: Option<unfinished::Bench>,
    /// What it holds.
    written: Option<Arc<Document>>,
    /// A write is about to come, or on its way.
    is_busy: bool,
    /// The file that this work comes from, left by a program that has stopped.
    pub source: Option<PathBuf>,
}

impl App {
    /// Has the work written once it has changed. Nothing stays of it when it is
    /// copied, saved or taken back.
    pub(super) fn settle_work(&mut self) -> Task<Message> {
        if self.session_folder.is_none() {
            return Task::none();
        }
        let Some(document) = self.unkept() else {
            self.end_work();
            return Task::none();
        };
        let recovery = &self.recovery;
        let is_written = |written: &Arc<Document>| written.is_same_work(document);
        if recovery.is_busy || recovery.written.as_ref().is_some_and(is_written) {
            return Task::none();
        }
        let frame = document.frame();
        self.recovery.is_busy = true;
        let pixels = u64::from(frame.width) * u64::from(frame.height);
        let pause = if cfg!(test) {
            Duration::ZERO
        } else {
            pause(pixels, self.recovery.written.is_some())
        };
        let wait = background::run(move || std::thread::sleep(pause));
        Task::perform(wait, |_| Message::KeepWork)
    }

    fn unkept(&self) -> Option<&Document> {
        let document = self.desk()?.editor.document();
        document.has_unkept_work().then_some(document)
    }

    pub(super) fn keep_work(&mut self) -> Task<Message> {
        self.recovery.is_busy = false;
        let Some(document) = self.unkept().map(|work| Arc::new(work.snapshot())) else {
            return Task::none();
        };
        let bench = match (&self.recovery.bench, &self.session_folder) {
            (Some(bench), _) => Ok(bench.clone()),
            (None, Some(folder)) => unfinished::Bench::new(folder),
            (None, None) => return Task::none(),
        };
        let bench = match bench {
            Ok(bench) => bench,
            Err(error) => {
                tracing::warn!("no place for the work in progress: {error}");
                // It would fail again at each change.
                self.session_folder = None;
                return Task::none();
            }
        };
        self.recovery.bench = Some(bench.clone());
        self.recovery.is_busy = true;
        let written = document.clone();
        let work = move || bench.write(&document);
        Task::perform(background::run(work), move |answer| {
            if let Some(Err(error)) = &answer {
                tracing::warn!("the work in progress is not kept: {error}");
            }
            Message::WorkKept(written.clone(), matches!(answer, Some(Ok(()))))
        })
    }

    pub(super) fn work_kept(&mut self, written: Arc<Document>, is_there: bool) {
        self.recovery.is_busy = false;
        if self.recovery.bench.is_none() {
            // It has ended since.
            return;
        }
        self.recovery.written = Some(written);
        if let Some(source) = self.recovery.source.take_if(|_| is_there) {
            unfinished::discard(&source);
        }
    }

    /// The work is over, or given up.
    pub(super) fn end_work(&mut self) {
        let recovery = std::mem::take(&mut self.recovery);
        self.recovery.is_busy = recovery.is_busy;
        if let Some(bench) = recovery.bench {
            bench.clear();
        }
        if let Some(source) = recovery.source {
            unfinished::discard(&source);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_page_is_written_at_once_and_then_from_time_to_time() {
        assert_eq!(pause(200_000_000, false), PAUSE);
        assert!(pause(200_000_000, true) > Duration::from_secs(60));
        assert_eq!(pause(3_000_000, true), PAUSE);
    }
}
