//! What the user does to the picture: the pointer, the keys and the ways to
//! end the work.

use super::keys::Action;
use super::{After, App, FIELD, Message, Sheet, Stage, Way, desk::Desk, dialogs};
use crate::engine::background;
use crate::engine::document::Document;
use crate::engine::document::object::Thickness;
use crate::engine::editor::{Pointer, Tool};
use crate::engine::finish::{Destination, Finished, Wanted, finish};
use crate::engine::geometry::{Frame, Grip, distance_to_segment};
use crate::engine::render::flatten;
use crate::engine::view::Zoom;
use crate::i18n::{t, t_with};
use crate::quick;
use crate::screens::{self, places::Places};
use crate::ui::viewfinder::Pointed;
use crate::ui::{Look, focus};
use iced::keyboard::Modifiers;
use iced::widget::operation;
use iced::{Point, Rectangle, Size, Task, Vector};
use std::path::PathBuf;
use std::sync::Arc;

/// How much a notch of the wheel enlarges.
const NOTCH: f32 = 1.2;
/// How far a notch, or an arrow key, moves a picture larger than the window.
const SLIDE: f32 = 60.0;
/// How far from a corner of the viewfinder it can be caught.
const CORNER_REACH: f32 = 12.0;
/// How near a stroke has to come for the bar to step aside.
const TOO_NEAR: f32 = 40.0;

impl App {
    pub(super) fn act(&mut self, action: Action) -> Task<Message> {
        if self.leaving.is_some() {
            return Task::none();
        }
        match action {
            Action::Focus(forward) => {
                if let Stage::Choosing(choosing) = &mut self.stage {
                    choosing.next_window(forward);
                    return Task::none();
                }
                return focus::step(forward);
            }
            Action::Close => return self.close(),
            Action::FullScreen => {
                self.is_full = !self.is_full;
                return dialogs::set_full(self.is_full);
            }
            _ => {}
        }
        if self.page.is_some() {
            return match action {
                Action::Escape | Action::Preferences => self.receive(Message::TogglePreferences),
                _ => Task::none(),
            };
        }
        if let Some(sheet) = self.sheet.clone() {
            return self.act_on_sheet(&sheet, action);
        }
        match action {
            Action::Browse if !matches!(self.stage, Stage::Choosing(_)) => return self.browse(),
            Action::Paste if !matches!(self.stage, Stage::Choosing(_)) => return self.paste(),
            Action::Preferences if !matches!(self.stage, Stage::Choosing(_)) => {
                return self.receive(Message::TogglePreferences);
            }
            _ => {}
        }
        match &mut self.stage {
            Stage::Home { .. } => match action {
                Action::Escape => self.close(),
                Action::Capture | Action::Accept => self.capture(),
                Action::Help => self.receive(Message::Sheet(Sheet::Help)),
                _ => Task::none(),
            },
            Stage::Choosing(_) => self.act_on_choice(action),
            Stage::Editing(_) => self.act_on_desk(action),
        }
    }

    fn act_on_sheet(&mut self, sheet: &Sheet, action: Action) -> Task<Message> {
        match (sheet, action) {
            (Sheet::Question(after), Action::Accept) => {
                self.sheet = None;
                self.finish(Way::Done, after.clone())
            }
            (Sheet::Question(_), Action::Escape) => {
                self.sheet = None;
                Task::none()
            }
            (Sheet::Question(_), _) => Task::none(),
            // The other sheets only show something: the key still does its job.
            (_, Action::Escape | Action::Help) => {
                self.sheet = None;
                Task::none()
            }
            _ => {
                self.sheet = None;
                self.act(action)
            }
        }
    }

    fn act_on_choice(&mut self, action: Action) -> Task<Message> {
        let (window, scale_factor) = (self.window, self.scale_factor);
        let by = self.stride(action);
        let Stage::Choosing(choosing) = &mut self.stage else {
            return Task::none();
        };
        match action {
            Action::Accept => {
                let frame = choosing.accept();
                return self.keep(frame);
            }
            Action::Escape if !choosing.cancel() => return iced::exit(),
            Action::Step(_) => choosing.move_cross(by),
            Action::Space => {
                if let Some(frame) = choosing.set_corner() {
                    return self.keep(frame);
                }
            }
            Action::NextScreen => choosing.next_screen(window, scale_factor),
            _ => {}
        }
        Task::none()
    }

