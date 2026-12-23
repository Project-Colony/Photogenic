//! What a capture without a window says of itself.

#[cfg(target_os = "linux")]
use crate::engine::clipboard::Announcement;
#[cfg(target_os = "linux")]
use crate::i18n::t;
#[cfg(target_os = "linux")]
use crate::programs;
#[cfg(target_os = "linux")]
use notify_rust::Notification;
#[cfg(target_os = "linux")]
use std::{io::Write, process::Stdio, sync::mpsc, thread, time::Duration};

#[cfg(target_os = "linux")]
const ANNOTATE: &str = "annotate";
#[cfg(target_os = "linux")]
const FOLDER: &str = "folder";

#[cfg(target_os = "linux")]
fn saying(message: &str) -> Notification {
    let mut notification = Notification::new();
    notification
        .appname(crate::NAME)
        .summary(crate::NAME)
        .body(message);
    notification
}

/// A desktop without notifications is not a failure of the capture, and one
/// that never answers does not hold the program.
#[cfg(target_os = "linux")]
pub fn show(message: &str) {
    const LIMIT: Duration = Duration::from_secs(2);
    let notification = saying(message);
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
pub fn show(_message: &str) {}

/// Shows the notification of a capture that was copied, and does what its
/// buttons say. `png` is the picture, for a capture without a file. Returns
/// when the notification is closed.
#[cfg(target_os = "linux")]
pub fn show_with_buttons(announcement: &Announcement, png: &[u8]) {
    let mut notification = saying(&announcement.text);
    let file = announcement.file.as_deref();
    notification
        // A click beside the buttons.
        .action("default", t("notification_annotate"))
        .action(ANNOTATE, t("notification_annotate"));
    if file.is_some() {
        notification.action(FOLDER, t("notification_folder"));
    }
    let Ok(shown) = notification.show() else {
        return;
    };
    shown.wait_for_action(|action| match (action, file) {
        ("default" | ANNOTATE, Some(file)) => {
            // "--": a file can have a name that starts with a dash.
            let _ = programs::photogenic().arg("--").arg(file).spawn();
        }
        ("default" | ANNOTATE, None) => {
            let mut program = programs::photogenic();
            let program = program.arg("-").stdin(Stdio::piped()).spawn();
            if let Ok(Some(mut input)) = program.map(|mut program| program.stdin.take()) {
                let _ = input.write_all(png);
            }
        }
        (FOLDER, Some(file)) => {
            if let Some(folder) = file.parent() {
                let _ = programs::show(folder);
            }
        }
        _ => {}
    });
}
