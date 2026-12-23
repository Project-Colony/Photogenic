//! The window: its state, and what each message does. How it is drawn is in
//! `src/screens/`.

mod acting;
pub mod choosing;
pub mod desk;
mod dialogs;
mod keys;
mod photos;
#[cfg(test)]
mod pictures;
#[cfg(test)]
pub mod tests;

use crate::capture_lock::CaptureLock;
use crate::engine::background;
use crate::engine::capture::{self, Capture, CaptureError};
use crate::engine::clipboard::{self, PasteError};
use crate::engine::document::Document;
use crate::engine::document::object::{Colour, Ink, Thickness};
use crate::engine::editor::Tool;
use crate::engine::finish::Finished;
use crate::engine::open::{self, OpenError};
use crate::i18n::{self, t, t_with};
use crate::preferences::{self, Captures, Language, Prefs};
use crate::screens::places::Places;
use crate::shortcuts::{self, Desktop};
use crate::trouble;
use crate::ui::look::Look;
use crate::ui::motion::Glide;
use crate::ui::viewfinder::Pointed;
use crate::{Start, screens};
use choosing::Choosing;
use colony_ui::preferences::Change;
use colony_ui::theme::{active_palette, effective_accent};
use desk::{Desk, Table, Tone};
use iced::time::{Duration, Instant};
use iced::widget::{operation, text_editor};
use iced::{Color, Element, Event, Point, Rectangle, Size, Subscription, Task, Theme, keyboard};
use iced::{event, window};
use image::RgbaImage;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

/// The field over the picture.
pub const FIELD: &str = "text";
/// The scrolled part of Preferences.
pub const PAGE: &str = "page";

/// How long a message that asks for nothing stays.
const NOTICE: Duration = Duration::from_secs(4);
/// The same for the first one, which has to be read.
const FIRST_NOTICE: Duration = Duration::from_secs(12);
const QUICK: Duration = Duration::from_millis(160);
const FLIGHT: Duration = Duration::from_millis(280);
/// From the picture to the corners of the viewfinder.
const AROUND: f32 = 14.0;

pub struct App {
    pub prefs: Prefs,
    /// Where preferences are saved. `None` keeps them in memory: in the tests,
    /// and on a system without a configuration folder.
    pub prefs_path: Option<PathBuf>,
    pub page: Option<Page>,

    pub stage: Stage,
    /// A picture is on its way, from a file or the clipboard.
    pub opening: Option<Opening>,
    openings: usize,
    pub sheet: Option<Sheet>,
    pub notice: Option<Notice>,
    notices: usize,
    /// How many threads are copying or saving. The program must not end
    /// before them.
    finishing: usize,
    /// What follows once they are done. The window shows nothing else.
    pub leaving: Option<After>,
    leaving_since: Instant,
    /// Told by a notification once the window has closed.
    last_words: LastWords,

    pub window: Size,
    scale_factor: f32,
    /// The window covers the screen, or will again once a dialog is closed.
    is_full: bool,
    pub now: Instant,

    /// The pointer of the keyboard over the picture, in its pixels.
    pub cross: Option<Point>,
    /// How many times in a row an arrow key was pressed.
    steps: u32,
    /// H is held: only the picture shows.
    pub is_bare: bool,
    pub motion: Motion,
    pub inks: Inks,
    pub photos: Vec<photos::Photo>,
    /// Why this desktop cannot be captured, whatever is tried.
    pub cannot_capture: Option<CaptureError>,
    /// For the lines that bind the capture keys.
    pub desktop: Desktop,
    program: PathBuf,
    /// The button that copied these lines says so.
    pub has_copied_lines: bool,
    /// As they were in the file at launch, or are since.
    saved_tool: (Tool, Ink),
    /// Held until something is chosen, so that a second press on the capture
    /// key does not capture this window.
    lock: Option<CaptureLock>,
    /// `--copy`: the region is copied and saved at once.
    is_quick: bool,
}

pub type LastWords = Arc<Mutex<Option<String>>>;

pub struct Opening {
    /// Two pictures can be on their way: only the last one asked for counts.
    number: usize,
    /// The work that the user has agreed to lose for it. What was drawn since
    /// then is something else.
    given_up: Option<Document>,
}