    /// How far a press on an arrow key goes: further and further while the key
    /// is held.
    fn stride(&self, action: Action) -> Vector {
        let Action::Step(direction) = action else {
            return Vector::ZERO;
        };
        let speed = match self.steps {
            0..=8 => 1.0,
            9..=24 => 4.0,
            _ => 12.0,
        };
        direction * speed
    }

    /// The part of the screen that was chosen goes on the table.
    fn keep(&mut self, frame: Frame) -> Task<Message> {
        let home = Stage::Home { problem: None };
        let Stage::Choosing(choosing) = std::mem::replace(&mut self.stage, home) else {
            return Task::none();
        };
        self.lock = None;
        self.notice = None;
        let (document, table) = choosing.into_document();
        self.show_on(document.cropped_to(frame), table);
        if self.is_quick {
            return self.finish(Way::Done, After::Close);
        }
        Task::none()
    }

    fn act_on_desk(&mut self, action: Action) -> Task<Message> {
        let by = self.stride(action);
        let middle = Point::new(self.window.width / 2.0, self.window.height / 2.0);
        let cross = self.cross;
        let Stage::Editing(desk) = &mut self.stage else {
            return Task::none();
        };
        match action {
            Action::Accept => return self.finish(Way::Done, After::Close),
            Action::Copy => return self.finish(Way::Copy, After::Stay),
            Action::Save => return self.finish(Way::Save, After::Stay),
            Action::SaveAs => return self.ask_where_to_save(),
            Action::Escape => {
                if desk.editor.escape() {
                    return Task::none();
                }
                if self.cross.take().is_none() {
                    return self.close();
                }
            }
            Action::Undo => desk.editor.undo(),
            Action::Redo => desk.editor.redo(),
            Action::Delete => desk.editor.delete_selected(),
            Action::Step(direction) => {
                if desk.editor.selected().is_some() && !desk.editor.is_busy() {
                    desk.editor.nudge(by);
                } else {
                    let limits = desk.area().to_rectangle();
                    let from = cross.unwrap_or_else(|| limits.center());
                    let at = Point::new(
                        (from.x + by.x).clamp(limits.x, limits.x + limits.width),
                        (from.y + by.y).clamp(limits.y, limits.y + limits.height),
                    );
                    self.cross = Some(at);
                    desk.editor.drag(on_cross(desk, at));
                    follow(desk, at, self.window, direction);
                }
            }
            Action::Space => match cross {
                Some(_) if desk.editor.is_busy() => desk.editor.release(),
                Some(at) => {
                    let pointer = on_cross(desk, at);
                    desk.editor.press(pointer);
                }
                // The first press only shows where the pointer is.
                None => self.cross = Some(desk.area().to_rectangle().center()),
            },
            Action::Tool(tool) => {
                desk.editor.set_tool(tool);
                self.prefs.tool = tool;
            }
            Action::Thicker(thicker) => self.thicker(thicker),
            Action::Fit => desk.table.view.set_zoom(Zoom::Fit),
            Action::RealSize => {
                let is_real = desk.table.view.zoom() == 1.0;
                desk.table.view.set_zoom(Zoom::Fit);
                if !is_real {
                    let ratio = 1.0 / desk.table.view.zoom();
                    desk.table.view.zoom_by(ratio, middle);
                }
            }
            Action::ZoomIn => desk.table.view.zoom_by(NOTCH, middle),
            Action::ZoomOut => desk.table.view.zoom_by(1.0 / NOTCH, middle),
            Action::Hide => self.is_bare = true,
            Action::Help => self.sheet = Some(Sheet::Help),
            _ => {}
        }
        Task::none()
    }

    pub(super) fn set_thickness(&mut self, thickness: Thickness) {
        self.prefs.ink.thickness = thickness;
        if let Some(desk) = self.desk_mut() {
            desk.editor.set_thickness(thickness);
        }
    }

