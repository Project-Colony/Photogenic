//! The window: its state, and what each message does. How it is drawn is in
//! `src/screens/`.

mod acting;
pub mod album;
pub mod as_photo;
pub mod choosing;
pub mod desk;
mod dialogs;
mod keys;
pub mod leftover;
mod opening;
pub mod photos;
#[cfg(test)]
mod pictures;
mod pinning;
mod recovery;
mod scrolled;
#[cfg(test)]
pub mod tests;

use crate::capture_lock::CaptureLock;
use crate::cli::{Request, What};
use crate::engine::album::{Album, is_among};
use crate::engine::background;
use crate::engine::bin::{BinError, Binned};
use crate::engine::capture::{self, CaptureError};
use crate::engine::clipboard::{self, CopyError, PasteError};
use crate::engine::document::Document;
use crate::engine::document::object::{Colour, Ink, Thickness};
use crate::engine::document::variants::{Variant, Variants};
use crate::engine::editor::Tool;
use crate::engine::finish::Finished;
use crate::engine::last_frame;
use crate::engine::negative::Drawer;
use crate::engine::open::{self, OpenError};
use crate::engine::photos::Photo as File;
use crate::engine::span::{Origin, Taken};
use crate::engine::unfinished;
use crate::i18n::{self, t, t_with};
use crate::layer::Seen;
use crate::on_screen;
use crate::preferences::{self, Captures, Language, Prefs};
use crate::report::{Done, Outcome};
use crate::screens::places::Places;
use crate::shortcuts::{self, Desktop};
use crate::ui::contact::Pick;
use crate::ui::ear::Ear;
use crate::ui::look::Look;
use crate::ui::motion::Glide;
use crate::ui::viewfinder::Pointed;
use crate::veil::Veil;
use crate::{Start, screens, trace, trouble};
use choosing::Choosing;
use colony_ui::preferences::Change;
use colony_ui::theme::{active_palette, effective_accent};
use desk::{Desk, Table, Tone};
use iced::advanced::image::Handle;
use iced::futures::channel::mpsc::UnboundedReceiver;
use iced::keyboard::key::Named;
use iced::keyboard::{Key, Modifiers};
use iced::time::{Duration, Instant};
use iced::widget::{operation, text_editor};
use iced::{Color, Element, Event, Point, Rectangle, Size, Task, Theme, Vector, keyboard};
use iced::{event, window};
use image::RgbaImage;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

/// The field over the picture.
pub const FIELD: &str = "text";
/// The field for the size of a region.
pub const SIZE: &str = "size";
/// The scrolled part of Preferences.
pub const PAGE: &str = "page";

/// How long a message that asks for nothing stays.
const NOTICE: Duration = Duration::from_secs(4);
/// The same for one that has to be read.
const LONG_NOTICE: Duration = Duration::from_secs(12);
const QUICK: Duration = Duration::from_millis(160);
const FLIGHT: Duration = Duration::from_millis(280);
/// From the picture to the corners of the viewfinder.
const AROUND: f32 = 14.0;
/// The time between two pictures of a usual screen.
const PACE: Duration = Duration::from_millis(16);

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
    /// What the program answers once the window has closed.
    outcome: Outcome,

    pub window: Size,
    scale_factor: f32,
    /// The window covers the screen, or will again once a dialog is closed.
    is_full: bool,
    /// The one window. It is another one after a choice on another screen.
    id: Option<window::Id>,
    /// It is asked for and not there yet.
    is_awaited: bool,
    /// The window before it, on its way out, with the screen that it shows.
    left: Option<(window::Id, Table)>,
    pub now: Instant,
    /// When everything that follows from the state was last brought up to date, and
    /// whether something has waited since then.
    settled: Instant,
    is_behind: bool,
    #[cfg(test)]
    pub settles: usize,

    /// The pointer of the keyboard over the picture, in its pixels.
    pub cross: Option<Point>,
    /// How many times in a row an arrow key was pressed.
    steps: u32,
    /// What the wheel has turned that is not a whole notch yet: a touchpad
    /// sends small parts of one.
    turned: f32,
    /// The bar is at the top: at the bottom, it would hide the edge of the crop.
    bar_on_top: bool,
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
    saved_tool: (Tool, Ink, Variants),
    /// Held until something is chosen, so that a second press on the capture
    /// key does not capture this window.
    lock: Option<CaptureLock>,
    /// The capture that this window was opened for.
    request: Option<Request>,
    /// It could not end without the editor, which goes on with the picture.
    has_failed: bool,
    /// What was copied, saved or sent of this picture so far.
    done: Done,
    /// Where the picture on the table comes from.
    origin: Origin,
    /// Where the frame of the last capture is kept. `None` in the tests.
    pub last_frame: Option<PathBuf>,
    /// There is one, so R has something to do.
    pub has_last_frame: bool,
    /// The frozen screens around the window, and over it until it is there.
    veil: Option<Veil>,
    /// The keys that are held, for what happens outside of the window.
    modifiers: Modifiers,
    /// When the window drew its first picture.
    drawn: Option<Instant>,
    /// The file that was saved, and what was on the picture then.
    saved: Option<(Arc<Document>, PathBuf)>,
    /// All the files and copies made of this picture, and the file it was
    /// opened from.
    earlier: Vec<leftover::Earlier>,
    /// The user knows that one of them shows what a mask hides now.
    has_answered: bool,
    /// The ones that go to the bin with the end of the work.
    to_bin: Vec<PathBuf>,

    pub table_of_photos: album::Table,
    /// The picture comes from the table: Escape goes back to it.
    came_from_table: bool,
    /// What went to the bin from here, the last photos at the end.
    binned: Vec<Vec<Binned>>,
    /// What can still be changed in finished photos. `None` in the tests, and on
    /// a system without a folder for it.
    pub drawer: Option<Drawer>,
    /// How many photos that is, and their bytes, for Preferences.
    pub drawer_size: Option<(usize, u64)>,
    /// Where the work in progress is written. `None` keeps it nowhere.
    pub session_folder: Option<PathBuf>,
    recovery: recovery::Recovery,
    /// The white frame that is about to be sent.
    pub framed: Option<as_photo::Framed>,
}