/// What moves by itself.
pub struct Motion {
    pub corners: Glide<Rectangle>,
    /// Under the tool in use, counted in tools.
    pub disc: Glide<f32>,
    /// How much of the bar, and of the rest, shows: a stroke that comes near
    /// makes them step aside.
    pub bar: Glide<f32>,
    pub rest: Glide<f32>,
    /// The finished picture goes to the pile.
    pub flight: Glide<f32>,
    /// A new photo falls on the pile.
    pub landing: Glide<f32>,
}

/// The colours that can be read over the picture where they are.
#[derive(Debug, Clone, Copy)]
pub struct Inks {
    pub name: Label,
    pub size: Label,
    pub corners: [Color; 4],
}

#[derive(Debug, Clone, Copy)]
pub struct Label {
    pub ink: Color,
    /// The picture is too uneven there: the words need a glass behind them.
    pub on_glass: bool,
}

#[derive(Debug, Default)]
pub struct Page {
    /// The selected category, an index into the category list.
    pub category: usize,
    /// The open sections, by key.
    pub expanded: HashSet<String>,
}

impl Page {
    /// With the language in sight: it is alone in its category.
    fn open(category: usize) -> Self {
        Self {
            category,
            expanded: HashSet::from([screens::preferences::LANGUAGE_SECTION.to_string()]),
        }
    }
}

pub enum Stage {
    /// Without a picture. The sentence says why a capture did not come.
    Home {
        problem: Option<String>,
    },
    Choosing(Box<Choosing>),
    Editing(Box<Desk>),
}

/// What lies over the picture and takes the keyboard.
#[derive(Clone)]
pub enum Sheet {
    Help,
    /// Every colour, and the three thicknesses.
    Colours,
    /// The other ways to end.
    Endings,
    /// What a click with the other button on the picture offers, there.
    Menu(Point),
    /// There is work that is neither copied nor saved.
    Question(After),
}

#[derive(Clone)]
pub enum After {
    Stay,
    Close,
    Open(PathBuf),
    Show(Arc<RgbaImage>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    pub text: String,
    pub is_problem: bool,
    number: usize,
}

/// The ways to end the work, or a part of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Way {
    /// Copied and saved, as Preferences say.
    Done,
    Copy,
    Save,
    SaveAs(PathBuf),
}

#[derive(Clone)]
pub enum Message {
    /// Everything that a key and a button do alike.
    Act(keys::Action),
    Key(keys::Press),
    /// A key was released: H no longer hides, and a run of arrows has ended.
    KeyUp,
    Pointed(Pointed),
    Colour(Colour),
    Thickness(Thickness),
    /// The wheel over the colours.
    Wheel(f32),
    Sheet(Sheet),
    CloseSheet,
    Typed(text_editor::Action),

    Finish(Way, After),
    Finished(Arc<Document>, Option<Finished>),
    Discard(After),

    OpenPhoto(PathBuf),
    Browsed(Option<PathBuf>),
    SaveAs(Option<PathBuf>),
    Opened(usize, Option<Result<Arc<RgbaImage>, OpenError>>),
    Pasted(usize, Option<Result<Arc<RgbaImage>, PasteError>>),
    Photos(Option<Vec<photos::Photo>>, bool),