    pub(super) fn thicker(&mut self, thicker: bool) {
        let Some(now) = self.desk().map(|desk| desk.editor.ink().thickness) else {
            return;
        };
        let index = now as usize;
        let next = if thicker {
            index + 1
        } else {
            index.saturating_sub(1)
        };
        if let Some(thickness) = Thickness::ALL.get(next) {
            self.set_thickness(*thickness);
        }
    }

    /// After a click on the bar while a text is typed.
    pub(super) fn keep_typing(&self) -> Task<Message> {
        match self.desk() {
            Some(desk) if desk.editor.typing().is_some() => operation::focus(FIELD),
            _ => Task::none(),
        }
    }

    pub(super) fn point(&mut self, pointed: Pointed) -> Task<Message> {
        if self.leaving.is_some() || self.page.is_some() {
            return Task::none();
        }
        // A press beside a sheet closes it, and nothing more.
        if self.sheet.is_some() {
            if matches!(pointed, Pointed::Pressed(..) | Pointed::PressedTwice(..)) {
                self.sheet = None;
            }
            return Task::none();
        }
        match &self.stage {
            Stage::Home { .. } => Task::none(),
            Stage::Choosing(_) => self.point_at_choice(pointed),
            Stage::Editing(_) => {
                self.point_at_desk(pointed);
                Task::none()
            }
        }
    }

    fn point_at_choice(&mut self, pointed: Pointed) -> Task<Message> {
        let Stage::Choosing(choosing) = &mut self.stage else {
            return Task::none();
        };
        match pointed {
            Pointed::Moved(at, modifiers) => choosing.move_to(at, modifiers),
            Pointed::Pressed(at, modifiers) | Pointed::PressedTwice(at, modifiers) => {
                choosing.move_to(at, modifiers);
                choosing.press();
            }
            Pointed::Released => {
                if let Some(frame) = choosing.release() {
                    return self.keep(frame);
                }
            }
            Pointed::Panned(_) | Pointed::Scrolled(..) => {}
        }
        Task::none()
    }

    fn point_at_desk(&mut self, pointed: Pointed) {
        self.cross = None;
        let corner = match pointed {
            Pointed::Pressed(at, _) => self.corner_at(at),
            _ => None,
        };
        let Some(desk) = self.desk_mut() else {
            return;
        };
        match pointed {
            Pointed::Moved(at, modifiers) => {
                let pointer = desk.pointer(at, modifiers);
                desk.editor.drag(pointer);
                let is_drawing = desk.editor.is_busy();
                self.step_aside(is_drawing.then_some(at));
            }
            Pointed::Pressed(at, modifiers) => {
                if let Some(corner) = corner {
                    desk.catch_corner(corner, at, modifiers);
                    return;
                }
                let pointer = desk.pointer(at, modifiers);
                desk.editor.press(pointer);
            }
            Pointed::PressedTwice(at, modifiers) => {
                let pointer = desk.pointer(at, modifiers);
                if desk.editor.tool() == Tool::Crop {
                    desk.editor.reset_crop();
                } else {
                    // The second press of a double click still draws, or two
                    // quick numbers would be one.
                    desk.editor.press(pointer);
                    desk.editor.double_click(pointer);
                }
            }
            Pointed::Released => {
                desk.release();
                self.step_aside(None);
            }
            Pointed::Panned(by) => desk.table.view.pan(by),
            Pointed::Scrolled(at, lines, modifiers) => {
                let view = &mut desk.table.view;
                if modifiers.command() {
                    view.zoom_by(NOTCH.powf(lines.y), at);
                } else if modifiers.shift() {
                    view.pan(Vector::new(lines.y, lines.x) * SLIDE);
                } else {
                    view.pan(lines * SLIDE);
                }
            }
        }
    }

