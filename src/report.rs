//! What a capture ends with, for the program that asked for it.

use crate::cli::{Ending, Place, Request};
use crate::engine::document::Document;
use crate::engine::finish::Finished;
use crate::engine::scroll::Missing;
use crate::engine::span::Origin;
use serde::Serialize;
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::{Arc, Mutex, PoisonError};

/// The status of the program. 0 and 2 are the usual ones of the shell.
const FAILED: u8 = 1;
const WRONG_USE: u8 = 2;
const CANCELLED: u8 = 3;

/// `--json`. No title of a window: it can hold anything.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Report {
    pub path: Option<PathBuf>,
    pub copied: bool,
    pub width: u32,
    pub height: u32,
    pub monitor: Option<String>,
    pub program: Option<String>,
    /// Only for a page that was scrolled, and empty when it is whole.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub missing: Option<Vec<Missing>>,
}

/// What was done with one picture: the editor can copy it and save it more
/// than once.
#[derive(Debug, Clone, Default)]
pub struct Done {
    is_copied: bool,
    is_piped: bool,
    files: Vec<PathBuf>,
}

impl Done {
    pub fn add(&mut self, finished: &Finished) {
        self.is_copied |= finished.is_copied();
        self.is_piped |= finished.is_piped();
        self.files.extend(finished.file().map(PathBuf::from));
    }

    /// Whether nothing is missing of what a command asked for. A script goes
    /// on with a file as soon as the status is 0.
    pub fn has_everything(&self, ending: &Ending, keep_files: bool) -> bool {
        let Ending::Straight { copy, to } = ending else {
            return true;
        };
        let is_there = match to {
            Place::File(file) => self.files.contains(file),
            Place::Pipe => self.is_piped,
            Place::Folder => !keep_files || !self.files.is_empty(),
        };
        is_there && (self.is_copied || !copy)
    }

