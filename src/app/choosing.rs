//! The frozen screen, while the user chooses what to keep of it.

use super::desk::Table;
use crate::engine::capture::Capture;
use crate::engine::choice::{CLICK, Choice};
use crate::engine::document::Document;
use crate::engine::geometry::Frame;
use iced::keyboard::Modifiers;
use iced::{Point, Size, Vector};

pub struct Choosing {
    capture: Capture,
    /// Which screen of the capture.
    shown: usize,
    document: Document,
    pub table: Table,
    choice: Choice,
    /// The pointer of the keyboard, in pixels of the picture.
    pub cross: Option<Point>,
    /// The keyboard has set the first corner.
    pub is_drawing: bool,
    /// The window that Tab chose.
    window: Option<usize>,
}

impl Choosing {
    pub fn new(capture: Capture, window: Size, scale_factor: f32) -> Self {
        let screen = &capture.screens[0];
        let document = Document::new(screen.picture.clone(), screen.scale);
        let mut choosing = Self {
            table: Table::new(window, scale_factor, document.frame()),
            choice: Choice::new(document.frame(), screen.windows.clone()),
            document,
            capture,
            shown: 0,
            cross: None,
            is_drawing: false,
            window: None,
        };
        choosing.refresh();
        choosing
    }

    pub fn refresh(&mut self) {
        self.table.refresh(&self.document, self.document.frame());
    }

    /// Shows the next screen of the capture.
    pub fn next_screen(&mut self, window: Size, scale_factor: f32) {
        self.shown = (self.shown + 1) % self.capture.screens.len();
        let screen = &self.capture.screens[self.shown];
        self.document = Document::new(screen.picture.clone(), screen.scale);
        self.choice = Choice::new(self.document.frame(), screen.windows.clone());
        self.table = Table::new(window, scale_factor, self.document.frame());
        (self.cross, self.is_drawing, self.window) = (None, false, None);
        self.refresh();
    }

    pub fn has_other_screens(&self) -> bool {
        self.capture.screens.len() > 1
    }

    /// Whether a click can choose a window here.
    pub fn knows_windows(&self) -> bool {
        self.capture.knows_windows
    }

    /// What is lit.
    pub fn frame(&self) -> Frame {
        self.choice.frame()
    }

    pub fn is_dragging(&self) -> bool {
        self.choice.is_dragging()
    }

    pub fn move_to(&mut self, at: Point, modifiers: Modifiers) {
        self.forget_window();
        (self.cross, self.is_drawing) = (None, false);
        let view = &self.table.view;
        self.choice.move_to(
            view.to_picture(at),
            modifiers.shift(),
            view.distance_in_picture(CLICK),
        );
    }

    pub fn press(&mut self) {
        self.choice.press();
    }

    pub fn release(&mut self) -> Option<Frame> {
        self.choice.release()
    }

    /// Moves the pointer of the keyboard by pixels of the picture.
    pub fn move_cross(&mut self, by: Vector) {
        let limits = self.document.frame();
        let from = self.cross.unwrap_or_else(|| limits.to_rectangle().center());
        let at = from + by;
        let at = Point::new(
            at.x.clamp(0.0, limits.width as f32 - 1.0).round(),
            at.y.clamp(0.0, limits.height as f32 - 1.0).round(),
        );
        self.forget_window();
        self.cross = Some(at);
        // Any distance is a region: a key does not shake.
        self.choice.move_to(at, false, 0.0);
    }

    /// Space: the first corner, then the second one.
    pub fn set_corner(&mut self) -> Option<Frame> {
        if self.is_drawing {
            self.is_drawing = false;
            return self.release();
        }
        self.move_cross(Vector::ZERO);
        self.choice.press();
        self.is_drawing = true;
        None
    }

    /// Tab: lights the next window.
    pub fn next_window(&mut self, forward: bool) {
        let windows = &self.capture.screens[self.shown].windows;
        if windows.is_empty() {
            return;
        }
        let count = windows.len();
        let next = match (self.window, forward) {
            (None, true) => 0,
            (None, false) => count - 1,
            (Some(now), true) => (now + 1) % count,
            (Some(now), false) => (now + count - 1) % count,
        };
        // The window alone: another one may hide its middle.
        self.choice = Choice::new(windows[next], Vec::new());
        self.window = Some(next);
        self.cross = None;
        self.is_drawing = false;
    }

    fn forget_window(&mut self) {
        if self.window.take().is_some() {
            let windows = self.capture.screens[self.shown].windows.clone();
            self.choice = Choice::new(self.document.frame(), windows);
        }
    }

    /// Enter: what the keyboard has lit, or the whole screen.
    pub fn accept(&mut self) -> Frame {
        if self.is_drawing || self.window.is_some() {
            self.frame()
        } else {
            self.document.frame()
        }
    }

    /// Escape: lets go of the region being drawn. False when there was none.
    pub fn cancel(&mut self) -> bool {
        let was_drawing = self.is_drawing || self.is_dragging();
        self.choice.cancel();
        self.is_drawing = false;
        was_drawing
    }

    pub fn into_document(self) -> (Document, Table) {
        (self.document, self.table)
    }
}
