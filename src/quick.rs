//! `--copy`: a capture that is copied and saved at once, without any window,
//! so that a game keeps the whole screen and the keyboard.

use crate::engine::capture;
use crate::engine::finish::{Destination, Wanted, finish};
use crate::engine::save;
use crate::i18n::{t, t_with};
use crate::preferences;
use std::process::ExitCode;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// The screen that has the keyboard.
    Screen,
    /// The window that has the keyboard.
    Window,
}

/// Takes the capture, says what became of it in a notification, and answers
/// with the status for the shell.
pub fn run(target: Target) -> ExitCode {
    // For the language. The defaults are good enough for the rest.
    if let Some(Ok(prefs)) = preferences::file_path().map(|path| preferences::load(&path)) {
        prefs.apply();
    }
    match take(target) {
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

fn take(target: Target) -> Result<String, String> {
    let capture = capture::take(false).map_err(|error| error.message())?;
    let screen = &capture.screens[0];
    let picture = match (target, screen.active_window) {
        (Target::Screen, _) => (*screen.picture).clone(),
        (Target::Window, Some(window)) => image::imageops::crop_imm(
            &*screen.picture,
            window.x,
            window.y,
            window.width,
            window.height,
        )
        .to_image(),
        (Target::Window, None) if capture.knows_windows => {
            return Err(t("quick_no_window").to_string());
        }
        (Target::Window, None) => return Err(t("quick_unknown_windows").to_string()),
    };

    let folder = save::default_folder();
    let finished = finish(
        &picture,
        Wanted {
            copy: true,
            save: folder.map(Destination::Folder),
        },
    );
    let mut problems = finished.problems();
    match finished.saved {
        None => problems.push(t("save_no_folder").to_string()),
        Some(Ok(file)) if problems.is_empty() => {
            return Ok(t_with(
                "quick_done",
                &[("path", &file.display().to_string())],
            ));
        }
        Some(_) => {}
    }
    Err(problems.join("\n"))
}

/// A desktop without notifications is not a failure of the capture.
#[cfg(target_os = "linux")]
fn notify(message: &str) {
    let shown = notify_rust::Notification::new()
        .appname(crate::NAME)
        .summary(crate::NAME)
        .body(message)
        .show();
    if let Err(error) = shown {
        tracing::warn!("no notification: {error}");
    }
}

/// Only Linux can capture, so there is nothing to say here that the terminal
/// does not already show.
#[cfg(not(target_os = "linux"))]
fn notify(_message: &str) {}
