//! `--copy`: a capture that is copied and saved at once, without any window,
//! so that a game keeps the whole screen and the keyboard.

use crate::engine::capture;
use crate::engine::document::Document;
use crate::engine::finish::{Destination, Wanted, finish};
use crate::engine::render::flatten;
use crate::i18n::{t, t_with};
use crate::preferences::{self, Captures};
use crate::shortcuts;
use crate::{COPY, SCREEN};
use std::path::Path;
use std::process::ExitCode;
#[cfg(target_os = "linux")]
use std::{sync::mpsc, thread, time::Duration};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// Always chosen in the window.
    Region,
    /// The screen that has the keyboard.
    Screen,
    /// The window that has the keyboard.
    Window,
}

/// Takes the capture, says what became of it in a notification, and answers
/// with the status for the shell.
pub fn run(target: Target) -> ExitCode {
    // The defaults are good enough when the file cannot be read.
    let prefs = preferences::file_path()
        .and_then(|path| preferences::load(&path).ok())
        .unwrap_or_default();
    prefs.apply();
    match take(target, &prefs.captures) {
        Ok(done) => {
            notify(&done);
            ExitCode::SUCCESS
        }
        Err(problem) => {
            eprintln!("{problem}");
            notify(&problem);
            ExitCode::FAILURE
        }
    }
}

fn take(target: Target, captures: &Captures) -> Result<String, String> {
    let capture = capture::take(captures.with_pointer).map_err(|error| error.message())?;
    let screen = &capture.screens[0];
    let document = Document::new(screen.picture.clone(), screen.scale);
    let document = match (target, screen.active_window) {
        (Target::Region | Target::Screen, _) => document,
        (Target::Window, Some(window)) => document.cropped_to(window),
        (Target::Window, None) if capture.knows_windows => {
            return Err(try_the_screen("quick_no_window"));
        }
        (Target::Window, None) => return Err(try_the_screen("quick_unknown_windows")),
    };

    let folder = captures.folder().filter(|_| captures.keep_files);
    let finished = finish(
        &flatten(&document),
        Wanted {
            copy: true,
            save: folder.map(Destination::Folder),
        },
    );
    let mut problems = finished.problems();
    if captures.keep_files && finished.saved.is_none() {
        problems.push(t("save_no_folder").to_string());
    }
    if !problems.is_empty() {
        return Err(problems.join("\n"));
    }
    Ok(done(finished.saved.and_then(Result::ok).as_deref()))
}

/// A sentence that ends with the command for the whole screen, as it can be
/// typed: the program is not in `PATH`.
fn try_the_screen(key: &str) -> String {
    let command = format!("{} {SCREEN} {COPY}", shortcuts::program_in_shell());
    t_with(key, &[("command", &command)])
}

/// What became of a capture that was copied, and saved to `file`.
pub fn done(file: Option<&Path>) -> String {
    match file {
        Some(file) => t_with("quick_done", &[("path", &file.display().to_string())]),
        None => t("copied").to_string(),
    }
}

/// A desktop without notifications is not a failure of the capture, and one
/// that never answers does not hold the program.
#[cfg(target_os = "linux")]
pub fn notify(message: &str) {
    const LIMIT: Duration = Duration::from_secs(2);
    let mut notification = notify_rust::Notification::new();
    notification
        .appname(crate::NAME)
        .summary(crate::NAME)
        .body(message);
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let _ = sender.send(notification.show().map(|_| ()));
    });
    match receiver.recv_timeout(LIMIT) {
        Ok(Ok(())) => {}
        Ok(Err(error)) => tracing::warn!("no notification: {error}"),
        Err(_) => tracing::warn!("no notification: the desktop does not answer"),
    }
}

/// Only Linux can capture, so there is nothing to say here that the terminal
/// does not already show.
#[cfg(not(target_os = "linux"))]
pub fn notify(_message: &str) {}