    /// The bar and the rest give way to a stroke, and come back after it.
    fn step_aside(&mut self, stroke: Option<Point>) {
        let places = Places::new(self.window, &Look::current(self.window));
        let is_near = |area: Rectangle| stroke.is_some_and(|at| area.expand(TOO_NEAR).contains(at));
        let shown = |is_near| if is_near { 0.15 } else { 1.0 };
        let letters = 150.0 * places.unit;
        let rest = is_near(places.pile())
            || is_near(places.label(letters, false))
            || is_near(places.label(letters, true));
        self.motion.bar.go(shown(is_near(places.bar)), self.now);
        self.motion.rest.go(shown(rest), self.now);
    }

    /// The corner of the viewfinder under `at`. It can be dragged with any
    /// tool, which crops the picture.
    pub fn corner_at(&self, at: Point) -> Option<Grip> {
        let desk = self.desk()?;
        if desk.editor.tool() == Tool::Crop || desk.editor.typing().is_some() {
            return None;
        }
        let places = Places::new(self.window, &Look::current(self.window));
        [
            Grip::TopLeft,
            Grip::TopRight,
            Grip::BottomLeft,
            Grip::BottomRight,
        ]
        .into_iter()
        .zip(screens::corners(self, &places).lines())
        .find(|(_, line)| {
            line.windows(2)
                .any(|ends| distance_to_segment(at, ends[0], ends[1]) <= CORNER_REACH)
        })
        .map(|(grip, _)| grip)
    }

    /// Closes the window, or asks what to do with the work.
    fn close(&mut self) -> Task<Message> {
        if matches!(self.sheet, Some(Sheet::Question(After::Close))) {
            return self.go(After::Close);
        }
        self.leave(After::Close)
    }

    /// Goes on with `after`, once nothing can be lost.
    pub(super) fn leave(&mut self, after: After) -> Task<Message> {
        let has_work = self.desk().is_some_and(|desk| {
            // An empty text is an object until it is finished.
            let text = desk.editor.typing().map(|text| text.content.trim());
            desk.editor.document().has_unkept_work() && text != Some("")
        });
        if has_work {
            self.page = None;
            self.sheet = Some(Sheet::Question(after));
            return Task::none();
        }
        self.go(after)
    }

    pub(super) fn go(&mut self, after: After) -> Task<Message> {
        match after {
            After::Stay => Task::none(),
            After::Close => {
                // For the last tool, colour and thickness.
                let saved = self.save_preferences();
                saved.chain(iced::exit())
            }
            After::Open(path) => self.open(path),
            After::Show(picture) => {
                self.page = None;
                self.show(Document::new(picture, 1.0));
                if let Some(desk) = self.desk_mut() {
                    desk.table.view.start_from_the_top();
                }
                Task::none()
            }
        }
    }

    pub(super) fn finish(&mut self, way: Way, after: After) -> Task<Message> {
        let captures = self.prefs.captures.clone();
        let Some(desk) = self.desk_mut() else {
            return Task::none();
        };
        desk.release();
        desk.editor.finish_text();
        let document = Arc::new(desk.editor.document().snapshot());

        let folder = captures.folder();
        let saves = match &way {
            Way::Done => captures.keep_files,
            Way::Save => true,
            Way::Copy | Way::SaveAs(_) => false,
        };
        if saves && folder.is_none() {
            return self.warn(t("save_no_folder").to_string());
        }
        let wanted = Wanted {
            copy: matches!(way, Way::Done | Way::Copy),
            save: match way {
                Way::SaveAs(path) => Some(Destination::File(path)),
                _ => folder.filter(|_| saves).map(Destination::Folder),
            },
        };

        self.sheet = None;
        if !matches!(after, After::Stay) {
            self.leaving = Some(after.clone());
            self.motion.flight.go(1.0, self.now);
        }
        let work = {
            let document = document.clone();
            move || finish(&flatten(&document), wanted)
        };
        Task::perform(background::run(work), move |finished| {
            Message::Finished(document.clone(), after.clone(), finished)
        })
    }

