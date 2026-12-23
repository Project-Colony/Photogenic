//! What comes between the capture and the window: the part of the screens that
//! was asked for and, without the editor, the end of the work.

use crate::cli::{COPY, Ending, Place, Request, SCREEN, What};
use crate::engine::capture::{self, Capture, CaptureError};
use crate::engine::document::Document;
use crate::engine::finish::{Copied, Destination, SaveError, Wanted, finish};
use crate::engine::last_frame::{self, LastFrame};
use crate::engine::render::flatten;
use crate::engine::scroll::sentences;
use crate::engine::span::{Origin, Span, Taken, spans};
use crate::i18n::{t, t_with};
use crate::notification;
use crate::preferences::Captures;
use crate::report::{Done, Ended};
use crate::shortcuts;
use image::RgbaImage;
use std::io;
use std::path::Path;
use std::sync::Arc;

/// What a capture gives before anybody chooses.
pub enum Shot {
    /// The part that was asked for.
    Taken(Box<Taken>),
    /// The user has to choose. The sentence says why, when it is not what was
    /// asked for.
    Choice(Option<String>),
    /// The window that was asked for cannot be had.
    NoWindow(CaptureError),
}

/// The part of `capture` that `what` asks for.
pub fn pick(what: What, with_pointer: bool, capture: &Capture, last: Option<&LastFrame>) -> Shot {
    let spans = spans(capture);
    let taken = |span: &Span, frame| Shot::Taken(Box::new(span.take(capture, frame)));
    // The screen in use is the first one of the first span.
    let screen = &capture.screens[0];
    let span = &spans[0];
    let whole = span.parts[0].frame;
    match what {
        What::Region | What::Scroll => Shot::Choice(None),
        What::Screen => taken(span, whole),
        What::Window | What::WindowAlone { .. } => {
            let Some(window) = screen.active.map(|active| &screen.windows[active]) else {
                return Shot::NoWindow(if capture.knows_windows {
                    CaptureError::NoActiveWindow
                } else {
                    CaptureError::UnknownWindows
                });
            };
            let What::WindowAlone { transparent } = what else {
                return taken(span, window.frame.placed_in(whole));
            };
            let origin = Origin {
                screens: vec![(screen.name.clone(), whole)],
                place: None,
                program: Some(window.program.clone()),
                missing: None,
            };
            match capture::window_alone(window, with_pointer) {
                Ok(picture) => {
                    Shot::Taken(Box::new(alone(picture, transparent, screen.scale, origin)))
                }
                Err(problem) => Shot::NoWindow(problem),
            }
        }
        What::Again => match last.map(|last| last.find(capture, &spans)) {
            Some(Some(kept)) => taken(&spans[kept.span], kept.frame),
            Some(None) => Shot::Choice(Some(t("again_changed").to_string())),
            None => Shot::Choice(Some(t("again_none").to_string())),
        },
    }
}

/// A window alone, on the ground of the theme unless it stays transparent.
pub fn alone(mut picture: RgbaImage, transparent: bool, scale: f32, origin: Origin) -> Taken {
    if !transparent {
        let ground = colony_ui::theme::active_palette().bg_primary.into_rgba8();
        for pixel in picture.pixels_mut() {
            let cover = u32::from(pixel.0[3]);
            for (channel, ground) in pixel.0.iter_mut().zip(ground).take(3) {
                let mixed = u32::from(*channel) * cover + u32::from(ground) * (255 - cover);
                *channel = ((mixed + 127) / 255) as u8;
            }
            pixel.0[3] = 255;
        }
    }
    Taken {
        document: Document::new(Arc::new(picture), scale),
        origin,
    }
}

/// Why there is no window, for a capture without the editor. It ends with the
/// command for the whole screen, as it can be typed: the program is not in
/// `PATH`.
pub fn no_window(problem: &CaptureError) -> String {
    let key = match problem {
        CaptureError::NoActiveWindow => "quick_no_window",
        CaptureError::UnknownWindows => "quick_unknown_windows",
        _ => return problem.message(),
    };
    let command = format!("{} {SCREEN} {COPY}", shortcuts::program_in_shell());
    t_with(key, &[("command", &command)])
}

/// What the end of a capture without the editor has to do. `None` when there
/// is no folder to save in.
pub fn wanted(request: &Request, captures: &Captures, origin: &Origin) -> Option<Wanted> {
    let Ending::Straight { copy, to } = &request.ending else {
        return None;
    };
    Some(Wanted {
        copy: copy.then_some(Copied::Picture),
        save: match to {
            Place::File(file) => Some(Destination::Exactly(file.clone())),
            Place::Folder if captures.keep_files => Some(usual(captures, origin)?),
            Place::Folder | Place::Pipe => None,
        },
        pipe: *to == Place::Pipe,
        // A script reads the answer, a key has nobody else to tell.
        announce: *copy,
        note: origin
            .missing
            .as_deref()
            .map(sentences)
            .filter(|note| !note.is_empty()),
        ..Wanted::default()
    })
}

/// A new file in the folder of the captures. `None` when there is no folder.
pub fn usual(captures: &Captures, origin: &Origin) -> Option<Destination> {
    captures.folder().map(|folder| Destination::Folder {
        folder,
        program: origin.program.clone().filter(|_| captures.name_program),
    })
}

/// Ends the work on `taken` without any window, so that a game keeps the whole
/// screen and the keyboard.
pub fn end(request: &Request, captures: &Captures, taken: &Taken) -> Ended {
    let Some(wanted) = wanted(request, captures, &taken.origin) else {
        return fail(request, t("save_no_folder"));
    };
    let finished = finish(&flatten(&taken.document), wanted);
    let problems = finished.problems();
    if !problems.is_empty() {
        return fail(request, &problems.join("\n"));
    }
    if let Some(path) = last_frame::file_path() {
        remember(&path, &taken.origin, &taken.document);
    }
    let mut done = Done::default();
    done.add(&finished);
    Ended::Done(done.report(Some(&request.ending), &taken.document, &taken.origin))
}

/// Gives the reason to whoever can read it: a key has no terminal.
pub fn fail(request: &Request, problem: &str) -> Ended {
    eprintln!("{problem}");
    if matches!(request.ending, Ending::Straight { copy: true, .. }) {
        notification::show(problem);
    }
    Ended::Failed
}

/// Keeps in `path` where the picture that was copied or saved comes from, for the
/// next time.
pub fn remember(path: &Path, origin: &Origin, document: &Document) {
    if let Some(last) = LastFrame::new(origin, document.visible_in_the_capture())
        && let Err(error) = last.save(path)
    {
        tracing::warn!("the frame is not kept: {error}");
    }
}

/// Why the file of `--output` cannot be written, when that is known before
/// anybody chooses a region for nothing.
pub fn wrong_output(request: &Request) -> Option<String> {
    let Ending::Straight {
        to: Place::File(file),
        ..
    } = &request.ending
    else {
        return None;
    };
    let kind = if file.symlink_metadata().is_ok() {
        io::ErrorKind::AlreadyExists
    } else if file.parent().is_some_and(|folder| !folder.exists()) {
        io::ErrorKind::NotFound
    } else {
        return None;
    };
    let error = SaveError {
        path: file.clone(),
        kind,
        is_exact: true,
    };
    Some(error.message())
}