    /// For `ending`, which names the file to tell of when there are several.
    pub fn report(&self, ending: Option<&Ending>, document: &Document, origin: &Origin) -> Report {
        let asked = match ending {
            Some(Ending::Straight {
                to: Place::File(file),
                ..
            }) => self.files.iter().find(|path| *path == file),
            _ => None,
        };
        let visible = document.visible();
        let screen = origin.screen_of(document.visible_in_the_capture());
        Report {
            path: asked.or(self.files.last()).cloned(),
            copied: self.is_copied,
            width: visible.width,
            height: visible.height,
            monitor: screen.map(|((name, _), _)| name.clone()),
            program: origin.program.clone(),
            missing: origin.missing.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ended {
    Done(Report),
    /// It is there, but not whole. The reason has already been given.
    Partly(Report),
    /// The reason has already been given.
    Failed,
    /// Nothing was copied or saved, and nothing went wrong.
    Cancelled,
    /// The command line could not be understood.
    WrongUse,
    /// The user wants this instead, after a countdown.
    Later(Request),
}

impl Ended {
    /// Answers whoever started the program.
    pub fn answer(self, wants_json: bool) -> ExitCode {
        match self {
            Self::Done(report) if wants_json => tell(&report),
            Self::Done(_) => ExitCode::SUCCESS,
            Self::Partly(report) => {
                if wants_json {
                    // It has failed already.
                    let _ = tell(&report);
                }
                ExitCode::from(FAILED)
            }
            Self::Failed => ExitCode::from(FAILED),
            Self::WrongUse => ExitCode::from(WRONG_USE),
            Self::Cancelled => ExitCode::from(CANCELLED),
            Self::Later(request) => ExitCode::from(start_again(&request)),
        }
    }
}

fn tell(report: &Report) -> ExitCode {
    match serde_json::to_string(report) {
        Ok(line) => print(&line),
        Err(error) => {
            // A path that is not Unicode cannot be told.
            eprintln!("{error}");
            ExitCode::from(FAILED)
        }
    }
}

/// Writes `line` on standard output. A reader that has left did not want it,
/// and what the program had to do is done.
pub fn print(line: &str) -> ExitCode {
    match writeln!(io::stdout(), "{line}") {
        Err(error) if error.kind() != io::ErrorKind::BrokenPipe => {
            eprintln!("{error}");
            ExitCode::from(FAILED)
        }
        _ => ExitCode::SUCCESS,
    }
}

/// Becomes another run of the same program. Whoever waits for this one still
/// gets the answer, on the same output. Returns only when that fails.
#[cfg(target_os = "linux")]
fn start_again(request: &Request) -> u8 {
    use std::os::unix::process::CommandExt;
    let error = std::process::Command::new(crate::shortcuts::program())
        .args(request.to_args())
        .exec();
    tracing::error!("cannot start again: {error}");
    eprintln!("{}", crate::i18n::t("capture_no_start"));
    FAILED
}

/// Only a capture can be asked for later.
#[cfg(not(target_os = "linux"))]
fn start_again(_request: &Request) -> u8 {
    FAILED
}

/// Written by the window, read once it has closed.
#[derive(Debug, Clone, Default)]
pub struct Outcome(Arc<Mutex<Option<Ended>>>);

impl Outcome {
    pub fn set(&self, ended: Ended) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(ended);
    }

    pub fn take(&self) -> Option<Ended> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::geometry::Frame;
    use image::RgbaImage;

    fn blank(width: u32, height: u32) -> Document {
        Document::new(Arc::new(RgbaImage::new(width, height)), 1.0)
    }

    #[test]
    fn a_script_finds_what_it_needs_and_no_title() {
        let finished = Finished {
            copied: Some(Ok(())),
            saved: Some(Ok("/tmp/a \"b\".png".into())),
            ..Finished::default()
        };
        let origin = Origin {
            screens: vec![("DP-1".to_string(), Frame::new(0, 0, 100, 50))],
            place: Some(Frame::new(0, 0, 100, 50)),
            program: Some("kitty".to_string()),
            missing: None,
        };
        let mut done = Done::default();
        done.add(&finished);
        let document = blank(100, 50).cropped_to(Frame::new(5, 5, 30, 20));
        let line = |origin: &Origin| {
            let report = done.report(None, &document, origin);
            serde_json::to_string(&report).unwrap()
        };
        let usual = r#""path":"/tmp/a \"b\".png","copied":true,"width":30,"height":20,"monitor":"DP-1","program":"kitty""#;
        assert_eq!(line(&origin), format!("{{{usual}}}"));
        // A page that was scrolled says whether it is whole.
        for (missing, words) in [
            (vec![], "[]"),
            (vec![Missing::Rest, Missing::Gaps], r#"["rest","gaps"]"#),
        ] {
            let origin = Origin {
                missing: Some(missing),
                ..origin.clone()
            };
            assert_eq!(line(&origin), format!(r#"{{{usual},"missing":{words}}}"#));
        }
    }

    #[test]
    fn nothing_that_was_asked_for_can_be_missing() {
        let done = |copied: bool, saved: Option<&str>, piped: bool| {
            let mut done = Done::default();
            done.add(&Finished {
                copied: copied.then_some(Ok(())),
                saved: saved.map(|path| Ok(path.into())),
                piped: piped.then_some(Ok(())),
                ..Finished::default()
            });
            done
        };
        let straight = |copy, to| Ending::Straight { copy, to };
        let file = || Place::File("/a.png".into());
        for (done, ending, has_everything) in [
            (
                done(true, Some("/a.png"), false),
                straight(true, file()),
                true,
            ),
            (done(true, None, false), straight(true, file()), false),
            (
                done(true, Some("/b.png"), false),
                straight(true, file()),
                false,
            ),
            (
                done(false, Some("/a.png"), false),
                straight(true, file()),
                false,
            ),
            (
                done(true, Some("/b.png"), false),
                straight(false, Place::Pipe),
                false,
            ),
            (done(false, None, true), straight(false, Place::Pipe), true),
            (
                done(true, None, false),
                straight(true, Place::Folder),
                false,
            ),
            (done(true, None, false), Ending::Editor, true),
        ] {
            assert_eq!(
                done.has_everything(&ending, true),
                has_everything,
                "{done:?} for {ending:?}"
            );
        }
        // Preferences say that nothing is saved.
        let copied = done(true, None, false);
        assert!(copied.has_everything(&straight(true, Place::Folder), false));

        // The file that was asked for is told, whatever was saved after it.
        let mut two = done(false, Some("/a.png"), false);
        two.files.push("/b.png".into());
        let origin = Origin::default();
        let asked = straight(false, file());
        let path = |ending| two.report(ending, &blank(1, 1), &origin).path;
        assert_eq!(path(Some(&asked)), Some("/a.png".into()));
        assert_eq!(path(None), Some("/b.png".into()));
    }
}