    TogglePreferences,
    /// Opens Preferences on the capture keys.
    ShowKeys,
    Category(usize),
    ToggleSection(&'static str),
    Preference(Change),
    Language(Language),
    Captures(Captures),
    PickFolder,
    FolderPicked(Option<PathBuf>),
    ShowFolder,
    CopyShortcuts(String),
    Welcomed,

    DismissNotice,
    NoticeOver(usize),
    Frame(Instant),
    Resized(Size),
    Rescaled(f32),
    Opening(window::Id, Size),
}

impl App {
    /// The state at launch, with the saved preferences in effect before the
    /// first frame is drawn.
    pub fn boot(
        start: Start,
        lock: Option<CaptureLock>,
        last_words: LastWords,
    ) -> (Self, Task<Message>) {
        let prefs_path = preferences::file_path();
        let loaded = prefs_path
            .as_deref()
            .map_or(Ok(Prefs::default()), preferences::load);
        let (prefs, error) = match loaded {
            Ok(prefs) => (prefs, None),
            Err(error) => (Prefs::default(), Some(error)),
        };
        // Before the notice below, so it is written in the chosen language.
        prefs.apply();

        let mut app = Self::new(prefs);
        app.prefs_path = prefs_path;
        app.lock = lock;
        app.last_words = last_words;
        let notice = error.map_or_else(Task::none, |error| {
            tracing::warn!("cannot read the preferences: {error}");
            app.warn(t("preferences_load_failed").to_string())
        });
        let begun = app.begin(start);
        if matches!(app.stage, Stage::Home { .. }) {
            app.cannot_capture = capture::why_not();
        }
        let photos = app.load_photos(false);
        let settled = app.settle(true);
        (app, Task::batch([notice, begun, photos, settled]))
    }

    pub fn new(prefs: Prefs) -> Self {
        let window = crate::ui::look::DRAWN_FOR;
        let now = Instant::now();
        let saved_tool = (prefs.tool, prefs.ink);
        Self {
            prefs,
            prefs_path: None,
            page: None,
            stage: Stage::Home { problem: None },
            opening: None,
            openings: 0,
            sheet: None,
            notice: None,
            notices: 0,
            finishing: 0,
            leaving: None,
            leaving_since: now,
            last_words: LastWords::default(),
            window,
            scale_factor: 1.0,
            is_full: false,
            now,
            cross: None,
            steps: 0,
            is_bare: false,
            motion: Motion {
                corners: Glide::new(Rectangle::default(), QUICK),
                disc: Glide::new(f32::from(saved_tool.0 as u8), QUICK),
                bar: Glide::new(1.0, QUICK),
                rest: Glide::new(1.0, QUICK),
                flight: Glide::new(0.0, FLIGHT),
                landing: Glide::new(1.0, FLIGHT),
            },
            inks: Inks::plain(Color::WHITE),
            photos: Vec::new(),
            cannot_capture: None,
            desktop: Desktop::current(),
            program: shortcuts::program(),
            has_copied_lines: false,
            saved_tool,
            lock: None,
            is_quick: false,
        }
    }

    fn begin(&mut self, start: Start) -> Task<Message> {
        match start {
            Start::Home => Task::none(),
            Start::File(path) => self.open(path),
            Start::StandardInput => {
                let number = self.expect_a_picture();
                Task::perform(
                    background::run(|| open::standard_input().map(Arc::new)),
                    move |answer| Message::Opened(number, answer),
                )
            }
            // A capture that failed opens an ordinary window.
            Start::Region { capture, is_quick } => {
                self.is_full = capture.is_ok();
                self.is_quick = is_quick && self.is_full;
                self.freeze(capture)
            }
            Start::Window(capture) => {
                self.is_full = capture.is_ok();
                self.take_window(capture)
            }
            Start::Screen(capture) => {
                self.is_full = capture.is_ok();
                match capture {
                    Ok(capture) => {
                        let screen = &capture.screens[0];
                        self.scale_factor = screen.scale;
                        let document = Document::new(screen.picture.clone(), screen.scale);
                        self.show(document);
                    }
                    Err(problem) => self.fail_to_capture(&problem),
                }
                Task::none()
            }
        }
    }

    fn freeze(&mut self, capture: Result<Capture, CaptureError>) -> Task<Message> {
        match capture {
            Ok(capture) => {
                // The window is not there yet: the screen knows its scale.
                self.scale_factor = capture.screens[0].scale;
                let choosing = Choosing::new(capture, self.window, self.scale_factor);
                self.stage = Stage::Choosing(Box::new(choosing));
            }
            Err(problem) => self.fail_to_capture(&problem),
        }
        Task::none()
    }

