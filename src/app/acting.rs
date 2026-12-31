//! What the user does to the picture: the pointer, the keys and the ways to
//! end the work.

use super::keys::Action;
use super::leftover::Earlier;
use super::opening::Note;
use super::{After, App, FIELD, LONG_NOTICE, Message, Sheet, Stage, Way, desk::Desk, dialogs};
use crate::cli::{Request, USUAL_DELAY, What};
use crate::engine::background;
use crate::engine::capture::{self, CaptureError};
use crate::engine::clipboard::{self, Copy};
use crate::engine::document::Document;
use crate::engine::document::object::Thickness;
use crate::engine::editor::{Pointer, Tool};
use crate::engine::finish::{Caption, Copied, Destination, Finished, Wanted, finish};
use crate::engine::geometry::{Grip, distance_to_segment};
use crate::engine::last_frame::LastFrame;
use crate::engine::negative::{Drawer, Mark};
use crate::engine::render::{aim, flatten};
use crate::engine::scroll::sentences;
use crate::engine::span::{Origin, Taken};
use crate::engine::view::Zoom;
use crate::i18n::{t, t_with};
use crate::layer::Seen;
use crate::on_screen;
use crate::quick;
use crate::report::{Ended, Report};
use crate::screens;
use crate::screens::places::Places;
use crate::trouble;
use crate::ui::viewfinder::Pointed;
use crate::ui::{Look, focus};
use iced::keyboard::Modifiers;
use iced::time::{Duration, Instant};
use iced::widget::operation;
use iced::{Point, Rectangle, Size, Task, Vector};
use image::RgbaImage;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// How much a notch of the wheel enlarges.
const NOTCH: f32 = 1.2;
/// How far a notch, or an arrow key, moves a picture larger than the window.
pub const SLIDE: f32 = 60.0;
/// How far from a corner of the viewfinder it can be caught.
const CORNER_REACH: f32 = 12.0;
/// How long a slow disk is waited for before the window can be closed anyway.
const PATIENCE: Duration = Duration::from_secs(3);
/// How far apart the first picture of the window and the button that Hyprland
/// releases for it can be.
const APPEARING: Duration = Duration::from_millis(150);
/// How near a stroke has to come for the bar to step aside.
const TOO_NEAR: f32 = 40.0;