    pub(super) fn finished(
        &mut self,
        document: &Document,
        after: After,
        finished: Option<Finished>,
    ) -> Task<Message> {
        self.leaving = None;
        let problems = finished
            .as_ref()
            .map_or_else(|| vec![t("finish_failed").to_string()], Finished::problems);
        let copied = matches!(&finished, Some(finished) if matches!(finished.copied, Some(Ok(()))));
        let file = finished.and_then(|finished| finished.saved?.ok());
        let is_new = file.is_some();
        if (copied || is_new)
            && let Some(desk) = self.desk_mut()
        {
            desk.editor.mark_kept(document);
        }
        let shown = file.as_deref().map(dialogs::short);
        if !problems.is_empty() {
            // The picture comes back: nothing is lost.
            self.motion.flight.go(0.0, self.now);
            self.is_quick = false;
            let saved = shown.map(|path| t_with("saved_to", &[("path", &path)]));
            let text: Vec<_> = problems.into_iter().chain(saved).collect();
            return Task::batch([self.warn(text.join("\n")), self.load_photos(is_new)]);
        }
        if self.is_quick {
            let done = quick::done(file.as_deref());
            let told = background::run(move || quick::notify(&done));
            return Task::future(told).discard().chain(self.go(after));
        }
        if !matches!(after, After::Stay) {
            return self.go(after);
        }
        let said = match shown {
            Some(path) => self.say(t_with("saved_to", &[("path", &path)])),
            None => self.say(t("copied").to_string()),
        };
        Task::batch([said, self.load_photos(is_new)])
    }

    /// A new capture. This window would be on it, so another Photogenic takes
    /// it once this one is gone.
    fn capture(&mut self) -> Task<Message> {
        if !cfg!(target_os = "linux") {
            return Task::none();
        }
        match dialogs::start_again() {
            Ok(()) => iced::exit(),
            Err(error) => self.warn(t_with("capture_refused", &[("reason", &error.to_string())])),
        }
    }

    pub(super) fn after_dialog(&self) -> Task<Message> {
        if self.is_full {
            dialogs::set_full(true)
        } else {
            Task::none()
        }
    }

    /// Runs a dialog of the system. A window that covers the screen would hide
    /// it, so it gives the screen back first.
    pub(super) fn with_dialog(&self, dialog: Task<Message>) -> Task<Message> {
        if self.is_full {
            dialogs::set_full(false).chain(dialog)
        } else {
            dialog
        }
    }

    pub(super) fn pick_folder(&self) -> Task<Message> {
        self.with_dialog(dialogs::folder().map(Message::FolderPicked))
    }

    fn browse(&self) -> Task<Message> {
        self.with_dialog(dialogs::picture().map(Message::Browsed))
    }

    fn ask_where_to_save(&self) -> Task<Message> {
        let folder = self.prefs.captures.folder();
        self.with_dialog(dialogs::new_file(folder).map(Message::SaveAs))
    }

    pub(super) fn show_folder(&mut self) -> Task<Message> {
        let shown = self
            .prefs
            .captures
            .folder()
            .ok_or_else(|| t("save_no_folder").to_string())
            .and_then(|folder: PathBuf| {
                std::fs::create_dir_all(&folder)
                    .and_then(|()| dialogs::show(&folder))
                    .map_err(|error| {
                        let path = dialogs::short(&folder);
                        let reason = error.to_string();
                        t_with(
                            "folder_unreachable",
                            &[("path", &path), ("reason", &reason)],
                        )
                    })
            });
        match shown {
            Ok(()) => Task::none(),
            Err(problem) => self.warn(problem),
        }
    }
}

/// The pointer of the keyboard, as the editor wants it.
fn on_cross(desk: &Desk, at: Point) -> Pointer {
    Pointer {
        at,
        ..desk.pointer(Point::ORIGIN, Modifiers::empty())
    }
}

/// Keeps the pointer of the keyboard in the window when the picture is larger.
fn follow(desk: &mut Desk, at: Point, window: Size, direction: Vector) {
    let place = desk.table.view.to_window(at);
    let inside = Rectangle::with_size(window).shrink(SLIDE);
    if !inside.contains(place) {
        desk.table
            .view
            .pan(direction * (-SLIDE / direction.x.abs().max(direction.y.abs())));
    }
}
