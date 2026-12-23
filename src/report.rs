//! What a capture ends with, for the program that asked for it.

use crate::cli::Request;
use crate::engine::finish::Finished;
use crate::engine::geometry::Frame;
use crate::engine::span::Origin;
use serde::Serialize;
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
}

impl Report {
    pub fn new(finished: &Finished, visible: Frame, origin: &Origin) -> Self {
        Self {
            path: finished.file().map(PathBuf::from),
            copied: finished.is_copied(),
            width: visible.width,
            height: visible.height,
            monitor: origin.screen_of(visible).map(|((name, _), _)| name.clone()),
            program: origin.program.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ended {
    Done(Report),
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
            Self::Done(report) => {
                if wants_json {
                    match serde_json::to_string(&report) {
                        Ok(line) => println!("{line}"),
                        Err(error) => {
                            // A path that is not Unicode cannot be told.
                            eprintln!("{error}");
                            return ExitCode::from(FAILED);
                        }
                    }
                }
                ExitCode::SUCCESS
            }
            Self::Failed => ExitCode::from(FAILED),
            Self::WrongUse => ExitCode::from(WRONG_USE),
            Self::Cancelled => ExitCode::from(CANCELLED),
            Self::Later(request) => ExitCode::from(start_again(&request)),
        }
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

    #[test]
    fn a_script_finds_what_it_needs_and_no_title() {
        let finished = Finished {
            copied: Some(Ok(())),
            saved: Some(Ok("/tmp/a \"b\".png".into())),
            piped: None,
        };
        let origin = Origin {
            screens: vec![("DP-1".to_string(), Frame::new(0, 0, 100, 50))],
            place: Some(Frame::new(0, 0, 100, 50)),
            program: Some("kitty".to_string()),
        };
        let report = Report::new(&finished, Frame::new(5, 5, 30, 20), &origin);
        assert_eq!(
            serde_json::to_string(&report).unwrap(),
            r#"{"path":"/tmp/a \"b\".png","copied":true,"width":30,"height":20,"monitor":"DP-1","program":"kitty"}"#
        );
    }
}