impl App {
    pub(super) fn act(&mut self, action: Action) -> Task<Message> {
        if self.leaving.is_some() {
            return match action {
                Action::Close | Action::Escape => self.insist(),
                _ => Task::none(),
            };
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
        if self.table_of_photos.is_open {
            return self.act_on_table(action);
        }
        match &mut self.stage {
            Stage::Home { .. } => match action {
                Action::Escape => self.close(),
                Action::Album => self.open_table(),
                // The last photos of the table went to the bin, which closed it.
                Action::Undo => self.put_back(),
                Action::New | Action::Accept => self.capture(),
                Action::Help => self.receive(Message::Sheet(Sheet::Help)),
                _ => Task::none(),
            },
            Stage::Choosing(_) => self.act_on_choice(action),
            Stage::Editing(_) => self.act_on_desk(action),
        }
    }

    fn act_on_sheet(&mut self, sheet: &Sheet, action: Action) -> Task<Message> {
        match (sheet, action) {
            (Sheet::Variants, Action::Tool(tool)) if self.is_tool_in_use(tool) => {
                self.step_variant(true);
                Task::none()
            }
            (Sheet::Variants, Action::Step(way)) if way.x != 0.0 => {
                self.step_variant(way.x > 0.0);
                Task::none()
            }
            (Sheet::Variants, Action::Step(way)) => self.receive(Message::Amount(way.y < 0.0)),
            // Chosen: the work itself goes on.
            (Sheet::Variants, Action::Accept) => {
                self.sheet = None;
                self.explain_the_cut()
            }
            (Sheet::Question(after), Action::Accept) => {
                self.sheet = None;
                self.end(Way::Done, after.clone())
            }
            (Sheet::Leftover(leftover), Action::Accept) => {
                self.answer_leftover(leftover, !leftover.files.is_empty())
            }
            (Sheet::Bin(paths), Action::Accept) => self.put_in_bin(paths.clone()),
            (Sheet::Photo, Action::Accept | Action::AsPhoto) => self.send_as_photo(),
            (
                Sheet::Question(_) | Sheet::Leftover(_) | Sheet::Bin(_) | Sheet::Photo,
                Action::Escape,
            ) => {
                self.sheet = None;
                Task::none()
            }
            (Sheet::Question(_) | Sheet::Leftover(_) | Sheet::Bin(_) | Sheet::Photo, _) => {
                Task::none()
            }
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
        let has_sheets = self.veil.is_some();
        let by = self.stride(action);
        let Stage::Choosing(choosing) = &mut self.stage else {
            return Task::none();
        };
        let kept = match action {
            Action::Accept => choosing.enter(),
            Action::Space => choosing.space(),
            Action::Escape if choosing.field.take().is_some() || choosing.cancel() => None,
            Action::Escape => return iced::exit(),
            Action::Step(_) => {
                choosing.step(by);
                None
            }
            Action::NextScreen => {
                choosing.next_screen(has_sheets, window, scale_factor);
                None
            }
            Action::Again => return self.choose_again(),
            Action::Alone(is_transparent) => return self.take_alone(is_transparent),
            Action::Later => return self.choose_later(),
            Action::Scroll => {
                choosing.scrolls = !choosing.scrolls;
                self.notice = None;
                None
            }
            Action::CopyColour => return self.copy_colour(),
            Action::Help => {
                self.sheet = Some(Sheet::Help);
                None
            }
            _ => None,
        };
        kept.map_or_else(Task::none, |taken| self.keep(taken))
    }

    /// R: the frame of the last capture.
    fn choose_again(&mut self) -> Task<Message> {
        let last = self.last_frame.as_deref().and_then(LastFrame::load);
        let Stage::Choosing(choosing) = &self.stage else {
            return Task::none();
        };
        match last.map(|last| choosing.again(&last)) {
            Some(Some(taken)) => self.keep(taken),
            Some(None) => self.warn(t("again_changed").to_string()),
            None => self.warn(t("again_none").to_string()),
        }
    }

    /// D: this window leaves, and the program starts again with a countdown.
    fn choose_later(&mut self) -> Task<Message> {
        let usual = Request::new(What::Region);
        let scrolls = matches!(&self.stage, Stage::Choosing(choosing) if choosing.scrolls);
        let request = Request {
            what: if scrolls { What::Scroll } else { What::Region },
            delay: Some(USUAL_DELAY),
            ..self.request.clone().unwrap_or(usual)
        };
        let request = Request {
            // A page that scrolls is never captured with it.
            with_pointer: request.with_pointer && !scrolls,
            ..request
        };
        self.outcome.set(Ended::Later(request));
        iced::exit()
    }

    /// W: the lit window without what covers it.
    fn take_alone(&mut self, is_transparent: bool) -> Task<Message> {
        let Stage::Choosing(choosing) = &self.stage else {
            return Task::none();
        };
        let Some((window, origin, scale)) = choosing.window() else {
            let why = if choosing.knows_windows() {
                "alone_no_window"
            } else {
                "choice_unknown_windows"
            };
            return self.warn(t(why).to_string());
        };
        let asked = self
            .request
            .as_ref()
            .is_some_and(|asked| asked.with_pointer);
        let with_pointer = asked || self.prefs.captures.with_pointer;
        let work = move || capture::window_alone(&window, with_pointer).map(Arc::new);
        Task::perform(background::run(work), move |answer| {
            Message::Alone(answer, origin.clone(), scale, is_transparent)
        })
    }

    pub(super) fn show_alone(
        &mut self,
        answer: Option<Result<Arc<RgbaImage>, CaptureError>>,
        origin: Origin,
        scale: f32,
        is_transparent: bool,
    ) -> Task<Message> {
        // The user can have chosen something else in the meantime.
        if !matches!(self.stage, Stage::Choosing(_)) {
            return Task::none();
        }
        let failed = || Err(CaptureError::Refused("no answer".to_string()));
        let picture = match answer.unwrap_or_else(failed) {
            Ok(picture) => Arc::unwrap_or_clone(picture),
            Err(problem) => return self.warn(problem.message()),
        };
        let kept = self.keep(quick::alone(picture, is_transparent, scale, origin));
        if self.leaving.is_some() {
            return kept;
        }
        // The rest of the screen is frozen since the key was pressed: this
        // picture is not.
        Task::batch([kept, self.say(t("alone_is_now").to_string())])
    }

    /// C: the colour under the pointer, as text.
    fn copy_colour(&mut self) -> Task<Message> {
        let Stage::Choosing(choosing) = &self.stage else {
            return Task::none();
        };
        let Some(colour) = choosing.colour() else {
            return Task::none();
        };
        let hex = aim::hex(colour);
        let said = t_with("colour_copied", &[("colour", &hex)]);
        let work = move || clipboard::copy(&Copy::Text(&hex)).map(drop);
        Task::perform(background::run(work), move |answer| {
            Message::Copied(answer, said.clone())
        })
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
    fn keep(&mut self, taken: Taken) -> Task<Message> {
        self.notice = None;
        if let Stage::Choosing(choosing) = &self.stage
            && choosing.scrolls
        {
            return match choosing.plan(&taken) {
                Ok(plan) => self.scroll(plan, taken),
                Err(why) => self.warn(t(why).to_string()),
            };
        }
        let elsewhere = match &self.stage {
            Stage::Choosing(choosing) => choosing.elsewhere(),
            _ => None,
        };
        // Without the editor, there is nothing to show over there.
        let elsewhere = elsewhere.filter(|_| self.veil.is_some() && !self.is_straight());
        let home = Stage::Home { problem: None };
        let moved = match (elsewhere, std::mem::replace(&mut self.stage, home)) {
            (Some((_, size, scale, is_taken)), Stage::Choosing(choosing)) => {
                self.go_to(size, scale, is_taken, choosing.table)
            }
            _ => Task::none(),
        };
        self.show_taken(taken);
        if let Some(veil) = &mut self.veil {
            veil.stay_on(elsewhere.map_or(0, |(screen, ..)| screen));
        }
        // The sheet over the window still stands for one that has not drawn
        // itself.
        if self
            .veil
            .as_ref()
            .is_some_and(|veil| !veil.is_over_the_window())
        {
            self.veil = None;
        }
        if self.is_straight() {
            return self.end_now();
        }
        moved
    }

    /// Without the editor.
    pub(super) fn end_straight(&mut self, taken: Taken) -> Task<Message> {
        self.show_taken(taken);
        self.end_now()
    }

    fn end_now(&mut self) -> Task<Message> {
        // Until everything that was asked for is done.
        self.outcome.set(Ended::Failed);
        self.finish(Way::Done, After::Close)
    }

    /// Whether the capture ends without the editor.
    pub(super) fn is_straight(&self) -> bool {
        !self.has_failed && self.request.as_ref().is_some_and(Request::is_straight)
    }

    fn act_on_desk(&mut self, action: Action) -> Task<Message> {
        let by = self.stride(action);
        let middle = Point::new(self.window.width / 2.0, self.window.height / 2.0);
        let cross = self.cross;
        let Stage::Editing(desk) = &mut self.stage else {
            return Task::none();
        };
        match action {
            Action::Accept => {
                if desk.editor.accept_crop() {
                    self.prefs.tool = desk.editor.tool();
                    return Task::none();
                }
                return self.end(Way::Done, self.way_out());
            }
            Action::AsPhoto => return self.open_frame(),
            Action::Album => return self.open_table(),
            Action::Copy => return self.finish(Way::Copy, After::Stay),
            Action::CopyFile => return self.finish(Way::CopyFile, After::Stay),
            Action::Save => return self.finish(Way::Save, After::Stay),
            Action::SaveAs => return self.ask_where_to_save(),
            Action::Escape => {
                if desk.editor.escape() {
                    return Task::none();
                }
                if self.cross.take().is_none() {
                    return self.leave(self.way_out());
                }
            }
            Action::Undo => desk.editor.undo(),
            Action::Redo => desk.editor.redo(),
            Action::Delete => desk.editor.delete_selected(),
            Action::Step(direction) => {
                let has_selection = desk.editor.selection().next().is_some();
                if has_selection && !desk.editor.is_busy() {
                    desk.editor.nudge(by);
                } else {
                    let limits = desk.editor.limits().to_rectangle();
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
                if desk.editor.tool() == tool && !tool.variants().is_empty() {
                    self.sheet = Some(Sheet::Variants);
                    return self.keep_typing();
                }
                desk.editor.set_tool(tool);
                self.prefs.tool = tool;
            }
            Action::Reorder(is_up) if desk.editor.selection().next().is_none() => {
                desk.table.view.turn_pages(if is_up { -1.0 } else { 1.0 });
            }
            Action::End(is_last) => {
                desk.table
                    .view
                    .turn_pages(if is_last { f32::MAX } else { f32::MIN });
            }
            Action::SelectAll => {
                desk.editor.select_all();
                self.prefs.tool = desk.editor.tool();
            }
            Action::Duplicate => desk.editor.duplicate(),
            Action::Reorder(forward) => desk.editor.reorder(forward),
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

    pub(super) fn is_tool_in_use(&self, tool: Tool) -> bool {
        self.desk().is_some_and(|desk| desk.editor.tool() == tool)
    }

    fn step_variant(&mut self, forward: bool) {
        if let Some(desk) = self.desk_mut() {
            desk.editor.step_variant(forward);
            self.keep_variants();
        }
    }

    /// Nothing on the picture says what a drag does with this variant, until there
    /// is a join.
    pub(super) fn explain_the_cut(&mut self) -> Task<Message> {
        let is_new = self.desk().is_some_and(|desk| {
            desk.editor.is_cutting() && desk.editor.document().cuts().is_empty()
        });
        if is_new {
            self.say_for(t("cut_how").to_string(), LONG_NOTICE)
        } else {
            Task::none()
        }
    }

    /// The next capture starts with the same variants.
    pub(super) fn keep_variants(&mut self) {
        if let Some(variants) = self.desk().map(|desk| desk.editor.variants()) {
            self.prefs.variants = variants;
        }
    }

    /// Adds what the wheel has turned, in lines. Once it makes a notch, whether
    /// it went up.
    pub(super) fn notch(&mut self, lines: f32) -> Option<bool> {
        if self.turned * lines < 0.0 {
            self.turned = 0.0;
        }
        self.turned += lines;
        let is_whole = self.turned.abs() >= 0.999;
        is_whole.then(|| std::mem::take(&mut self.turned) > 0.0)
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
        match (&self.sheet, pointed) {
            (None, _) => {}
            (
                Some(Sheet::Menu(_) | Sheet::Colours | Sheet::Endings | Sheet::Variants),
                Pointed::Asked(_),
            ) => {}
            // A variant is chosen to be drawn: the press already does it.
            (Some(Sheet::Variants), Pointed::Pressed(..) | Pointed::PressedTwice(..)) => {
                self.sheet = None;
            }
            (Some(_), Pointed::Pressed(..) | Pointed::PressedTwice(..)) => {
                self.sheet = None;
                return Task::none();
            }
            _ => return Task::none(),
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
            Pointed::Moved(at, modifiers) => choosing.move_in_window(at, modifiers),
            Pointed::Pressed(at, modifiers) | Pointed::PressedTwice(at, modifiers) => {
                choosing.move_in_window(at, modifiers);
                return self.press_on_choice(true);
            }
            Pointed::Released => return self.press_on_choice(false),
            Pointed::Asked(_) => return self.act_on_choice(Action::Escape),
            Pointed::Panned(_) | Pointed::Scrolled(..) => return Task::none(),
        }
        self.say_where_it_stops()
    }

    /// The pointer is on another screen, or on this one before the window is
    /// there.
    pub(super) fn see(&mut self, seen: Seen) -> Task<Message> {
        let modifiers = self.modifiers;
        let Stage::Choosing(choosing) = &mut self.stage else {
            return Task::none();
        };
        match seen {
            Seen::Moved(screen, at) => {
                choosing.move_on_screen(screen, at, modifiers);
                self.say_where_it_stops()
            }
            Seen::Pressed => self.press_on_choice(true),
            Seen::Released(at) if choosing.is_stroke() => {
                choosing.let_go(at);
                self.end_stroke(at)
            }
            Seen::Released(_) => self.press_on_choice(false),
            Seen::Asked | Seen::Escape => self.act_on_choice(Action::Escape),
            _ => Task::none(),
        }
    }

    /// A button was released at `at` while a region was drawn. Hyprland releases
    /// them all when a window appears, which this one does about when it says
    /// that it is drawn: a release near that moment is not the one of the hand.
    /// Before the window is there, only time can tell.
    pub(super) fn end_stroke(&mut self, at: Instant) -> Task<Message> {
        let Stage::Choosing(choosing) = &mut self.stage else {
            return Task::none();
        };
        if !choosing.has_let_go(at) {
            return Task::none();
        }
        let is_cut = match self.drawn {
            Some(drawn) => drawn.max(at).duration_since(drawn.min(at)) < APPEARING,
            None => {
                let left = APPEARING.saturating_sub(at.elapsed());
                if !left.is_zero() {
                    let wait = background::run(move || std::thread::sleep(left));
                    return Task::perform(wait, move |_| Message::StrokeOver(at));
                }
                false
            }
        };
        if is_cut {
            choosing.go_on_alone();
            return self.say(t("choice_click_to_end").to_string());
        }
        self.press_on_choice(false)
    }

    fn press_on_choice(&mut self, is_down: bool) -> Task<Message> {
        let Stage::Choosing(choosing) = &mut self.stage else {
            return Task::none();
        };
        if is_down {
            if !choosing.leave_field() {
                // The words stay to be corrected, and nothing is taken.
                return self.focus_size();
            }
            choosing.press();
            return Task::none();
        }
        let kept = choosing.release();
        kept.map_or_else(Task::none, |taken| self.keep(taken))
    }

    /// A region cannot go on over a screen of another scale.
    fn say_where_it_stops(&mut self) -> Task<Message> {
        let has_stopped = match &mut self.stage {
            Stage::Choosing(choosing) => choosing.has_stopped(),
            _ => false,
        };
        if !has_stopped || self.notice.is_some() {
            return Task::none();
        }
        self.say(t("choice_other_scale").to_string())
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
                if desk.editor.is_closing() {
                    // The hand does what the message says.
                    self.notice = self.notice.take().filter(|notice| notice.is_problem);
                }
            }
            Pointed::PressedTwice(at, modifiers) => {
                let pointer = desk.pointer(at, modifiers);
                if desk.editor.is_cropping() {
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
            Pointed::Asked(at) => {
                if !desk.editor.is_busy() {
                    let pointer = desk.pointer(at, Modifiers::empty());
                    desk.editor.select_at(pointer);
                    self.sheet = Some(Sheet::Menu(at));
                }
            }
            Pointed::Panned(by) => desk.table.view.pan(by),
            Pointed::Scrolled(at, lines, modifiers) => {
                let is_plain = !modifiers.command() && !modifiers.shift() && lines.y != 0.0;
                if is_plain && self.turn_amount(at, lines.y) {
                    return;
                }
                let Some(desk) = self.desk_mut() else {
                    return;
                };
                let view = &mut desk.table.view;
                if modifiers.command() {
                    view.zoom_by(NOTCH.powf(lines.y), at);
                } else if modifiers.shift() {
                    view.pan(Vector::new(lines.y, lines.x) * SLIDE);
                } else {
                    view.pan(lines * SLIDE);
                }
                // The hand is over another place of the picture now.
                let pointer = desk.pointer(at, modifiers);
                desk.editor.drag(pointer);
            }
        }
    }

    /// The wheel over a badge or a call-out. False when it is for the picture.
    fn turn_amount(&mut self, at: Point, lines: f32) -> bool {
        let Some(id) = self.desk().and_then(|desk| desk.amount_at(at)) else {
            return false;
        };
        if let Some(more) = self.notch(lines)
            && let Some(desk) = self.desk_mut()
        {
            desk.editor.step_amount_of(id, more);
        }
        true
    }

    /// The bar and the rest give way to a stroke, and come back after it.
    fn step_aside(&mut self, stroke: Option<Point>) {
        let places = self.places(&Look::current(self.window));
        let is_near = |area: Rectangle| stroke.is_some_and(|at| area.expand(TOO_NEAR).contains(at));
        let shown = |is_near| if is_near { 0.15 } else { 1.0 };
        let letters = 150.0 * places.unit;
        let small = self.desk().and_then(|desk| desk.small);
        let corner = small.map_or(places.pile(), |small| small.paper);
        let rest = is_near(corner)
            || is_near(places.label(letters, false))
            || is_near(places.label(letters, true));
        self.motion.bar.go(shown(is_near(places.bar)), self.now);
        self.motion.rest.go(shown(rest), self.now);
    }

    /// The corner of the viewfinder under `at`. It can be dragged with any
    /// tool, which crops the picture.
    pub fn corner_at(&self, at: Point) -> Option<Grip> {
        let desk = self.desk()?;
        if desk.editor.is_cropping() || desk.editor.typing().is_some() {
            return None;
        }
        let places = self.places(&Look::current(self.window));
        let corners = screens::corners(self, &places);
        [
            Grip::TopLeft,
            Grip::TopRight,
            Grip::BottomLeft,
            Grip::BottomRight,
        ]
        .into_iter()
        .zip(corners.lines().into_iter().zip(corners.inks))
        .find(|(_, (line, ink))| {
            let is_drawn = ink.a > 0.0;
            is_drawn
                && line
                    .windows(2)
                    .any(|ends| distance_to_segment(at, ends[0], ends[1]) <= CORNER_REACH)
        })
        .map(|(grip, _)| grip)
    }

    /// Where the end of the work leads: a photo that was taken from the table goes
    /// back to it.
    pub fn way_out(&self) -> After {
        if self.came_from_table {
            After::Table
        } else {
            After::Close
        }
    }

    /// Closes the window, or asks what to do with the work.
    fn close(&mut self) -> Task<Message> {
        if matches!(self.sheet, Some(Sheet::Question(After::Close))) {
            // A key pressed twice is not an answer.
            return Task::none();
        }
        self.leave(After::Close)
    }

    /// Goes on with `after`, once nothing can be lost.
    pub(super) fn leave(&mut self, after: After) -> Task<Message> {
        let has_work = self.desk_mut().is_some_and(|desk| {
            // An empty text is an object until it is finished.
            desk.editor.finish_text();
            desk.editor.document().has_unkept_work()
        });
        if has_work {
            self.page = None;
            self.sheet = Some(Sheet::Question(after));
            return Task::none();
        }
        if !matches!(after, After::Stay) && self.asks_about_the_first(None, &after) {
            return Task::none();
        }
        self.go(after)
    }

    pub(super) fn go(&mut self, after: After) -> Task<Message> {
        match after {
            After::Stay => Task::none(),
            After::Close => {
                self.save_tool();
                if self.finishing > 0 {
                    // The end of the program would take the copy or the file
                    // with it: `finished` closes the window.
                    self.wait_for(After::Close);
                    return Task::none();
                }
                self.end_work();
                // Nothing is written of it any more while the window closes.
                self.session_folder = None;
                iced::exit()
            }
            After::Table => {
                self.save_tool();
                self.end_work();
                self.stage = Stage::Home { problem: None };
                self.motion.flight.jump(0.0);
                self.open_table()
            }
            After::Open(path) => self.open(path),
            After::Show(shown) => {
                self.page = None;
                self.came_from_table = self.table_of_photos.is_open;
                self.show(shown.document.snapshot());
                self.start_readable();
                let note = match shown.note {
                    Some(Note::Problem(note)) => self.warn(t(note).to_string()),
                    Some(Note::Fact(note)) => self.say_for(t(note).to_string(), LONG_NOTICE),
                    None => Task::none(),
                };
                if shown.work.is_some() {
                    // Kept until the new window has written it again.
                    self.recovery.source.clone_from(&shown.work);
                    return Task::batch([self.load_photos(false), note]);
                }
                if let Some(file) = &shown.file {
                    let document = Arc::new(shown.document.snapshot());
                    self.saved = Some((document.clone(), file.clone()));
                    self.earlier.push(Earlier {
                        file: Some(file.clone()),
                        document,
                    });
                }
                note
            }
        }
    }

    /// A long picture starts at its beginning, large enough to be read.
    pub(super) fn start_readable(&mut self) {
        let places = Places::new(self.window, &Look::current(self.window));
        self.leave_room(&places);
        if let Some(desk) = self.desk_mut() {
            desk.table.view.start_readable();
        }
    }

    /// Shows nothing but the picture that leaves, until it is copied or saved.
    fn wait_for(&mut self, after: After) {
        self.leaving = Some(after);
        self.leaving_since = self.now;
        (self.sheet, self.notice, self.page) = (None, None, None);
        self.motion.flight.go(1.0, self.now);
    }

    /// The window is asked to close while a copy or a file is being made. A
    /// disk of the network can hang for ever: the second time is an answer.
    fn insist(&mut self) -> Task<Message> {
        if self.now.duration_since(self.leaving_since) < PATIENCE {
            return Task::none();
        }
        if self.notice.is_some() {
            return iced::exit();
        }
        self.warn(t("still_finishing").to_string())
    }

    pub(super) fn finish(&mut self, way: Way, after: After) -> Task<Message> {
        let Some(desk) = self.desk_mut() else {
            return Task::none();
        };
        desk.release();
        desk.editor.finish_text();
        let document = Arc::new(desk.editor.document().snapshot());
        let Some(wanted) = self.wanted(way, &document) else {
            return self.warn(t("save_no_folder").to_string());
        };

        self.sheet = None;
        self.finishing += 1;
        if !matches!(after, After::Stay) {
            self.wait_for(after);
        }
        let to_bin = std::mem::take(&mut self.to_bin);
        let wanted = Wanted {
            bin: to_bin,
            ..wanted
        };
        let drawer = self.drawer.clone();
        let keeps = self.prefs.captures.keep_negatives;
        let work = {
            let document = document.clone();
            // The file that is there already has its negative.
            let keeps = keeps && !matches!(wanted.save, Some(Destination::Saved(_)));
            move || {
                let to_bin = wanted.bin.iter();
                let marks = drawer.iter().flat_map(|drawer| {
                    let to_bin = to_bin.clone();
                    to_bin.map(|photo| drawer.mark(photo))
                });
                let marks: Vec<_> = marks.collect();
                let finished = finish(&flatten(&document), wanted);
                if let Some(drawer) = drawer {
                    keep_negatives(&drawer, &document, &finished, keeps, &marks);
                }
                let gone = finished.binned.iter().flatten();
                on_screen::take_away(gone.map(|binned| binned.photo.clone()).collect());
                finished
            }
        };
        Task::perform(background::run(work), move |finished| {
            Message::Finished(document.clone(), finished)
        })
    }

    /// What has to be done for `way`. `None` when there is no folder to save
    /// in.
    pub(super) fn wanted(&self, way: Way, document: &Document) -> Option<Wanted> {
        let captures = &self.prefs.captures;
        if way == Way::Done
            && self.is_straight()
            && let Some(request) = &self.request
        {
            return quick::wanted(request, captures, &self.origin);
        }
        let usual = || quick::usual(captures, &self.origin);
        // A second file of the same picture would only be in the way.
        let saved = self.saved.as_ref().filter(|(saved, path)| {
            saved.has_same_picture(document) && saved.is_same_work(document) && path.is_file()
        });
        let saved = saved.map(|(_, path)| path);
        let there = |path: &PathBuf| Destination::Saved(path.clone());
        let copy = match way {
            Way::Done | Way::Copy | Way::Photo(_) => Some(Copied::Picture),
            Way::CopyFile => Some(Copied::File),
            Way::Save | Way::SaveAs(_) | Way::Tidy => None,
        };
        let photo = match &way {
            Way::Photo(words) => Some(Caption {
                words: words.clone(),
                font: colony_ui::ui_font(),
            }),
            _ => None,
        };
        let save = match way {
            Way::Done if captures.keep_files => Some(saved.map(there).or_else(usual)?),
            Way::Photo(_) if captures.keep_files => {
                // The white frame goes beside it: not in the folder of another
                // program.
                let folder = captures.folder();
                let is_ours = |path: &&PathBuf| path.parent() == folder.as_deref();
                Some(saved.filter(is_ours).map(there).or_else(usual)?)
            }
            Way::Save => Some(usual()?),
            Way::CopyFile => Some(saved.map(there).or_else(usual)?),
            Way::SaveAs(path) => Some(Destination::File(path)),
            Way::Done | Way::Copy | Way::Photo(_) | Way::Tidy => None,
        };
        Some(Wanted {
            copy,
            save,
            photo,
            ..Wanted::default()
        })
    }

    pub(super) fn finished(
        &mut self,
        document: &Arc<Document>,
        finished: Option<Finished>,
    ) -> Task<Message> {
        self.finishing -= 1;
        let problems = finished
            .as_ref()
            .map_or_else(|| vec![t("finish_failed").to_string()], Finished::problems);
        // The question comes back with the next end: the user has asked for
        // something that is not done. Also when nobody knows what was done.
        let leaves_a_file = finished
            .as_ref()
            .is_none_or(|finished| finished.leaves_a_file);
        if leaves_a_file {
            self.has_answered = false;
        }
        let finished = finished.unwrap_or_default();
        let copied = finished.is_copied();
        let is_lost = matches!(finished.saved, Some(Err(_)));
        let file = finished.file().map(Path::to_path_buf);
        let is_new = file.is_some();
        self.done.add(&finished);
        if copied || is_new || finished.is_piped() {
            if let Some(desk) = self.desk_mut() {
                desk.editor.mark_kept(document);
            }
            let ending = self.request.as_ref().map(|request| &request.ending);
            if ending.is_none_or(|ending| {
                self.done
                    .has_everything(ending, self.prefs.captures.keep_files)
            }) {
                let report = self.done.report(ending, document, &self.origin);
                self.outcome.set(self.ended(report));
            }
            if let Some(path) = &self.last_frame {
                quick::remember(path, &self.origin, document);
            }
        }
        let files = file.as_ref().map(|file| Some(file.clone()));
        let copies = copied.then_some(None);
        // Another picture can be on the table by now.
        let is_here = self
            .desk()
            .is_some_and(|desk| desk.editor.document().has_same_picture(document));
        for file in files.into_iter().chain(copies).filter(|_| is_here) {
            // A file never changes: what it showed first counts.
            let is_known = file.is_some() && self.earlier.iter().any(|known| known.file == file);
            if !is_known {
                self.earlier.push(Earlier {
                    file,
                    document: document.clone(),
                });
            }
        }
        if let Some(file) = file.as_ref().filter(|_| is_here) {
            self.saved = Some((document.clone(), file.clone()));
        }
        let shown = file.as_deref().map(dialogs::short);
        if !problems.is_empty() {
            // The picture comes back: nothing is lost.
            self.leaving = None;
            self.motion.flight.go(0.0, self.now);
            if self.is_straight() {
                // Whoever started the program reads it there.
                eprintln!("{}", problems.join("\n"));
            }
            // The editor is there now: it ends as it always does.
            self.has_failed = true;
            // What worked is said too, and where else the picture can go.
            let copied = copied.then(|| t("copied").to_string());
            let saved = shown.map(|path| t_with("saved_to", &[("path", &path)]));
            let keys = screens::shifted("key_s");
            let elsewhere = is_lost.then(|| t_with("save_elsewhere", &[("keys", &keys)]));
            // The reason is there when the bin itself has refused it.
            let waits = leaves_a_file && finished.binned.is_empty();
            let waits = waits.then(|| t("first_waits").to_string());
            let text = problems.into_iter().chain(elsewhere).chain(waits);
            let text: Vec<_> = text.chain(copied).chain(saved).collect();
            return Task::batch([self.warn(text.join("\n")), self.load_photos(is_new)]);
        }
        if self.leaving.is_some() && self.finishing > 0 {
            return Task::none();
        }
        let left = self.leaving.take();
        // Only the table says what became of the photo: the others leave.
        if let Some(after) = left.as_ref().filter(|after| !matches!(after, After::Table)) {
            return self.go(after.clone());
        }
        let said = match shown {
            Some(path) if copied && left.is_none() => t_with("file_copied", &[("path", &path)]),
            Some(path) => t_with("saved_to", &[("path", &path)]),
            None => t("copied").to_string(),
        };
        let next = match left {
            Some(after) => self.go(after),
            None => self.load_photos(is_new),
        };
        Task::batch([next, self.say(said)])
    }

    /// A page with something missing is not what a script asked for. In the editor,
    /// the user has seen it.
    fn ended(&self, report: Report) -> Ended {
        match report.missing.as_deref() {
            Some(missing) if !missing.is_empty() && self.is_straight() => {
                eprintln!("{}", sentences(missing));
                Ended::Partly(report)
            }
            _ => Ended::Done(report),
        }
    }

    /// A new capture. This window would be on it, so another Photogenic takes
    /// it once this one is gone.
    pub(super) fn capture(&mut self) -> Task<Message> {
        if self.cannot_capture.is_some() {
            return Task::none();
        }
        match dialogs::start_again() {
            Ok(()) => iced::exit(),
            Err(error) => {
                trouble::noted("cannot start again", &error);
                self.warn(t("capture_no_start").to_string())
            }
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

    pub(super) fn add_folder(&self) -> Task<Message> {
        self.with_dialog(dialogs::folder().map(Message::FolderAdded))
    }

    /// How much room the changeable photos take, for Preferences.
    pub(super) fn measure_drawer(&self) -> Task<Message> {
        let Some(drawer) = self.drawer.clone() else {
            return Task::none();
        };
        Task::perform(background::run(move || drawer.size()), Message::DrawerSize)
    }

    pub(super) fn erase_negatives(&mut self) -> Task<Message> {
        if let Some(page) = &mut self.page {
            page.asks_to_erase = false;
        }
        let Some(drawer) = self.drawer.clone() else {
            return Task::none();
        };
        let work = move || {
            drawer.erase_all();
            drawer.size()
        };
        Task::perform(background::run(work), Message::Erased)
    }

    /// `size` is what is left.
    pub(super) fn are_erased(&mut self, size: Option<(usize, u64)>) -> Task<Message> {
        self.drawer_size = size;
        if size.is_some_and(|(count, _)| count == 0) {
            self.say(t("negatives_erased").to_string())
        } else {
            self.warn(t("negatives_not_erased").to_string())
        }
    }

    fn browse(&self) -> Task<Message> {
        self.with_dialog(dialogs::picture().map(Message::Browsed))
    }

    fn ask_where_to_save(&self) -> Task<Message> {
        let folder = self.prefs.captures.folder();
        self.with_dialog(dialogs::new_file(folder).map(Message::SaveAs))
    }

    pub(super) fn show_folder(&mut self) -> Task<Message> {
        let Some(folder) = self.prefs.captures.folder() else {
            return self.warn(t("save_no_folder").to_string());
        };
        let path = dialogs::short(&folder);
        if let Err(error) = std::fs::create_dir_all(&folder) {
            let kind = trouble::noted("cannot make the folder", &error);
            let reason = trouble::plain(kind);
            let words = [("path", &*path), ("reason", reason)];
            return self.warn(t_with("folder_unreachable", &words));
        }
        if let Err(error) = crate::programs::show(&folder) {
            trouble::noted("no file manager", &error);
            return self.warn(t_with("folder_not_shown", &[("path", &path)]));
        }
        Task::none()
    }
}

/// Keeps what can still be changed in a photo that was just saved, and nothing
/// of the ones that went to the bin with their secret. `marks` are theirs, taken
/// before they went.
fn keep_negatives(
    drawer: &Drawer,
    document: &Document,
    finished: &Finished,
    keeps: bool,
    marks: &[Mark],
) {
    if let Some(file) = finished.file().filter(|_| keeps)
        && let Err(error) = drawer.keep(file, document)
    {
        tracing::warn!("this photo cannot be changed later: {error}");
    }
    let gone = finished.binned.iter().zip(marks);
    for (_, mark) in gone.filter(|(binned, _)| binned.is_ok()) {
        drawer.forget(mark);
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
