//! Where the last capture was taken, to take the same one again.

use super::capture::Capture;
use super::geometry::Frame;
use super::span::{Origin, Span};
use crate::NAME;
use colony_ui::paths;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// A frame, in pixels of a screen. It can go on over the screen beside it, so
/// its corner can be before the first pixel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LastFrame {
    monitor: String,
    /// The pixels of this screen: with another resolution, the same place
    /// shows something else.
    mode: (u32, u32),
    x: i64,
    y: i64,
    width: u32,
    height: u32,
}

/// A part of the screens of a capture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Kept {
    /// Which span.
    pub span: usize,
    /// In its pixels.
    pub frame: Frame,
}

pub fn file_path() -> Option<PathBuf> {
    paths::locate::data_dir(NAME)
        .ok()
        .map(|folder| folder.join("last-frame.json"))
}

impl LastFrame {
    /// `visible` is the part of the picture that was kept. `None` for a window
    /// alone: it has no place.
    pub fn new(origin: &Origin, visible: Frame) -> Option<Self> {
        origin.place?;
        let ((name, screen), part) = origin.screen_of(visible)?;
        Some(Self {
            monitor: name.clone(),
            mode: (screen.width, screen.height),
            x: i64::from(part.x) - i64::from(screen.x),
            y: i64::from(part.y) - i64::from(screen.y),
            width: part.width,
            height: part.height,
        })
    }

    /// The same place in another capture. `None` when its screen is gone or
    /// has changed.
    pub fn find(&self, capture: &Capture, spans: &[Span]) -> Option<Kept> {
        let screen = capture.screens.iter().position(|screen| {
            screen.name == self.monitor && screen.picture.dimensions() == self.mode
        })?;
        spans.iter().enumerate().find_map(|(index, span)| {
            let part = span.part(screen)?;
            let along = |start: i64, corner: u32| u32::try_from(start + i64::from(corner)).ok();
            let (x, y) = (along(self.x, part.frame.x)?, along(self.y, part.frame.y)?);
            let is_inside = u64::from(x) + u64::from(self.width) <= u64::from(span.limits.right())
                && u64::from(y) + u64::from(self.height) <= u64::from(span.limits.bottom());
            let frame = Frame::new(x, y, self.width, self.height);
            (is_inside && !frame.is_empty()).then_some(Kept { span: index, frame })
        })
    }

    /// `None` when there is none yet. A file that cannot be read is the same:
    /// the next capture replaces it.
    pub fn load(path: &Path) -> Option<Self> {
        let json = fs::read(path).ok()?;
        serde_json::from_slice(&json)
            .inspect_err(|error| tracing::warn!("no last frame: {error}"))
            .ok()
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        // Two captures can end together: each writes a file of its own.
        let temporary = path.with_extension(format!("{}.tmp", std::process::id()));
        fs::write(&temporary, serde_json::to_vec(self)?)
            .and_then(|()| fs::rename(&temporary, path))
            .inspect_err(|_| {
                let _ = fs::remove_file(&temporary);
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::span::spans;
    use crate::engine::span::tests::{capture, screen};
    use crate::preferences::tests::Folder;

    #[test]
    fn the_same_place_is_found_as_long_as_its_screen_is_the_same() {
        let left = || screen("DP-1", 0.0, 0.0, (100, 60), 1.0, 0);
        let right = |mode| screen("DP-2", 100.0, 0.0, mode, 1.0, 0);
        let both = capture(vec![left(), right((80, 60))]);
        let span = &spans(&both)[0];
        let folder = Folder::new("last-frame");
        let path = folder.0.join("data").join("last-frame.json");
        assert_eq!(LastFrame::load(&path), None);

        let kept = |capture: &Capture, frame: Frame| {
            let taken = span.take(&both, frame);
            let last = LastFrame::new(&taken.origin, taken.document.visible());
            last.unwrap().save(&path).unwrap();
            let last = LastFrame::load(&path).unwrap();
            last.find(capture, &spans(capture)).map(|kept| kept.frame)
        };
        let on_the_right = Frame::new(110, 5, 20, 20);
        assert_eq!(kept(&both, on_the_right), Some(on_the_right));
        // Whichever screen is in use, and wherever they are now.
        let swapped = capture(vec![
            screen("DP-2", 0.0, 0.0, (80, 60), 1.0, 0),
            screen("DP-1", 80.0, 0.0, (100, 60), 1.0, 0),
        ]);
        assert_eq!(
            kept(&swapped, on_the_right),
            Some(Frame::new(10, 5, 20, 20))
        );
        assert_eq!(
            kept(&capture(vec![left()]), on_the_right),
            None,
            "unplugged"
        );
        let changed = capture(vec![left(), right((70, 60))]);
        assert_eq!(kept(&changed, on_the_right), None, "another resolution");

        // Across both: neither alone is enough.
        let across = Frame::new(90, 5, 30, 20);
        assert_eq!(kept(&both, across), Some(across));
        assert_eq!(kept(&capture(vec![left()]), across), None);
        assert_eq!(fs::read_dir(path.parent().unwrap()).unwrap().count(), 1);

        fs::write(&path, r#"{"monitor": 3}"#).unwrap();
        assert_eq!(LastFrame::load(&path), None);
    }
}