    fn take_window(&mut self, capture: Result<Capture, CaptureError>) -> Task<Message> {
        let active = capture
            .as_ref()
            .ok()
            .and_then(|capture| capture.screens[0].active_window);
        match (capture, active) {
            (Ok(capture), Some(window)) => {
                let screen = &capture.screens[0];
                self.scale_factor = screen.scale;
                let document = Document::new(screen.picture.clone(), screen.scale);
                self.show(document.cropped_to(window));
                Task::none()
            }
            (capture, _) => {
                let knows_windows = capture.as_ref().is_ok_and(|capture| capture.knows_windows);
                let has_failed = capture.is_err();
                let frozen = self.freeze(capture);
                if has_failed {
                    return frozen;
                }
                let why = if knows_windows {
                    "choice_no_window"
                } else {
                    "choice_unknown_windows"
                };
                Task::batch([frozen, self.warn(t(why).to_string())])
            }
        }
    }

    fn fail_to_capture(&mut self, problem: &CaptureError) {
        tracing::warn!("no capture: {problem:?}");
        self.lock = None;
        self.stage = Stage::Home {
            problem: Some(problem.message()),
        };
    }

    /// Puts `document` on the table.
    fn show(&mut self, document: Document) {
        let table = Table::new(self.window, self.scale_factor, document.visible());
        self.show_on(document, table);
    }

    fn show_on(&mut self, document: Document, table: Table) {
        let desk = Desk::new(document, self.prefs.tool, self.prefs.ink, table);
        self.stage = Stage::Editing(Box::new(desk));
        // Nothing left to choose: the capture keys work again.
        self.lock = None;
        (self.cross, self.sheet) = (None, None);
        self.motion.flight.jump(0.0);
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        if let Message::Frame(now) = message {
            self.now = self.now.max(now);
            return Task::none();
        }
        self.now = self.now.max(Instant::now());
        let follows_hand = matches!(message, Message::Pointed(_) | Message::Resized(_));
        let done = self.receive(message);
        let settled = self.settle(follows_hand);
        Task::batch([done, settled])
    }