/// What the window gets from the program that opens it.
#[derive(Default)]
pub struct Session {
    pub request: Option<Request>,
    pub lock: Option<CaptureLock>,
    pub outcome: Outcome,
    pub veil: Option<(Veil, UnboundedReceiver<Seen>)>,
    /// The size of the screen, when the window has to lie over it without
    /// asking for all of it: a game would lose it.
    pub over: Option<Size>,
    /// The window covers its screen.
    pub covers: bool,
}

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
    /// From 0 at the bottom of the window to 1 at its top.
    pub bar_place: Glide<f32>,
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
    /// What can still be changed in the photos is about to be erased.
    pub asks_to_erase: bool,
}

impl Page {
    /// With the language in sight: it is alone in its category.
    fn open(category: usize) -> Self {
        Self {
            category,
            expanded: HashSet::from([screens::preferences::LANGUAGE_SECTION.to_string()]),
            asks_to_erase: false,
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
    /// The variants of the tool in use.
    Variants,
    /// The other ways to end.
    Endings,
    /// What a click with the other button on the picture offers, there.
    Menu(Point),
    /// There is work that is neither copied nor saved.
    Question(After),
    /// An earlier photo shows what a mask hides now.
    Leftover(Arc<leftover::Leftover>),
    /// These photos are about to go to the bin.
    Bin(Arc<album::ToBin>),
    /// The picture in a white frame, with a line to type.
    Photo,
}

#[derive(Clone)]
pub enum After {
    Stay,
    Close,
    /// Back to the table of the photos.
    Table,
    Open(PathBuf),
    Show(Arc<opening::Shown>),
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
    /// The picture is saved, then its file is copied.
    CopyFile,
    Save,
    SaveAs(PathBuf),
    /// As [`Way::Done`], and in a white frame with this line: that one is what
    /// is copied.
    Photo(String),
    /// Everything is already kept. Only the earlier files go.
    Tidy,
}

#[derive(Clone)]
pub enum Message {
    /// Everything that a key and a button do alike.
    Act(keys::Action),
    Key(keys::Press),
    /// A key was released: H no longer hides, and a run of arrows has ended.
    /// `None` when the window has lost the keyboard: they all are.
    KeyUp(Option<keyboard::Key>),
    Modifiers(Modifiers),
    Pointed(Pointed),
    /// The small view was pressed at this place of the picture, from 0 to 1.
    LookAt(Point),
    /// Something happened on one of the other screens.
    Seen(Seen),
    /// Enough time has passed since the button was released at this moment to
    /// know who released it.
    StrokeOver(Instant),
    /// A press on a tool of the bar.
    Tool(Tool),
    Variant(Variant),
    /// One more, or one less, for the number of a badge or the size of a copy.
    Amount(bool),
    Colour(Colour),
    Thickness(Thickness),
    /// The wheel over the colours.
    Wheel(f32),
    Sheet(Sheet),
    CloseSheet,
    Typed(text_editor::Action),
    /// Opens the field for the size of a region.
    OpenSize,
    TypeSize(String),
    AcceptSize,
    /// Escape, in a field that keeps this key for itself.
    LeaveField,

    Finish(Way, After),
    Finished(Arc<Document>, Option<Finished>),
    Discard(After),

    OpenPhoto(PathBuf),
    Browsed(Option<PathBuf>),
    SaveAs(Option<PathBuf>),
    Opened(usize, Option<Result<Arc<opening::Shown>, String>>),
    Piped(usize, Option<Result<Arc<RgbaImage>, OpenError>>),
    Pasted(usize, Option<Result<Arc<RgbaImage>, PasteError>>),
    Photos(Option<Vec<photos::Photo>>, bool),
    /// The picture of a window alone, and whether it stays transparent.
    Alone(
        Option<Result<Arc<RgbaImage>, CaptureError>>,
        Origin,
        f32,
        bool,
    ),
    /// The page was scrolled to its end, or given up.
    Scrolled(scrolled::Strip, scrolled::Answer),
    /// What becomes of an earlier photo: to the bin, or not.
    AnswerLeftover(bool),
    /// The line under the white frame.
    TypeCaption(String),
    /// The white frame is drawn, without its line.
    Framed(Option<Handle>),

    OpenTable,
    TableRead(Option<Arc<Album>>, Vec<Option<SystemTime>>),
    /// What the folders look like from outside.
    Glanced(usize, Vec<Option<SystemTime>>),
    /// How far, and the height that can be seen.
    TableScrolled(f32, f32),
    Developed(File, f32, Option<photos::Developed>),
    Pick(usize, Pick),
    LetGo,
    TypeSearch(String),
    PhotosCopied(Result<(), String>, String),
    PutInBin,
    Binned(Vec<Result<Binned, BinError>>),
    PutBack(Vec<Result<PathBuf, BinError>>),
    /// With its middle there in the window.
    KeepOnScreen(PathBuf, Option<Point>),
    /// How many photos that was for.
    Kept(on_screen::Answer, usize),

    /// The hand has been still for a moment.
    KeepWork,
    WorkKept(Arc<Document>, bool),

    /// Something without a picture was copied, or not.
    Copied(Option<Result<(), CopyError>>, String),

    TogglePreferences,
    /// Opens Preferences on the capture keys.
    ShowKeys,
    Category(usize),
    ToggleSection(&'static str),
    Preference(Change),
    Language(Language),
    Captures(Captures),
    Edges(bool),
    /// Whether a line shows where a band was cut out.
    Tears(bool),
    PickFolder,
    FolderPicked(Option<PathBuf>),
    AddFolder,
    FolderAdded(Option<PathBuf>),
    /// Whether it is on the table already, by another of its names.
    FolderKnown(PathBuf, bool),
    /// True for the question, false to keep everything.
    AskToErase(bool),
    EraseNegatives,
    Erased(Option<(usize, u64)>),
    DrawerSize(Option<(usize, u64)>),
    ShowFolder,
    CopyShortcuts(String),
    Welcomed,

    DismissNotice,
    NoticeOver(usize),
    /// A picture of this window is about to be drawn.
    Frame(window::Id, Instant),
    Resized(window::Id, Size),
    Rescaled(window::Id, f32),
    Opening(window::Id, Size),
}

impl Message {
    /// Something that follows the hand can come a thousand times a second. The window
    /// is only brought up to date before its next picture.
    fn can_wait(&self) -> bool {
        matches!(
            self,
            Self::Pointed(Pointed::Moved(..) | Pointed::Panned(_) | Pointed::Scrolled(..))
                | Self::LookAt(_)
                | Self::TableScrolled(..)
                | Self::Typed(text_editor::Action::Drag(_))
        )
    }
}

impl App {
    /// The state at launch, with the saved preferences in effect before the
    /// first frame is drawn.
    pub fn boot(start: Start, session: Session) -> (Self, Task<Message>) {
        let settings = crate::window_settings(session.covers, session.over);
        let (id, opened) = window::open(settings);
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
        app.id = Some(id);
        app.last_frame = last_frame::file_path();
        app.drawer = Drawer::usual();
        app.session_folder = unfinished::folder();
        app.request = session.request;
        app.lock = session.lock;
        app.outcome = session.outcome;
        let (veil, seen) = session.veil.unzip();
        app.veil = veil;
        let seen = seen.map_or_else(Task::none, |seen| Task::run(seen, Message::Seen));
        let notice = error.map_or_else(Task::none, |error| {
            tracing::warn!("cannot read the preferences: {error}");
            app.warn(t("preferences_load_failed").to_string())
        });
        if matches!(start, Start::Home | Start::Failed(_)) {
            app.cannot_capture = capture::why_not();
        }
        let begun = app.begin(start);
        app.is_full &= session.over.is_none();
        app.tidy_drawer();
        let photos = app.load_photos(false);
        let settled = app.settle(true);
        trace::mark("the window is asked for");
        (
            app,
            Task::batch([opened.discard(), notice, begun, photos, settled, seen]),
        )
    }

    pub fn new(prefs: Prefs) -> Self {
        let window = crate::ui::look::DRAWN_FOR;
        let now = Instant::now();
        let saved_tool = (prefs.tool, prefs.ink, prefs.variants);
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
            outcome: Outcome::default(),
            window,
            scale_factor: 1.0,
            is_full: false,
            id: None,
            is_awaited: true,
            left: None,
            now,
            settled: now,
            is_behind: false,
            #[cfg(test)]
            settles: 0,
            cross: None,
            steps: 0,
            turned: 0.0,
            bar_on_top: false,
            is_bare: false,
            motion: Motion {
                corners: Glide::new(Rectangle::default(), QUICK),
                disc: Glide::new(f32::from(saved_tool.0 as u8), QUICK),
                bar: Glide::new(1.0, QUICK),
                bar_place: Glide::new(0.0, QUICK),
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
            request: None,
            has_failed: false,
            done: Done::default(),
            origin: Origin::default(),
            last_frame: None,
            has_last_frame: false,
            veil: None,
            modifiers: Modifiers::empty(),
            drawn: None,
            saved: None,
            earlier: Vec::new(),
            has_answered: false,
            to_bin: Vec::new(),
            table_of_photos: album::Table::default(),
            came_from_table: false,
            binned: Vec::new(),
            drawer: None,
            drawer_size: None,
            session_folder: None,
            recovery: recovery::Recovery::default(),
            framed: None,
        }
    }

    /// The first time, on a desktop that can be captured.
    pub fn is_welcoming(&self) -> bool {
        let has_problem = matches!(&self.stage, Stage::Home { problem: Some(_) });
        !self.prefs.welcomed && self.cannot_capture.is_none() && !has_problem
    }

    /// Whether the program starts on the table: nobody has asked not to show it.
    /// Without a photo to lay on it, the first screen comes back.
    fn lays_the_table(&self) -> bool {
        self.prefs.captures.show_last && !self.is_welcoming()
    }

    /// What is too old goes, away from the window.
    fn tidy_drawer(&self) {
        if let Some(drawer) = self.drawer.clone() {
            std::thread::spawn(move || drawer.tidy(SystemTime::now()));
        }
    }

    fn begin(&mut self, start: Start) -> Task<Message> {
        match start {
            // The first time, how to start comes before the photos.
            Start::Home if self.lays_the_table() => self.open_table(),
            Start::Home => Task::none(),
            Start::File(path) => self.open(path),
            Start::StandardInput => {
                let number = self.expect_a_picture();
                Task::perform(
                    background::run(|| open::standard_input().map(Arc::new)),
                    move |answer| Message::Piped(number, answer),
                )
            }
            // This one opens an ordinary window.
            Start::Failed(problem) => {
                tracing::warn!("no capture: {problem:?}");
                self.lock = None;
                self.stage = Stage::Home {
                    problem: Some(problem.message()),
                };
                Task::none()
            }
            Start::Choice(capture, why) => {
                self.is_full = true;
                self.has_last_frame = self.last_frame.as_deref().is_some_and(Path::is_file);
                // The window is not there yet: the screen knows its scale.
                self.scale_factor = capture.screens[0].scale;
                let mut choosing = Choosing::new(capture, self.window, self.scale_factor);
                let what = self.request.as_ref().map(|request| request.what);
                choosing.scrolls = what == Some(What::Scroll);
                self.stage = Stage::Choosing(Box::new(choosing));
                why.map_or_else(Task::none, |why| self.warn(why))
            }
            Start::Taken(taken) => {
                self.is_full = true;
                self.scale_factor = taken.document.scale();
                self.show_taken(*taken);
                Task::none()
            }
        }
    }

    fn show_taken(&mut self, taken: Taken) {
        self.show(taken.document);
        self.origin = taken.origin;
    }

    /// Puts `document` on the table.
    fn show(&mut self, document: Document) {
        let table = Table::new(self.window, self.scale_factor, document.visible());
        self.show_on(document, table);
    }

    fn show_on(&mut self, document: Document, table: Table) {
        let desk = Desk::new(document, &self.prefs, table);
        self.stage = Stage::Editing(Box::new(desk));
        // Nothing left to choose: the capture keys work again.
        self.lock = None;
        self.end_work();
        self.origin = Origin::default();
        self.saved = None;
        self.earlier.clear();
        self.has_answered = false;
        self.table_of_photos.is_open = false;
        self.done = Done::default();
        (self.cross, self.sheet) = (None, None);
        self.motion.flight.jump(0.0);
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        if let Message::Frame(id, now) = message {
            self.now = self.now.max(now);
            let settled = self.catch_up();
            // The one that is on its way out says nothing of the one that comes.
            let is_own = self.is_own(id);
            let uncovered = is_own.then(|| self.uncover());
            return Task::batch([settled].into_iter().chain(uncovered));
        }
        self.now = self.now.max(Instant::now());
        if message.can_wait() {
            self.is_behind = true;
            return self.receive(message);
        }
        if let Message::Seen(seen) = message {
            // The next move is there already: this one is not worth a picture, unless
            // there has been none for a while.
            let has_more = self.veil.as_ref().is_some_and(Veil::has_more);
            let is_recent = self.now.duration_since(self.settled) < PACE;
            if has_more && is_recent && matches!(seen, Seen::Moved(..)) {
                self.is_behind = true;
                return self.receive(message);
            }
        }
        let caught_up = self.catch_up();
        let follows_hand = matches!(
            message,
            Message::Pointed(_) | Message::Seen(_) | Message::Resized(..)
        );
        let done = self.receive(message);
        let settled = self.settle(follows_hand);
        Task::batch([caught_up, done, settled])
    }

    /// Does what could wait.
    fn catch_up(&mut self) -> Task<Message> {
        if self.is_behind {
            self.settle(true)
        } else {
            Task::none()
        }
    }

    fn receive(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Act(action) => return self.act(action),
            Message::Key(press) => {
                if let Some(digit) = keys::typed_digit(&press)
                    && self.sheet.is_none()
                    && let Stage::Choosing(choosing) = &mut self.stage
                {
                    choosing.type_size(&digit.to_string());
                    return self.focus_size();
                }
                let is_typing = self
                    .desk()
                    .is_some_and(|desk| desk.editor.typing().is_some());
                if self.is_at_table()
                    && self.sheet.is_none()
                    && let Some(letters) = keys::typed(&press)
                {
                    // On a chosen photo, these two do something.
                    let is_for_a_photo = ["c", "p"].contains(&&*letters)
                        && self.table_of_photos.search.is_none()
                        && !self.table_of_photos.picked().is_empty();
                    if !is_for_a_photo {
                        return self.start_search(&letters);
                    }
                }
                self.steps = if press.is_repeated { self.steps + 1 } else { 0 };
                if let Some(action) = keys::action(&press, is_typing) {
                    return self.act(action);
                }
            }
            Message::KeyUp(key) => {
                self.is_bare = false;
                self.steps = 0;
                let is_space = key.is_none_or(|key| key == Key::Named(Named::Space));
                if let Stage::Choosing(choosing) = &mut self.stage
                    && is_space
                {
                    choosing.put_down();
                }
            }
            Message::Modifiers(modifiers) => self.modifiers = modifiers,
            Message::Seen(seen) => return self.see(seen),
            Message::StrokeOver(at) => return self.end_stroke(at),
            Message::Pointed(pointed) => return self.point(pointed),
            Message::LookAt(place) => {
                if let Some(desk) = self.desk_mut() {
                    let area = desk.area().to_rectangle();
                    let across = Vector::new(area.width * place.x, area.height * place.y);
                    desk.table.view.look_at(area.position() + across);
                }
            }
            Message::Tool(tool) => {
                if matches!(self.sheet, Some(Sheet::Variants)) && self.is_tool_in_use(tool) {
                    self.sheet = None;
                    return self.keep_typing();
                }
                return self.act(Action::Tool(tool));
            }
            Message::Variant(variant) => {
                self.sheet = None;
                if let Some(desk) = self.desk_mut() {
                    desk.editor.set_variant(variant);
                    self.keep_variants();
                }
                return Task::batch([self.keep_typing(), self.explain_the_cut()]);
            }
            Message::Amount(more) => {
                if let Some(desk) = self.desk_mut() {
                    desk.editor.step_amount(more);
                }
            }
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
            Message::Wheel(lines) => {
                if let Some(more) = self.notch(lines) {
                    self.thicker(more);
                }
            }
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

            Message::OpenSize => {
                if let Stage::Choosing(choosing) = &mut self.stage {
                    choosing.open_field();
                    return Task::batch([operation::focus(SIZE), operation::select_all(SIZE)]);
                }
            }
            Message::TypeSize(text) => {
                if let Stage::Choosing(choosing) = &mut self.stage {
                    choosing.type_size(&text);
                }
            }
            Message::AcceptSize => {
                if let Stage::Choosing(choosing) = &mut self.stage {
                    choosing.accept_field();
                }
            }
            Message::LeaveField => {
                if matches!(self.sheet, Some(Sheet::Photo)) {
                    self.sheet = None;
                }
                self.table_of_photos.search = None;
                if let Stage::Choosing(choosing) = &mut self.stage {
                    choosing.field = None;
                }
            }

            Message::Finish(way, after) => return self.end(way, after),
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
                let answer = answer.unwrap_or_else(|| Err(OpenError::Damaged.message()));
                return self.arrived(number, answer);
            }
            Message::Piped(number, answer) => {
                let answer = answer.unwrap_or(Err(OpenError::Damaged));
                return self.arrived(number, plain(answer, |problem| problem.message()));
            }
            Message::Pasted(number, answer) => {
                let answer = answer.unwrap_or(Err(PasteError::Open(OpenError::Damaged)));
                return self.arrived(number, plain(answer, |problem| problem.message()));
            }
            Message::AnswerLeftover(to_bin) => {
                if let Some(Sheet::Leftover(leftover)) = self.sheet.clone() {
                    return self.answer_leftover(&leftover, to_bin);
                }
            }
            Message::TypeCaption(words) => self.type_caption(words),
            Message::Framed(frame) => self.frame_drawn(frame),

            Message::OpenTable => return self.open_table(),
            Message::TableRead(album, stamps) => return self.table_read(album, stamps),
            Message::Glanced(number, stamps) => return self.glanced(number, &stamps),
            Message::TableScrolled(scroll, sight) => {
                let table = &mut self.table_of_photos;
                (table.scroll, table.sight) = (scroll, sight);
            }
            Message::Developed(photo, unit, developed) => self.developed(photo, unit, developed),
            Message::Pick(photo, pick) => return self.pick(photo, pick),
            Message::LetGo => return self.act(Action::LetGo),
            Message::TypeSearch(text) => return self.type_search(text),
            Message::PhotosCopied(answer, said) => {
                return match answer {
                    Ok(()) => self.say(said),
                    Err(problem) => self.warn(problem),
                };
            }
            Message::PutInBin => {
                if let Some(Sheet::Bin(paths)) = self.sheet.clone() {
                    return self.put_in_bin(paths);
                }
            }
            Message::Binned(moved) => return self.are_binned(moved),
            Message::PutBack(back) => return self.are_back(back),
            Message::KeepOnScreen(path, at) => return self.keep_on_screen(path, at),
            Message::Kept(answer, count) => return self.is_kept(answer, count),
            Message::KeepWork => return self.keep_work(),
            Message::WorkKept(written, is_there) => self.work_kept(written, is_there),
            Message::Photos(photos, is_new) => {
                if let Some(photos) = photos {
                    self.photos = photos;
                    if is_new {
                        self.motion.landing.jump(0.0);
                        self.motion.landing.go(1.0, self.now);
                    }
                }
            }

            Message::Alone(answer, origin, scale, is_transparent) => {
                return self.show_alone(answer, origin, scale, is_transparent);
            }
            Message::Scrolled(strip, answer) => return self.scrolled(strip, answer),
            Message::Copied(answer, said) => {
                let failed = || Err(CopyError::Failed("no answer".to_string()));
                return match answer.unwrap_or_else(failed) {
                    Ok(()) => self.say(said),
                    Err(problem) => self.warn(problem.message()),
                };
            }

            Message::TogglePreferences => {
                self.sheet = None;
                self.has_copied_lines = false;
                self.page = match self.page {
                    Some(_) => None,
                    None => Some(Page::open(0)),
                };
                if self.page.is_none() {
                    // The folders can be other ones.
                    return Task::batch([self.load_photos(false), self.read_table()]);
                }
                return self.measure_drawer();
            }
            Message::ShowKeys => {
                self.sheet = None;
                self.has_copied_lines = false;
                self.page = Some(Page::open(screens::preferences::KEYS_CATEGORY));
            }
            Message::Category(category) => {
                if let Some(page) = &mut self.page {
                    page.category = category;
                    page.asks_to_erase = false;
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
            Message::Edges(has_edges) => {
                if let Some(desk) = self.desk_mut() {
                    desk.editor.set_edges(has_edges);
                }
                return self.change_preferences(|prefs| prefs.edges = has_edges);
            }
            Message::Tears(has_tears) => {
                if let Some(desk) = self.desk_mut() {
                    desk.editor.set_tears(has_tears);
                }
                return self.change_preferences(|prefs| prefs.tears = has_tears);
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
            Message::AddFolder => return self.add_folder(),
            Message::FolderAdded(folder) => {
                let back = self.after_dialog();
                let Some(folder) = folder else {
                    return back;
                };
                let known = self.prefs.captures.folders();
                let work = {
                    let folder = folder.clone();
                    move || is_among(&folder, &known)
                };
                let asked = Task::perform(background::run(work), move |is_known| {
                    Message::FolderKnown(folder.clone(), is_known.unwrap_or_default())
                });
                return Task::batch([back, asked]);
            }
            Message::FolderKnown(folder, is_known) => {
                if is_known {
                    let path = dialogs::short(&folder);
                    return self.say(t_with("others_known", &[("path", &path)]));
                }
                return self.change_preferences(|prefs| {
                    prefs.captures.others.push(folder.clone());
                });
            }
            Message::AskToErase(asks) => {
                if let Some(page) = &mut self.page {
                    page.asks_to_erase = asks;
                }
            }
            Message::Erased(size) => return self.are_erased(size),
            Message::EraseNegatives => return self.erase_negatives(),
            Message::DrawerSize(size) => self.drawer_size = size,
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
            Message::Frame(..) => {}
            Message::Resized(id, size) if self.is_own(id) => {
                self.resize(size, self.scale_factor);
            }
            Message::Rescaled(id, scale) if self.is_own(id) => self.resize(self.window, scale),
            Message::Opening(id, size) if self.is_own(id) => {
                self.id = Some(id);
                self.is_awaited = false;
                self.resize(size, self.scale_factor);
                return window::scale_factor(id).map(move |scale| Message::Rescaled(id, scale));
            }
            // Of the window that has just been left.
            Message::Resized(..) | Message::Rescaled(..) | Message::Opening(..) => {}
        }
        Task::none()
    }

    fn is_own(&self, id: window::Id) -> bool {
        self.id.is_none_or(|own| own == id)
    }

    /// Goes on in a new window on another screen. The desktop opens it where
    /// the pointer is, and gives it the keyboard: here, the keys would go to
    /// whatever is under the pointer over there.
    fn go_to(
        &mut self,
        size: Size,
        scale_factor: f32,
        is_taken: bool,
        table: Table,
    ) -> Task<Message> {
        let over = is_taken.then_some(size);
        let (id, opened) = window::open(crate::window_settings(true, over));
        // The first one stays until the other is there: without any window, the
        // desktop would take the keyboard back to where it was.
        self.left = self.id.replace(id).map(|old| (old, table));
        (self.is_awaited, self.drawn) = (true, None);
        self.is_full = over.is_none();
        self.resize(size, scale_factor);
        opened.discard()
    }

    fn resize(&mut self, window: Size, scale_factor: f32) {
        self.window = window;
        self.scale_factor = scale_factor;
        if let Some(table) = self.table_mut() {
            table.view.set_window(window, scale_factor);
        }
        if self.drawn.is_none() && self.desk().is_some() {
            // Only now is it known how much of a long picture can be read.
            self.start_readable();
        }
    }

    fn focus_size(&self) -> Task<Message> {
        Task::batch([operation::focus(SIZE), operation::move_cursor_to_end(SIZE)])
    }

    /// The window has drawn itself: what stood for it goes.
    fn uncover(&mut self) -> Task<Message> {
        if self.is_awaited {
            return Task::none();
        }
        if self.drawn.is_none() {
            self.drawn = Some(self.now);
            trace::mark("the window has drawn itself");
        }
        let is_held = matches!(&self.stage, Stage::Choosing(choosing) if choosing.is_held());
        if let Some(veil) = &mut self.veil {
            veil.uncover(self.now, is_held);
            if !veil.is_over_the_window() && !matches!(self.stage, Stage::Choosing(_)) {
                self.veil = None;
            }
        }
        let is_covered = self.veil.as_ref().is_some_and(Veil::is_over_the_window);
        match self.left.take_if(|_| !is_covered) {
            Some((old, _)) => window::close(old),
            None => Task::none(),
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
        (self.settled, self.is_behind) = (self.now, false);
        #[cfg(test)]
        {
            self.settles += 1;
        }
        let look = Look::current(self.window);
        let places = Places::new(self.window, &look);
        self.leave_room(&places);
        let wants_keyboard = match &mut self.stage {
            Stage::Home { .. } => false,
            Stage::Choosing(choosing) => {
                choosing.refresh();
                choosing.refresh_loupe(&look, self.scale_factor);
                if let Some(veil) = &mut self.veil {
                    veil.follow(choosing);
                }
                false
            }
            Stage::Editing(desk) => {
                let wants_keyboard = desk.refresh();
                let had_small = desk.small.is_some();
                desk.refresh_small(&places);
                if desk.small.is_some() != had_small {
                    // The picture goes beside it, if it can.
                    self.leave_room(&places);
                    self.desk_mut().map(Desk::refresh);
                }
                wants_keyboard
            }
        };
        self.place_bar(&places);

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
        let photos = self.settle_table(&look);
        let work = self.settle_work();
        let focus = if wants_keyboard {
            operation::focus(FIELD)
        } else {
            Task::none()
        };
        Task::batch([greeted, photos, work, focus])
    }

    /// Keeps a picture that is small enough clear of what lies over it.
    pub(super) fn leave_room(&mut self, places: &Places) {
        let has_photos = !self.photos.is_empty();
        let Stage::Editing(desk) = &mut self.stage else {
            return;
        };
        let bottom = places.window.height - places.bar.y + 24.0 * places.unit;
        // With the corners of the viewfinder around the picture.
        let around = AROUND * 2.0 * places.unit;
        // The corners go under the name and the size, not through them.
        let top = places.under_header + (AROUND + 4.0) * places.unit;
        let photos = (places.shows_pile && has_photos).then(|| places.pile());
        let small = desk.small.map(|small| small.paper);
        let corner = small.or(photos).map_or(Size::ZERO, |corner| {
            Size::new(
                places.window.width - corner.x + around,
                places.window.height - corner.y,
            )
        });
        desk.table.view.set_margins(top, bottom, corner);
    }

    /// The bar goes to the top while it would hide the lower edge of the crop,
    /// unless the upper edge would be under it there. It does not move during a
    /// gesture.
    fn place_bar(&mut self, places: &Places) {
        let on_top = match &self.stage {
            Stage::Editing(desk) if desk.editor.is_cropping() => {
                if desk.editor.is_busy() {
                    return;
                }
                let crop = desk
                    .table
                    .view
                    .frame_to_window(desk.editor.document().visible());
                let edge =
                    |y: f32| Rectangle::new(Point::new(crop.x, y), Size::new(crop.width, 1.0));
                let hides = |bar: Rectangle, y: f32| bar.expand(12.0).intersects(&edge(y));
                hides(places.bar, crop.y + crop.height)
                    && !hides(places.with_bar_on_top().bar, crop.y)
            }
            _ => false,
        };
        self.bar_on_top = on_top;
        let place = if on_top { 1.0 } else { 0.0 };
        self.motion.bar_place.go(place, self.now);
    }

    /// Where everything stands now.
    pub fn places(&self, look: &Look) -> Places {
        let places = Places::new(self.window, look);
        if self.bar_on_top {
            places.with_bar_on_top()
        } else {
            places
        }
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
        self.say_for(t("menu_exists").to_string(), LONG_NOTICE)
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
                let lit = choosing.lit();
                let is_everything = window.shrink(1.0).is_within(&lit);
                let corners = if is_everything {
                    places.inside
                } else {
                    clear_of_the_edge(lit, self.window)
                };
                (corners, choosing.is_drawing())
            }
            Stage::Editing(desk) => {
                let document = desk.editor.document();
                let part = desk.table.view.frame_to_window(document.visible());
                if desk.editor.is_cropping() {
                    let crop = part.intersection(&window.shrink(2.0)).unwrap_or(part);
                    (crop, desk.editor.is_busy())
                } else {
                    // A band closes under the hand: they stay on the picture.
                    let corners = places.clear_of_the_labels(around(part, AROUND));
                    (corners, desk.editor.is_closing())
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
            Stage::Editing(desk) => desk.editor.is_cropping(),
            Stage::Home { .. } => false,
        };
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
            let tone = table.tone(
                places.label(letters * places.letter, at_the_right),
                look.ground,
            );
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
        let last = (self.prefs.tool, self.prefs.ink, self.prefs.variants);
        let keep = |prefs: &mut Prefs| (prefs.tool, prefs.ink, prefs.variants) = last;
        if last != self.saved_tool && self.note(keep) {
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

    fn expect_a_picture(&mut self) -> usize {
        self.openings += 1;
        self.opening = Some(Opening {
            number: self.openings,
            given_up: None,
        });
        self.openings
    }

    /// The picture `number` is there, or the reason why it is not.
    fn arrived(
        &mut self,
        number: usize,
        picture: Result<Arc<opening::Shown>, String>,
    ) -> Task<Message> {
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
            Err(problem) => {
                // It can be gone: the photos are not what they were.
                let photos = [self.read_table(), self.load_photos(false)];
                return Task::batch([self.warn(problem)].into_iter().chain(photos));
            }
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
        // What stands for the window leaves with the time.
        let is_covered = self.veil.as_ref().is_some_and(Veil::is_over_the_window);
        if is_covered || self.drawn.is_none() || self.left.is_some() || self.is_behind {
            return true;
        }
        self.opening.is_some() && colony_ui::effects_enabled()
            || motion.corners.is_moving(self.now)
            || [
                &motion.disc,
                &motion.bar,
                &motion.bar_place,
                &motion.rest,
                &motion.flight,
                &motion.landing,
            ]
            .iter()
            .any(|glide| glide.is_moving(self.now))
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

    /// What the window shows, or the last picture of the one that is on its way out.
    pub fn view_of(&self, id: window::Id) -> Element<'_, Message> {
        let content = match &self.left {
            Some((old, table)) if *old == id => screens::still(table, self.window),
            _ => screens::view(self),
        };
        let frame = move |now| Message::Frame(id, now);
        Ear {
            content,
            hears: Box::new(move |event, status| listen(event, status, id)),
            on_frame: self.is_moving().then(|| Box::new(frame) as _),
        }
        .into()
    }
}

/// A picture without a file, or the sentence for `problem`.
fn plain<E>(
    answer: Result<Arc<RgbaImage>, E>,
    sentence: impl Fn(E) -> String,
) -> Result<Arc<opening::Shown>, String> {
    let picture = answer.map_err(sentence)?;
    Ok(opening::Shown::plain(Arc::unwrap_or_clone(picture)))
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

/// Corners along the edge of the window would be cut: they move a little
/// inside. A region that goes on over another screen has its other corners
/// there, so these stay where they are, out of sight.
fn clear_of_the_edge(area: Rectangle, window: Size) -> Rectangle {
    let inside = |value: f32, end: f32| {
        if (-1.0..=end + 1.0).contains(&value) {
            value.clamp(2.0, end - 2.0)
        } else {
            value
        }
    };
    let (left, right) = (area.x, area.x + area.width);
    let (left, right) = (inside(left, window.width), inside(right, window.width));
    let (top, bottom) = (area.y, area.y + area.height);
    let (top, bottom) = (inside(top, window.height), inside(bottom, window.height));
    let size = Size::new((right - left).max(0.0), (bottom - top).max(0.0));
    Rectangle::new(Point::new(left, top), size)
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
fn listen(event: &Event, status: event::Status, id: window::Id) -> Option<Message> {
    match event {
        Event::Window(event) => match event {
            window::Event::Opened { size, .. } => Some(Message::Opening(id, *size)),
            window::Event::Resized(size) => Some(Message::Resized(id, *size)),
            window::Event::Rescaled(scale) => Some(Message::Rescaled(id, *scale)),
            window::Event::CloseRequested => Some(Message::Act(keys::Action::Close)),
            window::Event::FileDropped(path) => Some(Message::OpenPhoto(path.clone())),
            // The key can be released while another window has the keyboard.
            window::Event::Unfocused => Some(Message::KeyUp(None)),
            _ => None,
        },
        Event::Keyboard(keyboard::Event::KeyReleased { key, .. }) => {
            Some(Message::KeyUp(Some(key.clone())))
        }
        Event::Keyboard(keyboard::Event::ModifiersChanged(modifiers)) => {
            Some(Message::Modifiers(*modifiers))
        }
        // A field of iced takes it to let go of the keyboard.
        Event::Keyboard(keyboard::Event::KeyPressed {
            key: Key::Named(Named::Escape),
            ..
        }) if status == event::Status::Captured => Some(Message::LeaveField),
        Event::Keyboard(event) if status == event::Status::Ignored => {
            keys::Press::read(event).map(Message::Key)
        }
        _ => None,
    }
}

pub use acting::SLIDE;
pub use dialogs::short;
pub use keys::Action;