    fn receive(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Act(action) => return self.act(action),
            Message::Key(press) => {
                let is_typing = self
                    .desk()
                    .is_some_and(|desk| desk.editor.typing().is_some());
                self.steps = if press.is_repeated { self.steps + 1 } else { 0 };
                if let Some(action) = keys::action(&press, is_typing) {
                    return self.act(action);
                }
            }
            Message::KeyUp => {
                self.is_bare = false;
                self.steps = 0;
            }
            Message::Pointed(pointed) => return self.point(pointed),
            Message::Colour(colour) => {
                self.prefs.ink.colour = colour;
                if let Some(desk) = self.desk_mut() {
                    desk.editor.set_colour(colour);
                }
                return self.keep_typing();
            }
            Message::Thickness(thickness) => {
                self.set_thickness(thickness);
                return self.keep_typing();
            }
            Message::Wheel(lines) => self.thicker(lines > 0.0),
            Message::Sheet(sheet) => {
                let is_same = self.sheet.as_ref().is_some_and(|open| {
                    std::mem::discriminant(open) == std::mem::discriminant(&sheet)
                });
                self.sheet = (!is_same).then_some(sheet);
            }
            Message::CloseSheet => self.sheet = None,
            Message::Typed(action) => {
                if let Some(desk) = self.desk_mut() {
                    desk.type_in(action);
                }
            }

            Message::Finish(way, after) => return self.finish(way, after),
            Message::Finished(document, finished) => return self.finished(&document, finished),
            Message::Discard(after) => {
                self.sheet = None;
                let is_opening = matches!(after, After::Open(_));
                let given_up = self.desk().map(|desk| desk.editor.document().snapshot());
                let gone = self.go(after);
                if let Some(opening) = self.opening.as_mut().filter(|_| is_opening) {
                    opening.given_up = given_up;
                }
                return gone;
            }

            Message::OpenPhoto(path) => return self.leave(After::Open(path)),
            Message::Browsed(path) => {
                let back = self.after_dialog();
                let opened = path.map_or_else(Task::none, |path| self.leave(After::Open(path)));
                return Task::batch([back, opened]);
            }
            Message::SaveAs(path) => {
                let back = self.after_dialog();
                let saved = path.map_or_else(Task::none, |path| {
                    self.finish(Way::SaveAs(path), After::Stay)
                });
                return Task::batch([back, saved]);
            }
            Message::Opened(number, answer) => {
                let answer = answer.unwrap_or(Err(OpenError::Damaged));
                return self.arrived(number, answer.map_err(|problem| problem.message()));
            }
            Message::Pasted(number, answer) => {
                let answer = answer.unwrap_or(Err(PasteError::Open(OpenError::Damaged)));
                return self.arrived(number, answer.map_err(|problem| problem.message()));
            }
            Message::Photos(photos, is_new) => {
                if let Some(photos) = photos {
                    self.photos = photos;
                    if is_new {
                        self.motion.landing.jump(0.0);
                        self.motion.landing.go(1.0, self.now);
                    }
                }
            }

            Message::TogglePreferences => {
                self.sheet = None;
                self.has_copied_lines = false;
                self.page = match self.page {
                    Some(_) => None,
                    None => Some(Page::open(0)),
                };
                if self.page.is_none() {
                    return self.load_photos(false);
                }
            }
            Message::ShowKeys => {
                self.sheet = None;
                self.has_copied_lines = false;
                self.page = Some(Page::open(screens::preferences::KEYS_CATEGORY));
            }
            Message::Category(category) => {
                if let Some(page) = &mut self.page {
                    page.category = category;
                }
                return operation::snap_to(PAGE, iced::widget::scrollable::RelativeOffset::START);
            }
            Message::ToggleSection(key) => {
                if let Some(page) = &mut self.page
                    && !page.expanded.remove(key)
                {
                    page.expanded.insert(key.to_string());
                }
            }
            Message::Preference(change) => {
                let saved = self.change_preferences(|prefs| prefs.standard.update(change));
                if matches!(change, Change::Theme { .. }) {
                    return Task::batch([saved, self.say(t("theme_applied").to_string())]);
                }
                return saved;
            }
            Message::Language(language) => {
                i18n::set_locale(language.locale());
                return self.change_preferences(|prefs| prefs.language = language);
            }
            Message::Captures(captures) => {
                return self.change_preferences(|prefs| prefs.captures = captures.clone());
            }
            Message::PickFolder => return self.pick_folder(),
            Message::FolderPicked(folder) => {
                let back = self.after_dialog();
                let Some(folder) = folder else {
                    return back;
                };
                let saved =
                    self.change_preferences(|prefs| prefs.captures.folder = Some(folder.clone()));
                return Task::batch([back, saved]);
            }
            Message::ShowFolder => return self.show_folder(),
            Message::CopyShortcuts(lines) => {
                self.has_copied_lines = true;
                return iced::clipboard::write(lines);
            }
            Message::Welcomed => return self.change_preferences(|prefs| prefs.welcomed = true),

            Message::DismissNotice => self.notice = None,
            Message::NoticeOver(number) => {
                self.notice = self.notice.take().filter(|notice| notice.number != number);
            }
            Message::Frame(_) => {}
            Message::Resized(size) => self.resize(size, self.scale_factor),
            Message::Rescaled(scale) => self.resize(self.window, scale),
            Message::Opening(id, size) => {
                self.resize(size, self.scale_factor);
                return window::scale_factor(id).map(Message::Rescaled);
            }
        }
        Task::none()
    }

    fn resize(&mut self, window: Size, scale_factor: f32) {
        self.window = window;
        self.scale_factor = scale_factor;
        if let Some(table) = self.table_mut() {
            table.view.set_window(window, scale_factor);
        }
    }

    pub fn desk(&self) -> Option<&Desk> {
        match &self.stage {
            Stage::Editing(desk) => Some(desk),
            _ => None,
        }
    }

    fn desk_mut(&mut self) -> Option<&mut Desk> {
        match &mut self.stage {
            Stage::Editing(desk) => Some(desk),
            _ => None,
        }
    }

    pub fn table(&self) -> Option<&Table> {
        match &self.stage {
            Stage::Home { .. } => None,
            Stage::Choosing(choosing) => Some(&choosing.table),
            Stage::Editing(desk) => Some(&desk.table),
        }
    }

    fn table_mut(&mut self) -> Option<&mut Table> {
        match &mut self.stage {
            Stage::Home { .. } => None,
            Stage::Choosing(choosing) => Some(&mut choosing.table),
            Stage::Editing(desk) => Some(&mut desk.table),
        }
    }

    /// Brings up to date everything that follows from the state.
    /// `follows_hand` is for what the pointer drags: it does not lag behind.
    fn settle(&mut self, follows_hand: bool) -> Task<Message> {
        let look = Look::current(self.window);
        let places = Places::new(self.window, &look);
        if let Stage::Editing(desk) = &mut self.stage {
            let bottom = places.window.height - places.bar.y + 24.0 * places.unit;
            // With the corners of the viewfinder around the picture.
            let around = AROUND * 2.0 * places.unit;
            // The corners go under the name and the size, not through them.
            let top = places.under_header + (AROUND + 4.0) * places.unit;
            let pile = places.pile();
            let corner = if places.shows_pile && !self.photos.is_empty() {
                Size::new(
                    places.window.width - pile.x + around,
                    places.window.height - pile.y,
                )
            } else {
                Size::ZERO
            };
            let view = &mut desk.table.view;
            view.set_margins(top, bottom, corner);
        }
        let wants_keyboard = match &mut self.stage {
            Stage::Home { .. } => false,
            Stage::Choosing(choosing) => {
                choosing.refresh();
                false
            }
            Stage::Editing(desk) => desk.refresh(),
        };

        let (corners, is_held) = self.corners(&places);
        let is_first = self.motion.corners.target() == Rectangle::default();
        if is_first || (is_held && follows_hand) {
            self.motion.corners.jump(corners);
        } else {
            self.motion.corners.go(corners, self.now);
        }
        if let Some(desk) = self.desk() {
            let tool = desk.editor.tool();
            self.motion.disc.go(f32::from(tool as u8), self.now);
        }
        self.inks = self.read_inks(&look, &places);

        let greeted = self.greet();
        if wants_keyboard {
            return Task::batch([greeted, operation::focus(FIELD)]);
        }
        greeted
    }

    /// The bar has no undo, no help and no way out, so the first picture says
    /// where they are. Once.
    fn greet(&mut self) -> Task<Message> {
        let is_calm = self.notice.is_none() && self.leaving.is_none() && self.page.is_none();
        if self.prefs.knows_menu || !is_calm || self.desk().is_none() {
            return Task::none();
        }
        self.prefs.knows_menu = true;
        self.note(|prefs| prefs.knows_menu = true);
        self.say_for(t("menu_exists").to_string(), FIRST_NOTICE)
    }

    /// Where the four corners of the viewfinder go, and whether they are being
    /// dragged.
    fn corners(&self, places: &Places) -> (Rectangle, bool) {
        let around = |part: Rectangle, margin: f32| {
            part.expand(margin * places.unit)
                .intersection(&places.inside)
                .unwrap_or(places.inside)
        };
        let window = Rectangle::with_size(self.window);
        match &self.stage {
            Stage::Home { .. } => (places.inside, false),
            Stage::Choosing(choosing) => {
                let lit = choosing.table.view.frame_to_window(choosing.frame());
                let is_everything = window.shrink(1.0).is_within(&lit);
                let corners = if is_everything {
                    places.inside
                } else {
                    // Whole, even along the edge of the screen.
                    lit.intersection(&window.shrink(2.0)).unwrap_or(lit)
                };
                (corners, choosing.is_dragging())
            }
            Stage::Editing(desk) => {
                let document = desk.editor.document();
                let part = desk.table.view.frame_to_window(document.visible());
                if desk.editor.tool() == Tool::Crop {
                    let crop = part.intersection(&window.shrink(2.0)).unwrap_or(part);
                    (crop, desk.editor.is_busy())
                } else {
                    (around(part, AROUND), false)
                }
            }
        }
    }

    fn read_inks(&self, look: &Look, places: &Places) -> Inks {
        let Some(table) = self.table() else {
            return Inks::plain(look.heading);
        };
        let is_shaded = match &self.stage {
            Stage::Choosing(_) => true,
            Stage::Editing(desk) => desk.editor.tool() == Tool::Crop,
            Stage::Home { .. } => false,
        };
        let letter = look.sz(15.0) * 0.62;
        let ground = look.ground.relative_luminance();
        let ink = |tone: Tone| {
            let is_beside = tone.uneven < 0.002 && (tone.brightness - ground).abs() < 0.002;
            if is_beside {
                look.heading
            } else {
                ink_on(tone.brightness)
            }
        };
        let label = |letters: f32, at_the_right| {
            let tone = table.tone(places.label(letters * letter, at_the_right), look.ground);
            Label {
                ink: ink(tone),
                on_glass: look.strong || is_shaded || tone.uneven > 0.09,
            }
        };
        // Where they are going, not where they pass.
        let corners = crate::ui::viewfinder::Corners {
            around: self.motion.corners.target(),
            ..screens::corners(self, places)
        };
        let corners = corners.lines().map(|[a, b, c]| {
            if is_shaded {
                return Color::WHITE;
            }
            let (x, y) = (a.x.min(c.x), b.y.min(a.y));
            let area = Rectangle::new(Point::new(x, y), Size::new(places.arm, places.arm));
            ink(table.tone(area, look.ground))
        });
        Inks {
            name: label(12.0, false),
            size: label(12.0, true),
            corners,
        }
    }

    /// Says what was done, for a few seconds.
    fn say(&mut self, text: String) -> Task<Message> {
        self.say_for(text, NOTICE)
    }

    fn say_for(&mut self, text: String, time: Duration) -> Task<Message> {
        self.notices += 1;
        let number = self.notices;
        self.notice = Some(Notice {
            text,
            is_problem: false,
            number,
        });
        if cfg!(test) {
            // The tests run every task to its end.
            return Task::none();
        }
        let wait = background::run(move || std::thread::sleep(time));
        Task::perform(wait, move |_| Message::NoticeOver(number))
    }

    /// Says what went wrong, until the user has read it.
    fn warn(&mut self, text: String) -> Task<Message> {
        tracing::warn!("{text}");
        self.notices += 1;
        self.notice = Some(Notice {
            text,
            is_problem: true,
            number: self.notices,
        });
        Task::none()
    }

    /// Changes the preferences and their file; there is no Save button. The
    /// change is made to what the file holds now: another window can have
    /// changed something else. A failure is shown, and the change still
    /// applies until the window closes.
    fn change_preferences(&mut self, change: impl Fn(&mut Prefs)) -> Task<Message> {
        change(&mut self.prefs);
        let Some(path) = &self.prefs_path else {
            return Task::none();
        };
        let mut saved = preferences::load(path).unwrap_or_else(|_| self.prefs.clone());
        change(&mut saved);
        let Err(error) = preferences::save(path, &saved) else {
            return Task::none();
        };
        let kind = trouble::noted("cannot save the preferences", &error);
        self.warn(t_with(
            "preferences_save_failed",
            &[("reason", trouble::plain(kind))],
        ))
    }

    /// Keeps the last tool and ink for the next capture.
    fn save_tool(&mut self) {
        let last = (self.prefs.tool, self.prefs.ink);
        if last != self.saved_tool && self.note(|prefs| (prefs.tool, prefs.ink) = last) {
            self.saved_tool = last;
        }
    }

    /// Writes in the file of the preferences something that nobody asked to
    /// keep, so a file that cannot be read is left alone.
    fn note(&self, change: impl Fn(&mut Prefs)) -> bool {
        let Some(path) = &self.prefs_path else {
            return false;
        };
        let saved = preferences::load(path).and_then(|mut prefs| {
            change(&mut prefs);
            preferences::save(path, &prefs).map_err(|error| error.to_string())
        });
        if let Err(error) = &saved {
            tracing::warn!("not noted in the preferences: {error}");
        }
        saved.is_ok()
    }

    /// The lines that bind the capture keys of this desktop.
    pub fn shortcuts(&self) -> String {
        shortcuts::lines_for(self.desktop, &self.program)
    }

    fn paste(&mut self) -> Task<Message> {
        let number = self.expect_a_picture();
        Task::perform(
            background::run(|| clipboard::paste().map(Arc::new)),
            move |answer| Message::Pasted(number, answer),
        )
    }

    fn open(&mut self, path: PathBuf) -> Task<Message> {
        let number = self.expect_a_picture();
        Task::perform(
            background::run(move || open::file(&path).map(Arc::new)),
            move |answer| Message::Opened(number, answer),
        )
    }

    fn expect_a_picture(&mut self) -> usize {
        self.openings += 1;
        self.opening = Some(Opening {
            number: self.openings,
            given_up: None,
        });
        self.openings
    }

    /// The picture `number` is there, or the reason why it is not.
    fn arrived(&mut self, number: usize, picture: Result<Arc<RgbaImage>, String>) -> Task<Message> {
        let is_awaited = |opening: &mut Opening| opening.number == number;
        let Some(opening) = self.opening.take_if(is_awaited) else {
            return Task::none();
        };
        if self.leaving.is_some() {
            return Task::none();
        }
        // The last picture can have flown away before this one was asked for.
        self.motion.flight.go(0.0, self.now);
        let picture = match picture {
            Ok(picture) => picture,
            Err(problem) => return self.warn(problem),
        };
        // It took some time, in which the user could draw.
        let is_given_up = self
            .desk()
            .zip(opening.given_up)
            .is_some_and(|(desk, work)| desk.editor.document().is_same_work(&work));
        if is_given_up {
            self.go(After::Show(picture))
        } else {
            self.leave(After::Show(picture))
        }
    }

    pub fn is_moving(&self) -> bool {
        let motion = &self.motion;
        self.opening.is_some() && colony_ui::effects_enabled()
            || motion.corners.is_moving(self.now)
            || [
                &motion.disc,
                &motion.bar,
                &motion.rest,
                &motion.flight,
                &motion.landing,
            ]
            .iter()
            .any(|glide| glide.is_moving(self.now))
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let frames = if self.is_moving() {
            window::frames().map(Message::Frame)
        } else {
            Subscription::none()
        };
        Subscription::batch([event::listen_with(listen), frames])
    }

    /// The iced theme built from the active palette, so the widgets colony-ui
    /// does not draw (scrollbars, the drop-down list) match the rest.
    pub fn theme(&self) -> Theme {
        let palette = active_palette();
        Theme::custom(
            "Colony",
            iced::theme::Palette {
                background: palette.bg_primary,
                text: palette.text_primary,
                primary: effective_accent(),
                success: palette.success,
                warning: palette.warning,
                danger: palette.error,
            },
        )
    }

    pub fn view(&self) -> Element<'_, Message> {
        screens::view(self)
    }
}

impl Inks {
    fn plain(ink: Color) -> Self {
        let label = Label {
            ink,
            on_glass: false,
        };
        Self {
            name: label,
            size: label,
            corners: [ink; 4],
        }
    }
}

/// White as long as it can be seen on something this bright.
fn ink_on(brightness: f32) -> Color {
    if 1.05 / (brightness + 0.05) >= 2.6 {
        Color::WHITE
    } else {
        Color::from_rgb8(20, 24, 22)
    }
}

/// What the whole window listens to: its own events, and the keys that no
/// field and no button took.
fn listen(event: Event, status: event::Status, id: window::Id) -> Option<Message> {
    match event {
        Event::Window(event) => match event {
            window::Event::Opened { size, .. } => Some(Message::Opening(id, size)),
            window::Event::Resized(size) => Some(Message::Resized(size)),
            window::Event::Rescaled(scale) => Some(Message::Rescaled(scale)),
            window::Event::CloseRequested => Some(Message::Act(keys::Action::Close)),
            window::Event::FileDropped(path) => Some(Message::OpenPhoto(path)),
            // The key can be released while another window has the keyboard.
            window::Event::Unfocused => Some(Message::KeyUp),
            _ => None,
        },
        Event::Keyboard(keyboard::Event::KeyReleased { .. }) => Some(Message::KeyUp),
        Event::Keyboard(event) if status == event::Status::Ignored => {
            keys::Press::read(&event).map(Message::Key)
        }
        _ => None,
    }
}

pub use dialogs::short;
pub use keys::Action;
