//! The whole window without a display: events go in, tasks run to their end,
//! and pictures can be taken.

mod moves;
mod photos;

use super::keys::Action;
use super::*;
use crate::cli::{Ending, Place, Request, USUAL_DELAY, What};
use crate::engine::capture::{Capture, Screen, Window};
use crate::engine::document::area::Kind;
use crate::engine::document::object::{Dress, Object, Shape};
use crate::engine::document::variants::Trim;
use crate::engine::finish::{Copied, Destination};
use crate::engine::geometry::Frame;
use crate::engine::scroll::Missing;
use crate::engine::span::tests::{capture as capture_of, screen};
use crate::i18n::{Locale, set_locale};
use crate::preferences::tests::Folder;
use crate::quick;
use crate::report::Ended;
use iced::advanced::clipboard;
use iced::advanced::graphics::text::font_system;
use iced::advanced::renderer::{Headless, Style};
use iced::advanced::widget::operation::Outcome;
use iced::keyboard::key::{Code, Named, Physical};
use iced::keyboard::{Key, Location, Modifiers};
use iced::{Font, Pixels, Renderer, Vector, mouse};
use iced_test::runtime::user_interface::{Cache, State, UserInterface};
use iced_test::runtime::{Action as Doing, task};
use std::sync::{Mutex, Once, PoisonError};

/// Runs `test` alone with the theme, the fonts, the motion and the language of
/// a first start: they belong to the whole program.
pub fn with_globals(test: impl FnOnce()) {
    static ALONE: Mutex<()> = Mutex::new(());
    static FONTS: Once = Once::new();
    let _alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    FONTS.call_once(|| {
        let mut fonts = font_system().write().unwrap();
        for font in colony_ui::fonts::BYTES {
            fonts.load_font(font.into());
        }
    });
    Prefs::default().apply();
    set_locale(Locale::En);
    test();
    Prefs::default().apply();
}

pub struct Bench {
    pub app: App,
    pub renderer: Renderer,
    cache: Cache,
    cursor: mouse::Cursor,
    modifiers: Modifiers,
    /// The window has asked to close.
    pub has_ended: bool,
    id: window::Id,
}

impl Bench {
    pub fn new(app: App) -> Self {
        let backend = std::env::var("PHOTOGENIC_RENDERER");
        let backend = backend.as_deref().unwrap_or("tiny-skia");
        let renderer = Renderer::new(Font::DEFAULT, Pixels(16.0), Some(backend));
        let renderer = iced::futures::executor::block_on(renderer).expect("a renderer");
        Self::with(app, renderer)
    }

    pub fn with(app: App, renderer: Renderer) -> Self {
        let mut bench = Self {
            app,
            renderer,
            cache: Cache::default(),
            cursor: mouse::Cursor::Unavailable,
            modifiers: Modifiers::empty(),
            has_ended: false,
            id: window::Id::unique(),
        };
        let task = bench.app.settle(true);
        bench.run(task);
        // The window is only there once it is asked for another picture.
        bench.frame(Duration::ZERO);
        bench.frame(Duration::ZERO);
        bench
    }

    pub fn update(&mut self, message: Message) {
        let task = self.app.update(message);
        self.run(task);
    }

    pub fn run(&mut self, task: Task<Message>) {
        let Some(stream) = task::into_stream(task) else {
            return;
        };
        for action in iced::futures::executor::block_on_stream(stream) {
            match action {
                Doing::Output(message) => self.update(message),
                Doing::Widget(mut operation) => {
                    let mut interface = UserInterface::build(
                        self.app.view_of(self.id),
                        self.app.window,
                        std::mem::take(&mut self.cache),
                        &mut self.renderer,
                    );
                    loop {
                        interface.operate(&self.renderer, operation.as_mut());
                        match operation.finish() {
                            Outcome::Chain(next) => operation = next,
                            _ => break,
                        }
                    }
                    self.cache = interface.into_cache();
                }
                Doing::Exit => self.has_ended = true,
                _ => {}
            }
        }
    }

    pub fn send(&mut self, event: Event) {
        self.send_all(&[event]);
    }

    /// As iced does: all that has happened since the last picture goes in at once,
    /// then the window draws the next one if somebody wants it.
    pub fn send_all(&mut self, events: &[Event]) {
        let (has_messages, wants_picture) = self.hear(events);
        if has_messages || wants_picture {
            self.frame(Duration::ZERO);
        }
    }

    /// Whether there were messages, and whether another picture is wanted.
    fn hear(&mut self, events: &[Event]) -> (bool, bool) {
        let mut messages = Vec::new();
        let mut interface = UserInterface::build(
            self.app.view_of(self.id),
            self.app.window,
            std::mem::take(&mut self.cache),
            &mut self.renderer,
        );
        let (state, _) = interface.update(
            events,
            self.cursor,
            &mut self.renderer,
            &mut clipboard::Null,
            &mut messages,
        );
        self.cache = interface.into_cache();
        let has_messages = !messages.is_empty();
        for message in messages {
            self.update(message);
        }
        let wants_picture = match state {
            State::Outdated => true,
            State::Updated { redraw_request, .. } => {
                redraw_request == window::RedrawRequest::NextFrame
            }
        };
        (has_messages, wants_picture)
    }

    /// Lets time pass, and draws a frame of it.
    pub fn frame(&mut self, time: Duration) {
        self.app.now += time.max(Duration::from_nanos(1));
        let picture = Event::Window(window::Event::RedrawRequested(self.app.now));
        // iced asks again after a message, but gives up after three times.
        for _ in 0..3 {
            if !self.hear(std::slice::from_ref(&picture)).0 {
                return;
            }
        }
        panic!("the window has more to say each time that it is drawn");
    }

    /// Lets everything that moves come to its end.
    pub fn settle(&mut self) {
        self.frame(Duration::from_millis(1));
        self.frame(Duration::from_secs(2));
    }

    pub fn point_at(&mut self, x: f32, y: f32) {
        let position = Point::new(x, y);
        self.cursor = mouse::Cursor::Available(position);
        self.send(Event::Mouse(mouse::Event::CursorMoved { position }));
    }

    pub fn button(&mut self, button: mouse::Button, is_down: bool) {
        self.send(Event::Mouse(if is_down {
            mouse::Event::ButtonPressed(button)
        } else {
            mouse::Event::ButtonReleased(button)
        }));
    }

    pub fn click(&mut self, x: f32, y: f32) {
        self.point_at(x, y);
        self.button(mouse::Button::Left, true);
        self.button(mouse::Button::Left, false);
    }

    /// Presses at the first place, goes through the others, and releases.
    pub fn drag(&mut self, places: &[(f32, f32)]) {
        self.point_at(places[0].0, places[0].1);
        self.button(mouse::Button::Left, true);
        for (x, y) in &places[1..] {
            self.point_at(*x, *y);
        }
        self.button(mouse::Button::Left, false);
    }

    /// The same, and the button stays down.
    pub fn drag_without_release(&mut self, places: &[(f32, f32)]) {
        self.point_at(places[0].0, places[0].1);
        self.button(mouse::Button::Left, true);
        for (x, y) in &places[1..] {
            self.point_at(*x, *y);
        }
    }

    pub fn hold(&mut self, modifiers: Modifiers) {
        self.modifiers = modifiers;
        self.send(Event::Keyboard(keyboard::Event::ModifiersChanged(
            modifiers,
        )));
    }

    pub fn key(&mut self, key: Key, code: Code, text: Option<&str>) {
        self.send(Event::Keyboard(keyboard::Event::KeyPressed {
            modified_key: key.clone(),
            key,
            physical_key: Physical::Code(code),
            location: Location::Standard,
            modifiers: self.modifiers,
            text: text.map(Into::into),
            repeat: false,
        }));
    }

    pub fn named(&mut self, named: Named) {
        let text = (named == Named::Space).then_some(" ");
        self.key(Key::Named(named), Code::F24, text);
    }

    pub fn write(&mut self, text: &str) {
        for letter in text.chars() {
            let letter = letter.to_string();
            self.key(
                Key::Character(letter.as_str().into()),
                Code::F24,
                Some(&letter),
            );
        }
    }

    pub fn command(&mut self, letter: &str) {
        let before = self.modifiers;
        self.modifiers = before | Modifiers::COMMAND;
        self.key(Key::Character(letter.into()), Code::F24, None);
        self.modifiers = before;
    }

    pub fn tool(&mut self, tool: Tool) {
        self.update(Message::Act(Action::Tool(tool)));
    }

    /// The pixels of the window, `scale` times its size.
    pub fn picture(&mut self, scale: f32) -> (Size<u32>, Vec<u8>) {
        self.settle();
        self.picture_now(scale)
    }

    pub fn picture_now(&mut self, scale: f32) -> (Size<u32>, Vec<u8>) {
        let mut interface = UserInterface::build(
            self.app.view_of(self.id),
            self.app.window,
            std::mem::take(&mut self.cache),
            &mut self.renderer,
        );
        // What floats above, the name of a control, is placed by a frame.
        let _ = interface.update(
            &[Event::Window(window::Event::RedrawRequested(self.app.now))],
            self.cursor,
            &mut self.renderer,
            &mut clipboard::Null,
            &mut Vec::new(),
        );
        let theme = self.app.theme();
        let style = Style {
            text_color: theme.palette().text,
        };
        interface.draw(&mut self.renderer, &theme, &style, self.cursor);
        self.cache = interface.into_cache();
        let window = self.app.window;
        let size = Size::new(
            (window.width * scale) as u32,
            (window.height * scale) as u32,
        );
        let pixels = self
            .renderer
            .screenshot(size, scale, theme.palette().background);
        (size, pixels)
    }

    pub fn objects(&self) -> &[Object] {
        self.app
            .desk()
            .map_or(&[], |desk| desk.editor.document().objects())
    }
}

fn area_of(object: &Object) -> Rectangle {
    match &object.shape {
        Shape::Area(area) => area.area,
        other => panic!("{other:?}"),
    }
}

/// Preferences that write in `folder` only.
pub fn prefs(folder: &Folder) -> Prefs {
    Prefs {
        captures: Captures {
            folder: Some(folder.0.clone()),
            ..Captures::default()
        },
        welcomed: true,
        knows_menu: true,
        ..Prefs::default()
    }
}

fn blank(width: u32, height: u32) -> Arc<RgbaImage> {
    let grey = image::Rgba([90, 100, 110, 255]);
    Arc::new(RgbaImage::from_pixel(width, height, grey))
}

/// A picture as large as the window, so that a place is the same in both.
fn editing(folder: &Folder) -> Bench {
    let mut app = App::new(prefs(folder));
    app.show(Document::new(blank(1160, 560), 1.0));
    Bench::new(app)
}

pub fn frozen(picture: Arc<RgbaImage>, windows: &[Frame]) -> Capture {
    let (width, height) = picture.dimensions();
    let windows = windows.iter().enumerate().map(|(index, frame)| Window {
        frame: *frame,
        program: "kitty".to_string(),
        address: format!("0x{index}"),
        identifier: index.to_string(),
    });
    let windows: Vec<_> = windows.collect();
    let screen = Screen {
        name: "DP-1".to_string(),
        picture,
        scale: 1.0,
        place: Rectangle::with_size(Size::new(width as f32, height as f32)),
        active: (!windows.is_empty()).then_some(0),
        windows,
        is_taken: false,
        is_turned: false,
    };
    Capture {
        knows_windows: screen.active.is_some(),
        screens: vec![screen],
    }
}

const TERMINAL: Frame = Frame::new(100, 80, 500, 300);

fn choosing(folder: &Folder) -> Bench {
    let mut app = App::new(prefs(folder));
    app.window = Size::new(1160.0, 560.0);
    app.last_frame = Some(folder.0.join("last-frame.json"));
    let capture = frozen(blank(1160, 560), &[TERMINAL]);
    drop(app.begin(Start::Choice(capture, None)));
    Bench::new(app)
}

#[test]
fn a_drag_on_the_frozen_screen_opens_that_region() {
    with_globals(|| {
        let folder = Folder::new("app-region");
        let mut bench = choosing(&folder);
        bench.drag(&[(200.0, 100.0), (300.0, 200.0), (500.0, 250.0)]);
        let desk = bench.app.desk().expect("the editor");
        let visible = desk.editor.document().visible();
        assert_eq!(visible, Frame::new(200, 100, 301, 151));
        assert!(!desk.editor.document().has_unkept_work());
        bench.named(Named::Escape);
        assert!(bench.has_ended, "nothing was drawn, so nothing is asked");
    });
}

#[test]
fn a_click_takes_the_window_and_enter_the_screen() {
    with_globals(|| {
        let folder = Folder::new("app-window");
        let visible = |bench: &Bench| {
            let desk = bench.app.desk().expect("the editor");
            desk.editor.document().visible()
        };
        let mut bench = choosing(&folder);
        bench.click(300.0, 200.0);
        assert_eq!(visible(&bench), TERMINAL);

        let mut bench = choosing(&folder);
        bench.point_at(300.0, 200.0);
        bench.named(Named::Enter);
        assert_eq!(visible(&bench), Frame::new(0, 0, 1160, 560));

        // Without a mouse: Tab lights the window.
        let mut bench = choosing(&folder);
        bench.named(Named::Tab);
        bench.named(Named::Enter);
        assert_eq!(visible(&bench), TERMINAL);

        // Or two corners with the arrow keys.
        let mut bench = choosing(&folder);
        bench.named(Named::ArrowRight);
        bench.named(Named::Space);
        bench.hold(Modifiers::SHIFT);
        for _ in 0..3 {
            bench.named(Named::ArrowRight);
            bench.named(Named::ArrowDown);
        }
        bench.hold(Modifiers::empty());
        bench.named(Named::Space);
        assert_eq!(visible(&bench), Frame::new(581, 280, 31, 31));
    });
}

#[test]
fn each_tool_draws_with_the_pointer_and_undo_takes_it_back() {
    with_globals(|| {
        let folder = Folder::new("app-tools");
        let mut bench = editing(&folder);
        for (tool, count) in [(Tool::Arrow, 1), (Tool::Rectangle, 2), (Tool::Mask, 3)] {
            bench.tool(tool);
            // Beside the last one, whose handles can be caught with any tool.
            let x = 100.0 + 200.0 * count as f32;
            bench.drag(&[(x, 200.0), (x + 80.0, 260.0), (x + 160.0, 280.0)]);
            assert_eq!(bench.objects().len(), count, "{tool:?}");
        }
        bench.tool(Tool::Number);
        bench.click(400.0, 380.0);
        bench.click(480.0, 380.0);
        assert_eq!(bench.objects().len(), 5, "two quick numbers are two");
        for left in (0..5).rev() {
            bench.command("z");
            assert_eq!(bench.objects().len(), left);
        }
        bench.hold(Modifiers::SHIFT);
        bench.command("z");
        assert_eq!(bench.objects().len(), 1);
    });
}

#[test]
fn a_stroke_goes_on_under_the_bar_which_steps_aside() {
    with_globals(|| {
        let folder = Folder::new("app-aside");
        let mut bench = editing(&folder);
        bench.tool(Tool::Rectangle);
        bench.point_at(400.0, 300.0);
        bench.button(mouse::Button::Left, true);
        bench.point_at(580.0, 484.0);
        assert_eq!(bench.app.motion.bar.target(), 0.15);
        bench.button(mouse::Button::Left, false);
        assert_eq!(bench.app.motion.bar.target(), 1.0);
        let area = area_of(&bench.objects()[0]);
        assert_eq!(area.size(), Size::new(180.0, 184.0));
    });
}

#[test]
fn a_text_is_typed_in_place_and_keeps_its_letters() {
    with_globals(|| {
        let folder = Folder::new("app-text");
        let mut bench = editing(&folder);
        bench.tool(Tool::Text);
        bench.click(300.0, 200.0);
        // Letters and digits that are keys of the editor too.
        bench.write("h1 é");
        bench.named(Named::Enter);
        bench.write("mr");
        let Shape::Text(text) = &bench.objects()[0].shape else {
            panic!("a text");
        };
        assert_eq!(text.content, "h1 é\nmr");
        assert_eq!(
            bench.app.desk().unwrap().editor.tool(),
            Tool::Text,
            "the digit is not a tool"
        );
        bench.named(Named::Escape);
        assert!(bench.app.desk().unwrap().field.is_none());
        assert!(!bench.has_ended);

        // Another colour while typing does not lose the field.
        bench.click(300.0, 350.0);
        bench.write("a");
        bench.update(Message::Colour(Colour::WHITE));
        bench.write("b");
        let Shape::Text(text) = &bench.objects()[1].shape else {
            panic!("a text");
        };
        assert_eq!(text.content, "ab");
    });
}

/// iced draws its field with its own layout: the letters of the picture have to
/// be where it thinks they are, or the caret would drift.
#[test]
fn the_caret_follows_the_letters_of_the_picture() {
    with_globals(|| {
        let folder = Folder::new("app-caret");
        let mut bench = editing(&folder);
        bench.tool(Tool::Text);
        bench.click(300.0, 200.0);
        bench.write("mmmm");
        let desk = bench.app.desk().unwrap();
        let typing = desk.typing().unwrap();
        let shown = desk.editor.selected().unwrap().bounds(1.0);
        let end = typing.caret.x;
        assert!((end - (shown.x + shown.width)).abs() < 1.0);
        bench.named(Named::ArrowLeft);
        bench.named(Named::ArrowLeft);
        let half = bench.app.desk().unwrap().typing().unwrap().caret.x;
        assert!((half - (shown.x + shown.width / 2.0)).abs() < 1.0);
    });
}

#[test]
fn a_corner_of_the_viewfinder_crops_with_any_tool() {
    with_globals(|| {
        let folder = Folder::new("app-corner");
        let mut bench = editing(&folder);
        bench.settle();
        bench.drag(&[(34.0, 40.0), (100.0, 80.0), (134.0, 90.0)]);
        let desk = bench.app.desk().unwrap();
        assert_eq!(desk.editor.document().visible().x, 100);
        assert_eq!(desk.editor.document().visible().y, 50);
        assert_eq!(desk.editor.tool(), Tool::Crop);
        assert!(bench.objects().is_empty(), "nothing is drawn");
    });
}

#[test]
fn drawing_works_without_a_mouse() {
    with_globals(|| {
        let folder = Folder::new("app-keys");
        let mut bench = editing(&folder);
        bench.tool(Tool::Rectangle);
        bench.named(Named::ArrowLeft);
        bench.named(Named::Space);
        bench.hold(Modifiers::SHIFT);
        for _ in 0..4 {
            bench.named(Named::ArrowRight);
            bench.named(Named::ArrowDown);
        }
        bench.hold(Modifiers::empty());
        bench.named(Named::Space);
        let area = area_of(&bench.objects()[0]);
        assert_eq!(area.size(), Size::new(40.0, 40.0));

        // It is selected now, so the same keys move it.
        bench.named(Named::ArrowDown);
        let moved = area_of(&bench.objects()[0]);
        assert_eq!(moved.y, area.y + 1.0);
        bench.named(Named::Delete);
        assert!(bench.objects().is_empty());
    });
}

#[test]
fn work_is_not_lost_without_a_question() {
    with_globals(|| {
        let folder = Folder::new("app-question");
        let mut bench = editing(&folder);
        bench.drag(&[(300.0, 200.0), (380.0, 260.0), (460.0, 280.0)]);
        bench.named(Named::Escape);
        assert!(bench.app.sheet.is_none(), "it only lets go of the arrow");
        bench.command("w");
        assert!(matches!(
            bench.app.sheet,
            Some(Sheet::Question(After::Close))
        ));
        bench.command("w");
        bench.send(Event::Window(window::Event::CloseRequested));
        assert!(!bench.has_ended, "a key pressed twice is not an answer");
        assert!(asks_about_work(&bench));
        bench.named(Named::Escape);
        assert!(bench.app.sheet.is_none());
        assert_eq!(bench.objects().len(), 1);

        bench.update(Message::Finish(Way::Save, After::Stay));
        assert!(
            !bench
                .app
                .desk()
                .unwrap()
                .editor
                .document()
                .has_unkept_work()
        );
        assert_eq!(bench.app.photos.len(), 1, "the new photo is in the pile");
        bench.command("w");
        assert!(bench.has_ended, "it was saved");
    });
}

/// The sandbox and CI have no clipboard: "Done" saves, cannot copy, and must
/// not close as if everything was fine.
#[cfg(target_os = "linux")]
#[test]
fn a_copy_that_fails_brings_the_picture_back() {
    if std::env::var_os("WAYLAND_DISPLAY").is_some() {
        // It would copy for real.
        return;
    }
    with_globals(|| {
        let folder = Folder::new("app-done");
        let mut bench = editing(&folder);
        bench.drag(&[(300.0, 200.0), (380.0, 260.0), (460.0, 280.0)]);
        bench.named(Named::Enter);
        assert!(!bench.has_ended);
        assert!(bench.app.notice.as_ref().unwrap().is_problem);
        assert!(bench.app.leaving.is_none());
        assert_eq!(bench.app.motion.flight.target(), 0.0);
        assert_eq!(bench.objects().len(), 1);
        assert_eq!(std::fs::read_dir(&folder.0).unwrap().count(), 1);
    });
}

#[test]
fn a_file_that_is_not_a_picture_leaves_the_window_as_it_was() {
    with_globals(|| {
        let folder = Folder::new("app-open");
        let wrong = folder.0.join("notes.png");
        std::fs::write(&wrong, "hello").unwrap();
        let mut bench = editing(&folder);
        bench.update(Message::OpenPhoto(wrong));
        assert!(bench.app.notice.as_ref().unwrap().is_problem);
        assert!(bench.app.desk().is_some());

        let right = folder.0.join("small.png");
        blank(300, 200).save(&right).unwrap();
        bench.update(Message::OpenPhoto(right));
        let document = bench.app.desk().unwrap().editor.document().frame();
        assert_eq!(document, Frame::new(0, 0, 300, 200));
    });
}

#[test]
fn tab_reaches_every_control_and_enter_presses_it() {
    with_globals(|| {
        let folder = Folder::new("app-tab");
        let mut bench = editing(&folder);
        // The name, then the seven tools.
        for _ in 0..4 {
            bench.named(Named::Tab);
        }
        bench.named(Named::Enter);
        let tool = bench.app.desk().unwrap().editor.tool();
        assert_eq!(tool, Tool::Rectangle);
        assert!(!bench.has_ended, "Enter was for the control");
        for _ in 0..5 {
            bench.named(Named::Tab);
        }
        bench.named(Named::Enter);
        assert!(
            matches!(bench.app.sheet, Some(Sheet::Colours)),
            "the colour in use opens the others"
        );
        bench.named(Named::Escape);
        bench.named(Named::Tab);
        bench.named(Named::Enter);
        let red = Colour::choices().nth(1).unwrap().1;
        assert_eq!(bench.app.prefs.ink.colour, red);
    });
}

#[test]
fn the_name_opens_preferences_and_a_change_is_saved_at_once() {
    with_globals(|| {
        let folder = Folder::new("app-preferences");
        let mut app = App::new(prefs(&folder));
        let path = folder.0.join("preferences").join("preferences.json");
        app.prefs_path = Some(path.clone());
        app.show(Document::new(blank(1160, 560), 1.0));
        let mut bench = Bench::new(app);
        bench.click(120.0, 50.0);
        assert!(bench.app.page.is_some());
        bench.update(Message::Preference(Change::HighContrast(true)));
        let saved = preferences::load(&path).unwrap();
        assert_eq!(saved.standard, bench.app.prefs.standard);
        bench.named(Named::Escape);
        assert!(bench.app.page.is_none());
        assert!(bench.app.desk().is_some(), "the picture is still there");
    });
}

#[test]
fn the_picture_can_be_enlarged_and_moved() {
    with_globals(|| {
        let folder = Folder::new("app-zoom");
        let mut bench = editing(&folder);
        bench.point_at(300.0, 200.0);
        bench.hold(Modifiers::COMMAND);
        let wheel = |y| {
            Event::Mouse(mouse::Event::WheelScrolled {
                delta: mouse::ScrollDelta::Lines { x: 0.0, y },
            })
        };
        bench.send(wheel(3.0));
        bench.hold(Modifiers::empty());
        let view = |bench: &Bench| bench.app.desk().unwrap().table.view.clone();
        assert!(view(&bench).zoom() > 1.5);
        let before = view(&bench).to_window(Point::new(300.0, 200.0));
        assert!(before.distance(Point::new(300.0, 200.0)) < 1.0);
        bench.button(mouse::Button::Middle, true);
        bench.point_at(280.0, 190.0);
        bench.button(mouse::Button::Middle, false);
        let after = view(&bench).to_window(Point::new(300.0, 200.0));
        assert!((after - before - Vector::new(-20.0, -10.0)).x.abs() < 1.0);
        bench.key(Key::Character("à".into()), Code::Digit0, None);
        assert!(view(&bench).zoom() > 1.5, "a digit without Ctrl is a tool");
        bench.update(Message::Act(Action::Fit));
        assert_eq!(view(&bench).zoom(), 1.0);
    });
}

fn arrow(bench: &mut Bench) {
    bench.drag(&[(300.0, 200.0), (380.0, 260.0), (460.0, 280.0)]);
}

fn asks_about_work(bench: &Bench) -> bool {
    matches!(bench.app.sheet, Some(Sheet::Question(_))) && !bench.has_ended
}

/// A caret that blinks is an object too, and must not hide the others.
#[test]
fn an_open_text_without_a_letter_does_not_hide_the_work() {
    with_globals(|| {
        let folder = Folder::new("app-caret-close");
        let mut bench = editing(&folder);
        bench.tool(Tool::Text);
        bench.click(300.0, 420.0);
        bench.command("w");
        assert!(bench.has_ended, "an empty text alone is no work");

        let mut bench = editing(&folder);
        arrow(&mut bench);
        bench.tool(Tool::Text);
        bench.click(700.0, 300.0);
        bench.command("w");
        assert!(asks_about_work(&bench));
        assert_eq!(bench.objects().len(), 1);
    });
}

#[test]
fn a_picture_that_arrives_late_does_not_replace_new_work() {
    with_globals(|| {
        let folder = Folder::new("app-late");
        let path = folder.0.join("small.png");
        blank(300, 200).save(&path).unwrap();
        let is_small = |bench: &Bench| {
            let desk = bench.app.desk().unwrap();
            desk.editor.document().frame() == Frame::new(0, 0, 300, 200)
        };

        let mut bench = editing(&folder);
        let on_its_way = bench.app.update(Message::OpenPhoto(path.clone()));
        arrow(&mut bench);
        bench.run(on_its_way);
        assert!(asks_about_work(&bench));
        assert_eq!(bench.objects().len(), 1);

        // Who has agreed to lose the work is not asked again.
        let mut bench = editing(&folder);
        arrow(&mut bench);
        bench.update(Message::OpenPhoto(path.clone()));
        assert!(asks_about_work(&bench));
        bench.update(Message::Discard(After::Open(path.clone())));
        assert!(is_small(&bench));

        // But only for what was there to be lost.
        let mut bench = editing(&folder);
        arrow(&mut bench);
        let on_its_way = bench
            .app
            .update(Message::Discard(After::Open(path.clone())));
        bench.tool(Tool::Number);
        bench.click(700.0, 300.0);
        bench.run(on_its_way);
        assert!(asks_about_work(&bench));

        // Of two pictures, the last one asked for wins, not the slowest.
        let other = folder.0.join("other.png");
        blank(50, 40).save(&other).unwrap();
        let mut bench = editing(&folder);
        let slow = bench.app.update(Message::OpenPhoto(other));
        bench.update(Message::OpenPhoto(path));
        bench.run(slow);
        assert!(is_small(&bench));
    });
}

#[test]
fn the_window_waits_for_a_file_that_is_being_written() {
    with_globals(|| {
        let folder = Folder::new("app-wait");
        let mut bench = editing(&folder);
        let writing = bench.app.update(Message::Finish(Way::Save, After::Stay));
        bench.named(Named::Escape);
        assert!(!bench.has_ended, "the thread would end with the program");
        assert!(bench.app.leaving.is_some());
        bench.run(writing);
        assert!(bench.has_ended);
        assert_eq!(std::fs::read_dir(&folder.0).unwrap().count(), 1);
    });
}

#[test]
fn a_disk_that_hangs_does_not_hold_the_window_for_ever() {
    with_globals(|| {
        let folder = Folder::new("app-hang");
        let mut bench = editing(&folder);
        let writing = bench.app.update(Message::Finish(Way::Save, After::Stay));
        bench.command("w");
        bench.command("w");
        assert!(!bench.has_ended && bench.app.notice.is_none(), "too early");
        bench.frame(Duration::from_secs(5));
        bench.command("w");
        assert!(!bench.has_ended && bench.app.notice.is_some(), "told first");
        bench.command("w");
        assert!(bench.has_ended);
        // Not in a folder that the end of the test has removed.
        bench.run(writing);
    });
}

#[test]
fn a_file_that_fails_brings_the_picture_back_and_says_what_worked() {
    with_globals(|| {
        let folder = Folder::new("app-half");
        let mut bench = editing(&folder);
        arrow(&mut bench);
        let snapshot = bench.app.desk().unwrap().editor.document().snapshot();
        // As after Enter, without a copy for real.
        (bench.app.finishing, bench.app.leaving) = (1, Some(After::Close));
        let error = crate::engine::finish::SaveError {
            path: folder.0.clone(),
            kind: std::io::ErrorKind::StorageFull,
            is_exact: false,
        };
        let finished = Finished {
            copied: Some(Ok(())),
            saved: Some(Err(error)),
            ..Finished::default()
        };
        bench.update(Message::Finished(Arc::new(snapshot), Some(finished)));
        assert!(!bench.has_ended && bench.app.leaving.is_none());
        let notice = &bench.app.notice.as_ref().unwrap().text;
        for word in ["disk is full", "+Shift+S", "Copied"] {
            assert!(notice.contains(word), "{notice}");
        }
    });
}

/// The rest of the screen comes back into view with the crop tool: the crop
/// has to follow the hand, not the view.
#[test]
fn a_corner_of_a_region_moves_only_as_far_as_the_pointer() {
    with_globals(|| {
        let folder = Folder::new("app-region-corner");
        let mut bench = choosing(&folder);
        bench.drag(&[(200.0, 100.0), (300.0, 200.0), (500.0, 250.0)]);
        bench.settle();
        let shown = bench.app.motion.corners.target();
        let corner = (shown.x + shown.width, shown.y + shown.height);
        bench.drag(&[corner, (corner.0 + 1.0, corner.1)]);
        let desk = bench.app.desk().unwrap();
        assert_eq!(desk.editor.tool(), Tool::Crop);
        let visible = desk.editor.document().visible();
        assert_eq!((visible.x, visible.y), (200, 100));
        assert!(visible.width.abs_diff(300) <= 2, "{visible:?}");
        assert!(visible.height.abs_diff(150) <= 1, "{visible:?}");
    });
}

#[test]
fn the_capture_keys_work_again_as_soon_as_nothing_is_left_to_choose() {
    with_globals(|| {
        let folder = Folder::new("app-lock");
        let lock = || crate::capture_lock::take_in(Some(&folder.0));
        for what in [What::Screen, What::Window] {
            let mut app = App::new(prefs(&folder));
            app.lock = lock();
            assert!(lock().is_none());
            let capture = frozen(blank(1160, 560), &[TERMINAL]);
            let quick::Shot::Taken(taken) = quick::pick(what, false, &capture, None) else {
                panic!("a part of the screen");
            };
            drop(app.begin(Start::Taken(taken)));
            assert!(app.desk().is_some());
            assert!(lock().is_some(), "the editor holds nothing");
        }
    });
}

#[test]
fn closing_leaves_the_preferences_of_others_and_a_broken_file_alone() {
    with_globals(|| {
        let folder = Folder::new("app-preferences-close");
        let path = folder.0.join("preferences.json");
        // It greets too: that also writes in the file.
        let window = |tool: Option<Tool>| {
            let mut app = App::new(preferences::load(&path).unwrap_or_default());
            app.prefs_path = Some(path.clone());
            app.show(Document::new(blank(1160, 560), 1.0));
            let mut bench = Bench::new(app);
            if let Some(tool) = tool {
                bench.tool(tool);
            }
            bench
        };

        let broken = r#"{"captures": {"folder": "/mnt/Captures"},}"#;
        std::fs::write(&path, broken).unwrap();
        for tool in [None, Some(Tool::Mask)] {
            let mut bench = window(tool);
            bench.command("w");
            assert!(bench.has_ended);
            assert_eq!(std::fs::read_to_string(&path).unwrap(), broken);
        }

        std::fs::remove_file(&path).unwrap();
        let mut first = window(Some(Tool::Mask));
        let mut second = window(None);
        let captures = Captures {
            with_pointer: true,
            ..Captures::default()
        };
        second.update(Message::Captures(captures.clone()));
        second.command("w");
        first.command("w");
        let saved = preferences::load(&path).unwrap();
        assert_eq!((saved.captures, saved.tool), (captures, Tool::Mask));
        assert!(saved.knows_menu);
    });
}

#[test]
fn enter_ends_a_crop_first_and_then_the_work() {
    with_globals(|| {
        let folder = Folder::new("app-crop-enter");
        let mut bench = editing(&folder);
        bench.tool(Tool::Rectangle);
        bench.tool(Tool::Crop);
        bench.drag(&[(150.0, 90.0), (500.0, 300.0), (900.0, 430.0)]);
        bench.named(Named::Enter);
        let desk = bench.app.desk().unwrap();
        assert_eq!(desk.editor.tool(), Tool::Rectangle);
        assert_eq!(
            desk.editor.document().visible(),
            Frame::new(150, 90, 750, 340)
        );
        assert!(bench.app.leaving.is_none() && bench.app.notice.is_none());
        assert_eq!(std::fs::read_dir(&folder.0).unwrap().count(), 0);

        // With nothing cut, Enter does what it always does.
        bench.tool(Tool::Crop);
        assert!(!bench.app.desk().unwrap().editor.has_new_crop());
    });
}

#[test]
fn a_right_click_opens_a_menu_that_undoes_deletes_and_closes() {
    with_globals(|| {
        let folder = Folder::new("app-menu");
        let mut bench = editing(&folder);
        arrow(&mut bench);
        bench.named(Named::Escape);
        let ask = |bench: &mut Bench| {
            // On the arrow.
            bench.point_at(300.0, 200.0);
            bench.button(mouse::Button::Right, true);
            bench.button(mouse::Button::Right, false);
            assert!(matches!(bench.app.sheet, Some(Sheet::Menu(_))));
        };
        // The lines are under the pointer, one after the other.
        let line = |bench: &mut Bench, index: u8| {
            bench.click(540.0, 226.0 + 35.0 * f32::from(index));
            assert!(!matches!(bench.app.sheet, Some(Sheet::Menu(_))));
        };
        ask(&mut bench);
        line(&mut bench, 2);
        assert_eq!(bench.objects().len(), 2, "duplicated");
        bench.command("z");
        ask(&mut bench);
        line(&mut bench, 5);
        assert!(bench.objects().is_empty(), "deleted");
        ask(&mut bench);
        line(&mut bench, 0);
        assert_eq!(bench.objects().len(), 1, "undone");
        ask(&mut bench);
        line(&mut bench, 1);
        assert!(bench.objects().is_empty(), "redone");
        bench.command("z");
        ask(&mut bench);
        line(&mut bench, 8);
        assert!(asks_about_work(&bench));
    });
}

#[test]
fn the_first_picture_says_once_where_undo_and_help_are() {
    with_globals(|| {
        let folder = Folder::new("app-greeting");
        let mut app = App::new(prefs(&folder));
        app.prefs.knows_menu = false;
        app.show(Document::new(blank(1160, 560), 1.0));
        let mut bench = Bench::new(app);
        let said = bench.app.notice.as_ref().unwrap();
        assert_eq!(said.text, t("menu_exists"));
        bench.update(Message::DismissNotice);
        assert!(bench.app.notice.is_none());
    });
}

#[test]
fn the_corners_leave_the_name_of_the_program_alone() {
    with_globals(|| {
        let folder = Folder::new("app-corners");
        for (width, height) in [(700, 344), (700, 380), (940, 420), (900, 470), (1160, 560)] {
            let mut app = App::new(prefs(&folder));
            app.show(Document::new(blank(width, height), 1.0));
            let bench = Bench::new(app);
            let places = Places::new(bench.app.window, &Look::current(bench.app.window));
            let name = places.label(110.0, false);
            let corners = screens::corners(&bench.app, &places);
            for line in corners.lines() {
                for ends in line.windows(2) {
                    let arm = crate::engine::geometry::between(ends[0], ends[1]);
                    let arm = arm.expand(corners.width / 2.0);
                    assert!(!arm.intersects(&name), "{width}x{height}: {arm:?} {name:?}");
                }
            }
        }
    });
}

#[test]
fn a_text_that_reaches_the_edge_of_the_picture_moves_back() {
    with_globals(|| {
        let folder = Folder::new("app-text-edge");
        let mut bench = editing(&folder);
        bench.tool(Tool::Text);
        bench.click(1000.0, 550.0);
        bench.write("a longer sentence");
        bench.named(Named::Enter);
        bench.write("two");
        let end = |bench: &Bench| {
            let bounds = bench.objects()[0].bounds(1.0);
            (bounds.x + bounds.width, bounds.y + bounds.height)
        };
        let (right, bottom) = end(&bench);
        assert!(right <= 1160.5 && bottom <= 560.5, "{right} {bottom}");
        let caret = bench.app.desk().unwrap().typing().unwrap().caret;
        assert!(caret.x < 1160.0 && caret.y + caret.height <= 560.5);
    });
}

fn with_photos(folder: &Folder, mut app: App) -> Bench {
    for index in 0..5 {
        let path = folder.0.join(format!("{index}.png"));
        blank(300, 180).save(path).unwrap();
    }
    app.window = Size::new(1160.0, 560.0);
    let mut bench = Bench::new(app);
    let load = bench.app.load_photos(false);
    bench.run(load);
    assert_eq!(bench.app.photos.len(), 5);
    bench
}

/// The photos spread along the bottom, and never take a click meant for one of
/// the three buttons.
#[test]
fn the_photos_leave_the_buttons_of_the_first_screen_alone() {
    if std::env::var_os("WAYLAND_DISPLAY").is_some() {
        // It would paste for real.
        return;
    }
    with_globals(|| {
        let folder = Folder::new("app-home-photos");
        let mut bench = with_photos(&folder, App::new(prefs(&folder)));
        bench.point_at(1040.0, 440.0);
        bench.settle();
        bench.settle();
        // On the way to "Paste", at the middle of its disc.
        for (x, y) in [(960.0, 340.0), (764.0, 300.0)] {
            bench.point_at(x, y);
        }
        bench.button(mouse::Button::Left, true);
        let pasting = bench.app.openings;
        bench.button(mouse::Button::Left, false);
        assert_eq!(bench.app.openings, pasting + 1);
        assert!(bench.app.desk().is_none(), "no photo was opened");

        // A photo at the far end of the row does open.
        let mut bench = with_photos(&folder, App::new(prefs(&folder)));
        bench.point_at(1040.0, 440.0);
        bench.settle();
        bench.settle();
        bench.click(350.0, 470.0);
        assert!(bench.app.desk().is_some());
    });
}

#[test]
fn a_drag_that_starts_on_a_photo_draws_on_the_picture() {
    with_globals(|| {
        let folder = Folder::new("app-photo-drag");
        let mut app = App::new(prefs(&folder));
        app.show(Document::new(blank(1160, 560), 1.0));
        let mut bench = with_photos(&folder, app);
        bench.tool(Tool::Rectangle);
        bench.drag(&[(1040.0, 440.0), (1000.0, 400.0), (800.0, 250.0)]);
        let area = area_of(&bench.objects()[0]);
        assert_eq!(area.size(), Size::new(240.0, 190.0));
        assert!(bench.app.opening.is_none());
        bench.named(Named::Escape);
        bench.command("z");
        bench.click(1040.0, 440.0);
        let shown = bench.app.desk().unwrap().editor.document().frame();
        assert_eq!(shown, Frame::new(0, 0, 300, 180), "a click still opens it");
    });
}

fn choosing_on(folder: &Folder, capture: Capture) -> Bench {
    let mut app = App::new(prefs(folder));
    app.window = Size::new(1160.0, 560.0);
    app.last_frame = Some(folder.0.join("last-frame.json"));
    drop(app.begin(Start::Choice(capture, None)));
    Bench::new(app)
}

/// The part that is kept, in the pixels of its picture.
fn kept(bench: &Bench) -> Frame {
    let desk = bench.app.desk().expect("the editor");
    desk.editor.document().visible()
}

fn region(bench: &Bench) -> &choosing::Choosing {
    match &bench.app.stage {
        Stage::Choosing(choosing) => choosing,
        _ => panic!("the choice is over"),
    }
}

#[test]
fn a_size_is_typed_without_shift_on_a_french_keyboard() {
    with_globals(|| {
        let folder = Folder::new("app-size");
        let mut bench = choosing(&folder);
        bench.point_at(700.0, 300.0);
        // 3, 0, 0, x, 2, 0, 0. The first one opens the field.
        for (written, code) in [
            ("\"", Code::Digit3),
            ("à", Code::Digit0),
            ("à", Code::Digit0),
        ] {
            bench.key(Key::Character(written.into()), code, Some(written));
        }
        bench.write("xéàà");
        let field = region(&bench).field.clone().unwrap();
        assert_eq!(field.text, "300x200");
        assert!(
            region(&bench).loupe(bench.app.window).is_none(),
            "in the way"
        );
        bench.named(Named::Enter);
        assert!(region(&bench).field.is_none());
        bench.click(700.0, 300.0);
        assert_eq!(kept(&bench), Frame::new(550, 200, 300, 200));

        // What cannot be used is said, and Escape goes back one thing at a time.
        let mut bench = choosing(&folder);
        bench.key(Key::Character("9".into()), Code::Digit9, Some("9"));
        bench.write("000x10");
        bench.named(Named::Enter);
        assert!(region(&bench).field.as_ref().unwrap().is_refused);
        bench.named(Named::Escape);
        assert!(region(&bench).field.is_none());
        bench.update(Message::OpenSize);
        bench.write("16:9");
        bench.named(Named::Enter);
        assert!(region(&bench).has_shape());
        bench.named(Named::Escape);
        assert!(!region(&bench).has_shape() && !bench.has_ended);
        bench.named(Named::Escape);
        assert!(bench.has_ended);
    });
}

#[test]
fn the_same_frame_is_taken_again_only_once_one_was_kept() {
    with_globals(|| {
        let folder = Folder::new("app-again");
        let mut bench = choosing(&folder);
        bench.write("r");
        assert!(bench.app.notice.as_ref().unwrap().is_problem, "none yet");
        bench.drag(&[(200.0, 100.0), (300.0, 200.0), (500.0, 250.0)]);
        bench.named(Named::Escape);
        assert!(bench.has_ended);
        let last = folder.0.join("last-frame.json");
        assert!(!last.exists(), "nothing was kept of this one");

        let mut bench = choosing(&folder);
        bench.drag(&[(200.0, 100.0), (300.0, 200.0), (500.0, 250.0)]);
        // The crop can still change: the last one counts.
        bench.settle();
        let corner = bench.app.motion.corners.target();
        let corner = (corner.x + corner.width, corner.y + corner.height);
        bench.drag(&[corner, (corner.0 + 40.0, corner.1)]);
        let wider = kept(&bench);
        assert!(wider.width > 320);
        bench.update(Message::Finish(Way::Save, After::Stay));
        assert!(last.exists());

        let mut bench = choosing(&folder);
        bench.write("r");
        assert_eq!(kept(&bench), wider);

        // On a screen of another size, it would be something else.
        let other = frozen(blank(800, 560), &[]);
        let mut bench = choosing_on(&folder, other);
        bench.write("r");
        assert!(bench.app.notice.as_ref().unwrap().is_problem);
        assert!(bench.app.desk().is_none(), "the user chooses");
    });
}

/// The window shows the first screen. What happens on the second one comes
/// from its sheet.
#[test]
fn a_region_goes_on_over_the_other_screen() {
    with_globals(|| {
        let folder = Folder::new("app-two");
        let two = |scale: f32| {
            capture_of(vec![
                screen("DP-1", 0.0, 0.0, (1160, 560), 1.0, 40),
                screen("DP-2", 1160.0, 0.0, (1000, 500), scale, 90),
            ])
        };
        let mut bench = choosing_on(&folder, two(1.0));
        bench.point_at(1000.0, 100.0);
        bench.button(mouse::Button::Left, true);
        // The button is held, so the window still hears of it out there.
        bench.point_at(1259.0, 299.0);
        assert_eq!(region(&bench).frame(), Frame::new(1000, 100, 260, 200));
        let beside = region(&bench).marks(1);
        assert_eq!(beside.stickers.len(), 1, "the loupe is over there");
        assert!(region(&bench).loupe(bench.app.window).is_none());
        bench.button(mouse::Button::Left, false);
        assert_eq!(kept(&bench), Frame::new(1000, 100, 260, 200));
        let whole = bench.app.desk().unwrap().editor.document().frame();
        assert_eq!(whole, Frame::new(0, 0, 2160, 560));

        // All of it on the other screen: only the picture of this one.
        let mut bench = choosing_on(&folder, two(1.0));
        for seen in [
            Seen::Moved(1, Point::new(10.0, 20.0)),
            Seen::Pressed,
            Seen::Moved(1, Point::new(109.0, 69.0)),
            Seen::Released(Instant::now()),
        ] {
            bench.update(Message::Seen(seen));
        }
        assert_eq!(kept(&bench), Frame::new(10, 20, 100, 50));
        assert_eq!(bench.app.origin.screens[0].0, "DP-1");
        let report = bench.app.origin.screen_of(kept(&bench)).unwrap();
        assert_eq!(report.0.0, "DP-2");

        // Another scale: the region stops, and this is said.
        let mut bench = choosing_on(&folder, two(1.25));
        bench.point_at(1000.0, 100.0);
        bench.button(mouse::Button::Left, true);
        bench.point_at(1300.0, 200.0);
        assert_eq!(region(&bench).frame(), Frame::new(1000, 100, 160, 101));
        let said = bench.app.notice.as_ref().unwrap();
        assert_eq!(said.text, t("choice_other_scale"));
        bench.button(mouse::Button::Left, false);

        // The keys go there too.
        let mut bench = choosing_on(&folder, two(1.25));
        bench.write("m");
        bench.named(Named::Enter);
        assert_eq!(kept(&bench), Frame::new(0, 0, 1000, 500));
        assert_eq!(bench.app.desk().unwrap().editor.document().scale(), 1.25);
    });
}

/// What comes from the sheet over the screen, before the window has it.
fn on_the_sheet(bench: &mut Bench, seen: &[Seen]) {
    for seen in seen {
        bench.update(Message::Seen(*seen));
    }
}

fn moved(x: f32, y: f32) -> Seen {
    Seen::Moved(0, Point::new(x, y))
}

/// Hyprland releases the buttons when the window appears. A click that comes
/// just then, or long before a slow window, is still a click.
#[test]
fn a_click_before_the_window_is_there_takes_what_is_under_it() {
    with_globals(|| {
        let folder = Folder::new("app-early-click");
        for drawn in [None, Some(Duration::ZERO), Some(Duration::from_secs(1))] {
            let mut bench = choosing(&folder);
            let now = Instant::now();
            bench.app.drawn = drawn.map(|ago| now.checked_sub(ago).unwrap());
            let click = [
                moved(300.0, 200.0),
                Seen::Pressed,
                moved(302.0, 201.0),
                Seen::Released(now),
            ];
            on_the_sheet(&mut bench, &click);
            assert_eq!(kept(&bench), TERMINAL, "{drawn:?}");
        }
    });
}

#[test]
fn a_stroke_cut_by_the_window_goes_on_and_a_finished_one_ends() {
    with_globals(|| {
        let folder = Folder::new("app-cut");
        let released = Instant::now();
        let stroke = [
            moved(200.0, 100.0),
            Seen::Pressed,
            moved(400.0, 200.0),
            Seen::Released(released),
        ];
        let is_going_on = |bench: &Bench| {
            let said = bench.app.notice.as_ref().map(|notice| &*notice.text);
            region(bench).is_drawing() && said == Some(t("choice_click_to_end"))
        };

        // The window has just drawn itself.
        let mut bench = choosing(&folder);
        bench.app.drawn = Some(released);
        on_the_sheet(&mut bench, &stroke);
        assert!(is_going_on(&bench));
        on_the_sheet(
            &mut bench,
            &[
                moved(499.0, 249.0),
                Seen::Pressed,
                Seen::Released(Instant::now()),
            ],
        );
        // Still near that moment, and still not lost: one more click.
        bench.app.drawn = Some(Instant::now().checked_sub(Duration::from_secs(1)).unwrap());
        on_the_sheet(&mut bench, &[Seen::Pressed, Seen::Released(Instant::now())]);
        assert_eq!(kept(&bench), Frame::new(200, 100, 300, 150));

        // It draws itself a moment after.
        let mut bench = choosing(&folder);
        on_the_sheet(&mut bench, &stroke[..3]);
        let waiting = bench
            .app
            .update(Message::Seen(Seen::Released(Instant::now())));
        assert!(region(&bench).is_held(), "nobody knows yet");
        bench.app.drawn = Some(Instant::now());
        bench.run(waiting);
        assert!(is_going_on(&bench));

        // It does not come: the hand has ended the stroke, where it was then.
        let mut bench = choosing(&folder);
        on_the_sheet(&mut bench, &stroke[..3]);
        let waiting = bench
            .app
            .update(Message::Seen(Seen::Released(Instant::now())));
        on_the_sheet(&mut bench, &[moved(700.0, 500.0)]);
        bench.run(waiting);
        assert_eq!(kept(&bench), Frame::new(200, 100, 201, 101));

        // Escape in between: nothing is taken.
        let mut bench = choosing(&folder);
        on_the_sheet(&mut bench, &stroke[..3]);
        let waiting = bench
            .app
            .update(Message::Seen(Seen::Released(Instant::now())));
        on_the_sheet(&mut bench, &[Seen::Escape]);
        bench.run(waiting);
        assert!(!region(&bench).is_drawing() && !bench.has_ended);
    });
}

#[test]
fn a_size_is_typed_after_a_corner_set_with_the_keys() {
    with_globals(|| {
        let folder = Folder::new("app-size-corner");
        let mut bench = choosing(&folder);
        for key in [Named::ArrowRight, Named::Enter, Named::ArrowRight] {
            bench.named(key);
        }
        bench.key(Key::Character("&".into()), Code::Digit1, Some("&"));
        bench.write("00x50");
        bench.named(Named::Enter);
        assert_eq!(region(&bench).frame(), Frame::new(581, 280, 100, 50));
        bench.named(Named::Enter);
        assert_eq!(kept(&bench), Frame::new(581, 280, 100, 50));
    });
}

#[test]
fn a_wrong_size_takes_nothing_and_stays_to_be_corrected() {
    with_globals(|| {
        let folder = Folder::new("app-size-wrong");
        let mut bench = choosing(&folder);
        bench.key(Key::Character("9".into()), Code::Digit9, Some("9"));
        bench.write("000x10");
        bench.click(300.0, 200.0);
        let field = region(&bench).field.clone().expect("it is still open");
        assert!(field.is_refused);
        assert_eq!(field.text, "9000x10");
        // The keyboard has not left it.
        for _ in 0.."000x10".len() {
            bench.named(Named::Backspace);
        }
        bench.write("0x40");
        bench.click(300.0, 200.0);
        assert_eq!(kept(&bench), Frame::new(255, 180, 90, 40));
    });
}

#[test]
fn the_field_starts_from_the_size_that_is_lit() {
    with_globals(|| {
        let folder = Folder::new("app-size-lit");
        let text = |bench: &Bench| region(bench).field.clone().unwrap().text;
        let mut bench = choosing(&folder);
        bench.point_at(800.0, 500.0);
        bench.update(Message::OpenSize);
        assert_eq!(text(&bench), "", "a whole screen is not a choice yet");
        bench.named(Named::Escape);

        bench.named(Named::Tab);
        bench.update(Message::OpenSize);
        assert_eq!(text(&bench), "500x300");
        // Only looked at: the click takes the window, as before.
        bench.click(300.0, 200.0);
        assert_eq!(kept(&bench), TERMINAL);

        // All of it is selected: a digit replaces it.
        let mut bench = choosing(&folder);
        bench.named(Named::Tab);
        bench.update(Message::OpenSize);
        bench.write("7");
        assert_eq!(text(&bench), "7");
    });
}

/// The hand and the eyes are at the corner of the region.
#[test]
fn a_message_never_covers_the_edge_of_the_region() {
    with_globals(|| {
        let folder = Folder::new("app-notice-place");
        for (width, scale) in [(1160.0, 1.0), (420.0, 0.6)] {
            let mut bench = choosing(&folder);
            let _ = bench.app.say(t("choice_other_scale").to_string());
            let notice = bench.app.notice.clone().unwrap();
            bench.app.window.width = width;
            let look = Look::current(bench.app.window);
            let places = Places::new(bench.app.window, &look);
            bench.point_at(200.0 * scale, 150.0);
            bench.button(mouse::Button::Left, true);
            for end in (200_u16..550).step_by(10).map(f32::from) {
                bench.point_at(560.0 * scale, end);
                let choosing = region(&bench);
                let bottom = screens::panels::row_of_a_notice(&notice, choosing, &look, &places);
                // One line in a wide window, three in a narrow one.
                let height = if width > 1000.0 { 38.0 } else { 60.0 };
                let words = 560.0 - bottom - height..560.0 - bottom;
                let lit = choosing.lit();
                for edge in [lit.y, lit.y + lit.height] {
                    assert!(!words.contains(&edge), "{width} {end}: {words:?} {edge}");
                }
                assert!(words.start >= 0.0, "{width} {end}: {words:?}");
            }
        }
    });
}

#[test]
fn a_held_space_moves_the_region_and_the_other_button_leaves() {
    with_globals(|| {
        let folder = Folder::new("app-carry");
        let mut bench = choosing(&folder);
        bench.point_at(700.0, 420.0);
        bench.button(mouse::Button::Left, true);
        bench.point_at(799.0, 469.0);
        bench.named(Named::Space);
        bench.point_at(809.0, 474.0);
        assert_eq!(region(&bench).frame(), Frame::new(710, 425, 100, 50));
        bench.send(Event::Keyboard(keyboard::Event::KeyReleased {
            key: Key::Named(Named::Space),
            modified_key: Key::Named(Named::Space),
            physical_key: Physical::Code(Code::Space),
            location: Location::Standard,
            modifiers: Modifiers::empty(),
        }));
        bench.point_at(819.0, 474.0);
        assert_eq!(region(&bench).frame(), Frame::new(710, 425, 110, 50));

        bench.button(mouse::Button::Right, true);
        assert!(!region(&bench).is_drawing() && !bench.has_ended);
        bench.button(mouse::Button::Left, false);
        assert!(bench.app.desk().is_none(), "it was given up");
        bench.button(mouse::Button::Right, true);
        assert!(bench.has_ended);
    });
}

#[test]
fn a_later_choice_keeps_what_was_asked() {
    with_globals(|| {
        let folder = Folder::new("app-later");
        let asked = Request {
            json: true,
            ending: Ending::Straight {
                copy: true,
                to: Place::Folder,
            },
            ..Request::new(What::Again)
        };
        let mut bench = choosing(&folder);
        bench.app.request = Some(asked.clone());
        bench.write("d");
        assert!(bench.has_ended);
        let later = Request {
            what: What::Region,
            delay: Some(USUAL_DELAY),
            ..asked
        };
        assert_eq!(bench.app.outcome.take(), Some(Ended::Later(later)));
    });
}

#[test]
fn a_script_gets_the_region_in_its_file_without_the_editor() {
    with_globals(|| {
        let folder = Folder::new("app-output");
        let file = folder.0.join("region.png");
        let mut bench = choosing(&folder);
        bench.app.request = Some(Request {
            ending: Ending::Straight {
                copy: false,
                to: Place::File(file.clone()),
            },
            ..Request::new(What::Region)
        });
        bench.drag(&[(200.0, 100.0), (300.0, 200.0), (299.0, 149.0)]);
        assert!(bench.has_ended);
        let Some(Ended::Done(report)) = bench.app.outcome.take() else {
            panic!("a report");
        };
        assert_eq!((report.width, report.height), (100, 50));
        assert_eq!(report.path.as_deref(), Some(&*file));
        // The region is inside of the only window.
        assert_eq!(report.program.as_deref(), Some("kitty"));
        assert_eq!(image::image_dimensions(&file).unwrap(), (100, 50));

        // The name is taken now: the picture comes back, in the editor.
        let mut bench = choosing(&folder);
        bench.app.request = Some(Request {
            ending: Ending::Straight {
                copy: false,
                to: Place::File(file),
            },
            ..Request::new(What::Region)
        });
        bench.drag(&[(200.0, 100.0), (300.0, 200.0), (299.0, 149.0)]);
        assert!(!bench.has_ended && bench.app.leaving.is_none());
        assert!(bench.app.notice.as_ref().unwrap().is_problem);
        assert_eq!(kept(&bench), Frame::new(200, 100, 100, 50));
        bench.named(Named::Escape);
        assert!(bench.has_ended);
        assert_eq!(bench.app.outcome.take(), Some(Ended::Failed));
    });
}

/// `photogenic region --copy --output f.png && upload f.png`
#[test]
fn a_script_is_not_told_that_a_missing_file_is_there() {
    with_globals(|| {
        let folder = Folder::new("app-output-missing");
        let file = folder.0.join("region.png");
        let copied = || Finished {
            copied: Some(Ok(())),
            ..Finished::default()
        };
        let half = Finished {
            saved: Some(Err(crate::engine::finish::SaveError {
                path: file.clone(),
                kind: std::io::ErrorKind::StorageFull,
                is_exact: true,
            })),
            ..copied()
        };
        // As after the choice, without a copy for real.
        let after = |finished: Finished| {
            let mut bench = editing(&folder);
            bench.app.request = Some(Request {
                ending: Ending::Straight {
                    copy: true,
                    to: Place::File(file.clone()),
                },
                ..Request::new(What::Region)
            });
            bench.app.outcome.set(Ended::Failed);
            tell(&mut bench, finished);
            bench
        };
        fn tell(bench: &mut Bench, finished: Finished) {
            let snapshot = bench.app.desk().unwrap().editor.document().snapshot();
            bench.app.finishing = 1;
            bench.update(Message::Finished(Arc::new(snapshot), Some(finished)));
        }

        let mut bench = after(half.clone());
        assert!(bench.app.notice.as_ref().unwrap().is_problem);
        // The editor ends as it always does, and the script still waits for
        // its file.
        let document = bench.app.desk().unwrap().editor.document();
        let wanted = bench.app.wanted(Way::Done, document).unwrap();
        assert!(matches!(wanted.save, Some(Destination::Folder { .. })));
        let elsewhere = Finished {
            saved: Some(Ok(folder.0.join("other.png"))),
            ..copied()
        };
        tell(&mut bench, elsewhere);
        assert_eq!(bench.app.outcome.take(), Some(Ended::Failed));

        // "Save as" with this very name.
        let mut bench = after(half);
        bench.update(Message::Finish(Way::SaveAs(file.clone()), After::Stay));
        let Some(Ended::Done(report)) = bench.app.outcome.take() else {
            panic!("everything is there");
        };
        assert!(report.copied, "it was copied before");
        assert_eq!(report.path.as_deref(), Some(&*file));
    });
}

#[test]
fn a_window_alone_has_no_place_to_take_again() {
    with_globals(|| {
        let folder = Folder::new("app-alone");
        let mut bench = choosing(&folder);
        bench.write("w");
        assert!(bench.app.notice.as_ref().unwrap().is_problem, "none is lit");

        let (window, origin, scale) = {
            bench.point_at(300.0, 200.0);
            region(&bench).window().expect("the terminal")
        };
        assert_eq!(window.program, "kitty");
        // Half transparent, on the ground of the theme.
        let glass = RgbaImage::from_pixel(40, 30, image::Rgba([255, 0, 0, 128]));
        let answer = Some(Ok(Arc::new(glass)));
        let alone = Message::Alone(answer, origin, scale, false);
        bench.update(alone.clone());
        assert_eq!(kept(&bench), Frame::new(0, 0, 40, 30));
        assert_eq!(bench.app.notice.as_ref().unwrap().text, t("alone_is_now"));
        bench.update(Message::Finish(Way::Save, After::Stay));
        assert!(!folder.0.join("last-frame.json").exists());
        let saved = std::fs::read_dir(&folder.0)
            .unwrap()
            .next()
            .unwrap()
            .unwrap();
        let saved = image::open(saved.path()).unwrap().into_rgba8();
        assert!(saved.pixels().all(|pixel| pixel.0[3] == 255));

        // One that comes late does not replace what is on the table.
        let mut bench = choosing(&folder);
        bench.named(Named::Enter);
        bench.update(alone);
        assert_eq!(kept(&bench), Frame::new(0, 0, 1160, 560));
    });
}

#[test]
fn a_file_is_copied_without_a_second_one() {
    with_globals(|| {
        let folder = Folder::new("app-copy-file");
        let mut bench = editing(&folder);
        arrow(&mut bench);
        let wanted = |bench: &Bench| {
            let document = bench.app.desk().unwrap().editor.document();
            let wanted = bench.app.wanted(Way::CopyFile, document).unwrap();
            assert_eq!(wanted.copy, Some(Copied::File));
            wanted.save.unwrap()
        };
        assert!(matches!(wanted(&bench), Destination::Folder { .. }));
        bench.update(Message::Finish(Way::Save, After::Stay));
        let Destination::Saved(path) = wanted(&bench) else {
            panic!("the file that is there");
        };
        assert!(path.is_file());
        bench.named(Named::Delete);
        assert!(matches!(wanted(&bench), Destination::Folder { .. }));
    });
}

fn variant(bench: &mut Bench, tool: Tool, variant: Variant) {
    if bench.app.desk().unwrap().editor.tool() != tool {
        bench.tool(tool);
    }
    bench.update(Message::Variant(variant));
}

fn editor(bench: &Bench) -> &crate::engine::editor::Editor {
    &bench.app.desk().unwrap().editor
}

/// What the user sees is what the file has, pixel for pixel, whatever is drawn.
#[test]
fn the_window_and_the_file_are_the_same_picture() {
    with_globals(|| {
        let folder = Folder::new("app-same");
        let page = RgbaImage::from_fn(1160, 560, |x, y| {
            image::Rgba([(x / 5) as u8, (y / 3) as u8, (x ^ y) as u8, 255])
        });
        let mut app = App::new(prefs(&folder));
        app.show(Document::new(Arc::new(page), 1.0));
        let mut bench = Bench::new(app);
        let tools = Tool::ALL.into_iter().filter(|tool| *tool != Tool::Crop);
        let all = tools.flat_map(|tool| tool.variants().iter().map(move |each| (tool, *each)));
        for (index, (tool, each)) in all.enumerate() {
            variant(&mut bench, tool, each);
            let (x, y) = (
                60.0 + 180.0 * (index % 6) as f32,
                60.0 + 110.0 * (index / 6) as f32,
            );
            bench.drag(&[(x, y), (x + 60.0, y + 20.0), (x + 110.0, y + 60.0)]);
            if tool == Tool::Text {
                bench.write("Été");
                bench.named(Named::Escape);
            }
            bench.named(Named::Escape);
        }
        assert!(bench.objects().len() >= 18);
        let compare = |bench: &mut Bench| {
            bench.update(Message::Act(Action::Hide));
            let (size, pixels) = bench.picture(1.0);
            let mut shown = RgbaImage::from_raw(size.width, size.height, pixels).unwrap();
            let document = editor(bench).document();
            let file = crate::engine::render::flatten(document);
            let view = &bench.app.desk().unwrap().table.view;
            let place = view.frame_to_window(document.visible());
            let (x, y) = (place.x as u32, place.y as u32);
            let (width, height) = file.dimensions();
            let shown = image::imageops::crop(&mut shown, x, y, width, height).to_image();
            let different = shown.pixels().zip(file.pixels()).filter(|(a, b)| a != b);
            assert_eq!(different.count(), 0);
            (width, height)
        };
        assert_eq!(compare(&mut bench), (1160, 560));
        // With two bands less.
        bench.update(Message::KeyUp(None));
        variant(&mut bench, Tool::Crop, Variant::Crop(Trim::Band));
        bench.drag(&[(300.0, 200.0), (310.0, 270.0)]);
        bench.drag(&[(500.0, 200.0), (540.0, 210.0)]);
        assert_eq!(compare(&mut bench), (1120, 490));
    });
}

#[test]
fn the_key_of_a_tool_opens_its_variants_and_goes_through_them() {
    with_globals(|| {
        let folder = Folder::new("app-variants");
        let mut bench = editing(&folder);
        let is_open = |bench: &Bench| matches!(bench.app.sheet, Some(Sheet::Variants));
        let three = |bench: &mut Bench| bench.key(Key::Character("\"".into()), Code::Digit3, None);
        three(&mut bench);
        assert!(!is_open(&bench), "the first press takes the tool");
        three(&mut bench);
        assert!(is_open(&bench));
        three(&mut bench);
        three(&mut bench);
        let kind = |bench: &Bench| editor(bench).variants().area;
        assert_eq!((kind(&bench), is_open(&bench)), (Kind::Ellipse, true));
        bench.named(Named::ArrowLeft);
        assert_eq!(kind(&bench), Kind::Full);
        bench.named(Named::Enter);
        assert!(!is_open(&bench) && bench.app.leaving.is_none());

        // The press that draws closes it, and draws.
        three(&mut bench);
        bench.drag(&[(300.0, 200.0), (380.0, 260.0), (460.0, 280.0)]);
        assert!(!is_open(&bench));
        assert_eq!(bench.objects().len(), 1);
        assert_eq!(bench.app.prefs.variants.area, Kind::Full);
        let kinds = |bench: &Bench| -> Vec<_> {
            let objects = bench.objects().iter();
            objects
                .map(|object| match &object.shape {
                    Shape::Area(area) => area.kind,
                    other => panic!("{other:?}"),
                })
                .collect()
        };

        // With the mouse: a press on the tool opens it, another one closes it,
        // and what is chosen is for the next object. The third tool is 438
        // points from the side.
        let on_the_tool = (438.0, 484.0);
        bench.click(on_the_tool.0, on_the_tool.1);
        assert!(is_open(&bench));
        bench.click(on_the_tool.0, on_the_tool.1);
        assert!(!is_open(&bench));
        assert_eq!(kind(&bench), Kind::Full, "a press does not go to the next");
        bench.click(on_the_tool.0, on_the_tool.1);
        // Six variants, 48 points apart, around the tool. The third one.
        bench.click(438.0 - 24.0, 410.0);
        assert!(!is_open(&bench));
        assert_eq!(kinds(&bench), [Kind::Full]);
        bench.drag(&[(500.0, 200.0), (580.0, 260.0), (660.0, 280.0)]);
        assert_eq!(kinds(&bench), [Kind::Full, Kind::Ellipse]);
        // An object that was chosen, by its line and a right click, changes.
        bench.point_at(500.0, 240.0);
        bench.button(mouse::Button::Right, true);
        bench.button(mouse::Button::Right, false);
        bench.named(Named::Escape);
        bench.click(on_the_tool.0, on_the_tool.1);
        bench.click(438.0 - 120.0, 410.0);
        assert_eq!(kinds(&bench), [Kind::Full, Kind::Outline]);

        // The move tool has nothing more to offer.
        bench.tool(Tool::Move);
        bench.tool(Tool::Move);
        assert!(bench.app.sheet.is_none());
    });
}

/// How much of a list is out of sight.
struct Hidden(Arc<Mutex<Vec<f32>>>);

impl iced::advanced::widget::Operation for Hidden {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn iced::advanced::widget::Operation)) {
        operate(self);
    }

    fn scrollable(
        &mut self,
        _id: Option<&iced::widget::Id>,
        bounds: Rectangle,
        content: Rectangle,
        _translation: Vector,
        _state: &mut dyn iced::advanced::widget::operation::Scrollable,
    ) {
        self.0.lock().unwrap().push(content.height - bounds.height);
    }
}

#[test]
fn the_keys_are_all_in_sight_in_the_window_of_the_design() {
    with_globals(|| {
        let folder = Folder::new("app-help");
        for locale in [Locale::En, Locale::Fr] {
            set_locale(locale);
            let mut bench = editing(&folder);
            bench.named(Named::F1);
            let hidden = Arc::new(Mutex::new(Vec::new()));
            bench.run(iced::advanced::widget::operate(Hidden(hidden.clone())).discard());
            let hidden = hidden.lock().unwrap();
            assert_eq!(hidden.len(), 1);
            assert!(hidden[0] <= 0.5, "{locale:?}: {hidden:?}");
        }
        set_locale(Locale::En);
    });
}

#[test]
fn the_wheel_changes_a_number_and_leaves_a_long_page_alone() {
    with_globals(|| {
        let folder = Folder::new("app-wheel");
        let wheel = |bench: &mut Bench, delta| {
            bench.send(Event::Mouse(mouse::Event::WheelScrolled { delta }));
        };
        let line = |y| mouse::ScrollDelta::Lines { x: 0.0, y };
        let number = |bench: &Bench| {
            let document = editor(bench).document();
            document.number(document.objects()[0].id)
        };
        let mut bench = editing(&folder);
        bench.tool(Tool::Number);
        bench.click(300.0, 200.0);
        bench.named(Named::Escape);
        wheel(&mut bench, line(1.0));
        wheel(&mut bench, line(1.0));
        assert_eq!(number(&bench), 3);
        // A touchpad sends a notch in many parts, and can come back.
        for y in [15.0, 15.0, -5.0, -20.0, -14.0] {
            wheel(&mut bench, mouse::ScrollDelta::Pixels { x: 0.0, y });
        }
        assert_eq!(number(&bench), 3);
        wheel(&mut bench, mouse::ScrollDelta::Pixels { x: 0.0, y: -2.0 });
        assert_eq!(number(&bench), 2);
        // In the capsule, the arrow keys do the same.
        bench.click(300.0, 200.0);
        bench.tool(Tool::Number);
        bench.named(Named::ArrowUp);
        assert_eq!(number(&bench), 3);

        let mut app = App::new(prefs(&folder));
        drop(app.go(After::Show(opening::Shown::plain(
            (*blank(700, 6000)).clone(),
        ))));
        let mut bench = Bench::new(app);
        bench.tool(Tool::Number);
        bench.click(580.0, 300.0);
        bench.named(Named::Escape);
        let shown = |bench: &Bench| bench.app.desk().unwrap().table.view.shown().y;
        let before = shown(&bench);
        // The first notches bring the top out from under the name of the program.
        wheel(&mut bench, line(-3.0));
        assert_eq!(number(&bench), 1, "the wheel was for the page");
        assert!(shown(&bench) > before);
    });
}

#[test]
fn the_bar_leaves_the_lower_edge_of_the_crop_free() {
    with_globals(|| {
        let folder = Folder::new("app-bar-top");
        let mut bench = editing(&folder);
        let look = Look::current(bench.app.window);
        let bar = |bench: &Bench| bench.app.places(&look).bar;
        let usual = bar(&bench);
        let view = |bench: &Bench| bench.app.desk().unwrap().table.view.clone();
        bench.tool(Tool::Crop);
        let before = view(&bench);
        bench.drag_without_release(&[(150.0, 200.0), (500.0, 300.0), (900.0, 490.0)]);
        assert_eq!(bar(&bench), usual, "not under the hand");
        bench.button(mouse::Button::Left, false);
        assert!(bar(&bench).y < 150.0);
        assert_eq!(view(&bench), before, "the picture stays");
        // It is where it is drawn: its button for the move tool, and the edge
        // of the crop where it was.
        bench.settle();
        bench.drag(&[(525.0, 490.0), (525.0, 440.0), (525.0, 400.0)]);
        assert_eq!(editor(&bench).document().visible().bottom(), 400);
        assert_eq!(bar(&bench), usual);

        bench.drag(&[(525.0, 400.0), (525.0, 440.0), (525.0, 490.0)]);
        bench.settle();
        bench.click(342.0, bar(&bench).center_y());
        assert_eq!(editor(&bench).tool(), Tool::Move);
        assert_eq!(bar(&bench), usual);

        // Both edges would be hidden: it stays where it always is.
        bench.tool(Tool::Crop);
        bench.update(Message::Act(Action::Undo));
        bench.app.desk_mut().unwrap().editor.reset_crop();
        bench.drag(&[(150.0, 100.0), (500.0, 300.0), (900.0, 490.0)]);
        assert_eq!(bar(&bench), usual);
    });
}

#[test]
fn the_variants_and_the_edges_come_back_at_the_next_start() {
    with_globals(|| {
        // On a text being typed, and the letters still go to it.
        let folder = Folder::new("app-variants-typing");
        let mut bench = editing(&folder);
        bench.tool(Tool::Text);
        bench.click(300.0, 200.0);
        bench.write("a");
        bench.click(486.0, 484.0);
        assert!(matches!(bench.app.sheet, Some(Sheet::Variants)));
        bench.write("b");
        bench.click(486.0 + 48.0, 410.0);
        bench.write("c");
        let Shape::Text(text) = &bench.objects()[0].shape else {
            panic!("a text");
        };
        assert_eq!((&*text.content, text.dress), ("abc", Dress::Pill));

        let folder = Folder::new("app-variants-kept");
        let path = folder.0.join("preferences.json");
        let start = || {
            let mut app = App::new(preferences::load(&path).unwrap());
            app.prefs_path = Some(path.clone());
            app.show(Document::new(blank(1160, 560), 1.0));
            Bench::new(app)
        };
        let mut bench = start();
        variant(&mut bench, Tool::Text, Variant::Text(Dress::Pill));
        bench.update(Message::Edges(false));
        bench.command("w");
        assert!(bench.has_ended, "a preference is no work to lose");

        let bench = start();
        assert_eq!(
            editor(&bench).variant(Tool::Text),
            Some(Variant::Text(Dress::Pill))
        );
        assert_eq!(editor(&bench).tool(), Tool::Text);
        assert!(!editor(&bench).document().has_edges());
    });
}

#[test]
fn a_long_text_and_its_field_break_at_the_same_place() {
    with_globals(|| {
        let folder = Folder::new("app-wrap");
        // At every zoom: the field has smaller letters than the picture.
        for scale in [1.0, 1.5, 0.7] {
            let mut app = App::new(prefs(&folder));
            let size = |length: f32| (length * scale) as u32;
            app.show(Document::new(blank(size(1160.0), size(560.0)), scale));
            let mut bench = Bench::new(app);
            bench.tool(Tool::Text);
            bench.click(300.0, 200.0);
            bench.write(&"un mot puis un autre ".repeat(8));
            let desk = bench.app.desk().unwrap();
            let typing = desk.typing().unwrap();
            assert_ne!(typing.wrapping, iced::widget::text::Wrapping::None);
            let lines = (typing.height / (typing.size * 1.25)).round();
            assert!(lines >= 3.0);
            // The caret is after the last letter, on the last line.
            let last = typing.at.y + typing.height - typing.caret.height;
            assert!((typing.caret.y - last).abs() < 1.0, "{scale}");
            // One line up in the field is one line up in the picture.
            bench.named(Named::ArrowUp);
            let caret = bench.app.desk().unwrap().typing().unwrap().caret;
            assert!(
                (last - caret.y - caret.height).abs() < 1.0,
                "{scale}: {caret:?}"
            );
        }
    });
}

#[test]
fn everything_is_chosen_copied_and_put_in_order_from_the_keyboard() {
    with_globals(|| {
        let folder = Folder::new("app-order");
        let mut bench = editing(&folder);
        bench.tool(Tool::Rectangle);
        bench.drag(&[(300.0, 200.0), (380.0, 260.0), (460.0, 280.0)]);
        bench.drag(&[(400.0, 150.0), (430.0, 200.0), (560.0, 230.0)]);
        let first = bench.objects()[0].id;
        bench.command("a");
        assert_eq!(editor(&bench).selection().count(), 2);
        assert_eq!(bench.app.prefs.tool, Tool::Move);
        bench.command("d");
        assert_eq!(bench.objects().len(), 4);
        bench.command("z");
        assert_eq!(editor(&bench).selection().count(), 0, "the copies are gone");
        bench.click(300.0, 240.0);
        bench.named(Named::PageUp);
        assert_eq!(bench.objects()[1].id, first);
        bench.named(Named::PageDown);
        assert_eq!(bench.objects()[0].id, first);
    });
}

/// S, then a click on a window: the window of the choice leaves, and the strip
/// comes back in a new one.
#[test]
fn what_scrolls_is_chosen_like_a_region_and_comes_back_as_work() {
    with_globals(|| {
        let folder = Folder::new("app-scroll");
        let mut bench = choosing(&folder);
        bench.write("s");
        let scrolls = |bench: &Bench| matches!(&bench.app.stage, Stage::Choosing(choosing) if choosing.scrolls);
        assert!(scrolls(&bench));
        bench.write("s");
        assert!(!scrolls(&bench), "the same key goes back");
        bench.write("s");
        // Too small: the sentence says so, and the choice goes on.
        bench.drag(&[(700.0, 400.0), (730.0, 420.0)]);
        assert!(scrolls(&bench));
        assert!(bench.app.notice.as_ref().unwrap().is_problem);

        let Stage::Choosing(choosing) = &bench.app.stage else {
            panic!("still choosing");
        };
        let taken = choosing.again(
            &crate::engine::last_frame::LastFrame::new(
                &Origin {
                    screens: vec![("DP-1".to_string(), Frame::new(0, 0, 1160, 560))],
                    place: Some(Frame::new(0, 0, 1160, 560)),
                    ..Origin::default()
                },
                TERMINAL,
            )
            .unwrap(),
        );
        let taken = taken.unwrap();
        let plan = choosing.plan(&taken).unwrap();
        assert_eq!(plan.region, TERMINAL);
        assert_eq!(plan.monitors.len(), 1);

        // Not run here: there is no desktop to follow.
        drop(bench.app.scroll(plan.clone(), taken));
        assert!(matches!(bench.app.stage, Stage::Home { .. }));
        let strip = crate::scrolling::Scrolled {
            picture: (*blank(500, 9000)).clone(),
            missing: vec![Missing::Gaps],
        };
        let origin = Origin::default();
        let answer = Some(Ok(Some(Arc::new(strip))));
        bench.update(Message::Scrolled(scrolled::Strip { plan, origin }, answer));
        assert_eq!(
            editor(&bench).document().visible(),
            Frame::new(0, 0, 500, 9000)
        );
        assert!(bench.app.notice.is_some(), "a part is missing");
        let view = &bench.app.desk().unwrap().table.view;
        assert_eq!(view.zoom(), 1.0, "it can be read");
        assert!(bench.app.desk().unwrap().small.is_some());
        // Half a minute of scrolling is not lost by one key.
        bench.named(Named::Escape);
        assert!(!bench.has_ended);
        assert!(matches!(bench.app.sheet, Some(Sheet::Question(_))));
    });
}

#[test]
fn a_page_that_is_given_up_ends_the_program_and_a_failure_is_told() {
    with_globals(|| {
        let folder = Folder::new("app-scroll-ends");
        let strip = || scrolled::Strip {
            plan: crate::scrolling::Plan {
                region: TERMINAL,
                monitors: vec![crate::scrolling::Monitor {
                    name: "DP-1".to_string(),
                    size: Size::new(1160.0, 560.0),
                    scale: 1.0,
                }],
            },
            origin: Origin::default(),
        };
        let mut bench = choosing(&folder);
        bench.update(Message::Scrolled(strip(), Some(Ok(None))));
        assert!(bench.has_ended);
        let mut bench = choosing(&folder);
        bench.update(Message::Scrolled(
            strip(),
            Some(Err(CaptureError::TimedOut)),
        ));
        assert!(!bench.has_ended);
        assert!(matches!(&bench.app.stage, Stage::Home { problem: Some(_) }));
    });
}

/// The keys and the wheel of a long picture, and its small view.
#[test]
fn a_long_picture_is_gone_through_by_pages_and_by_its_small_view() {
    with_globals(|| {
        let folder = Folder::new("app-long");
        let mut app = App::new(prefs(&folder));
        app.show(Document::new(blank(700, 9000), 1.0));
        app.start_readable();
        let mut bench = Bench::new(app);
        bench.point_at(5.0, 300.0);
        let top = |bench: &Bench| bench.app.desk().unwrap().table.view.shown().y;
        assert_eq!(top(&bench), 0);
        bench.named(Named::PageDown);
        let first = top(&bench);
        assert!((300..560).contains(&first), "{first}");
        bench.named(Named::PageUp);
        assert_eq!(top(&bench), 0);
        bench.named(Named::End);
        let shown = bench.app.desk().unwrap().table.view.shown();
        assert_eq!(shown.bottom(), 9000);
        bench.named(Named::Home);
        assert_eq!(top(&bench), 0);

        // A press in the middle of the small view goes to the middle.
        let small = bench.app.desk().unwrap().small.unwrap();
        let middle = small.picture.center();
        bench.click(middle.x, middle.y);
        assert!(top(&bench).abs_diff(4500 - 280) < 40, "{}", top(&bench));
        assert!(bench.objects().is_empty(), "nothing is drawn under it");
        // On an object, the same keys change the order.
        bench.tool(Tool::Rectangle);
        bench.drag(&[(400.0, 200.0), (500.0, 300.0)]);
        let before = top(&bench);
        bench.named(Named::PageDown);
        assert_eq!(top(&bench), before);
        // A picture that fits has its photos.
        let mut app = App::new(prefs(&folder));
        app.show(Document::new(blank(700, 900), 1.0));
        let mut bench = Bench::new(app);
        bench.point_at(5.0, 300.0);
        assert!(bench.app.desk().unwrap().small.is_none());
    });
}

/// The two halves close while the hand goes, and what is before the band does not
/// move under it.
#[test]
fn a_band_closes_under_the_hand_and_one_step_brings_it_back() {
    with_globals(|| {
        let folder = Folder::new("app-cut");
        let mut bench = editing(&folder);
        variant(&mut bench, Tool::Crop, Variant::Crop(Trim::Band));
        assert!(bench.app.notice.is_some(), "how to cut");
        let size = |bench: &Bench| {
            let visible = editor(bench).document().visible();
            (visible.width, visible.height)
        };
        bench.drag_without_release(&[(400.0, 200.0), (402.0, 260.0), (404.0, 330.0)]);
        assert_eq!(size(&bench), (1160, 430));
        assert!(bench.app.notice.is_none(), "the hand knows");
        let view = |bench: &Bench| bench.app.desk().unwrap().table.view.clone();
        assert_eq!(view(&bench).to_window(Point::ORIGIN), Point::ORIGIN);
        // The other way, then back a little.
        for (x, y) in [(402.0, 100.0), (402.0, 150.0)] {
            bench.point_at(x, y);
        }
        assert_eq!(size(&bench), (1160, 510));
        bench.button(mouse::Button::Left, false);
        assert!(view(&bench).is_fitted());
        assert!(editor(&bench).document().has_unkept_work());

        // A click on the join opens it again.
        let joins = editor(&bench).handles();
        let at = view(&bench).to_window(joins[0].1);
        bench.click(at.x, at.y);
        assert_eq!(size(&bench), (1160, 560));
        bench.command("z");
        assert_eq!(size(&bench), (1160, 510));
        bench.command("z");
        assert_eq!(size(&bench), (1160, 560));

        // Without a mouse, over half of the picture: the first press shows the
        // pointer.
        bench.named(Named::Space);
        bench.named(Named::Space);
        bench.hold(Modifiers::SHIFT);
        for _ in 0..25 {
            bench.named(Named::ArrowUp);
        }
        bench.hold(Modifiers::empty());
        bench.named(Named::Space);
        assert_eq!(size(&bench), (1160, 310));
        // The switch of the tear is kept.
        bench.update(Message::Tears(false));
        assert!(!editor(&bench).document().has_tears() && !bench.app.prefs.tears);
    });
}

fn a_strip(bench: &mut Bench, missing: Vec<Missing>) {
    let monitor = crate::scrolling::Monitor {
        name: "DP-2".to_string(),
        size: Size::new(1160.0, 560.0),
        scale: 1.0,
    };
    let plan = crate::scrolling::Plan {
        region: TERMINAL,
        monitors: vec![monitor],
    };
    let strip = crate::scrolling::Scrolled {
        picture: (*blank(500, 3000)).clone(),
        missing,
    };
    let origin = Origin {
        screens: vec![("DP-2".to_string(), Frame::new(1160, 0, 1160, 560))],
        ..Origin::default()
    };
    let strip = Some(Ok(Some(Arc::new(strip))));
    bench.update(Message::Scrolled(scrolled::Strip { plan, origin }, strip));
}

/// The file is there, and the command says that it is not all of the page.
#[test]
fn a_script_is_told_what_a_page_lacks() {
    with_globals(|| {
        for missing in [
            vec![],
            vec![Missing::Gaps],
            vec![Missing::Rest, Missing::Gaps],
            vec![Missing::Screen],
        ] {
            let folder = Folder::new("app-strip-straight");
            let file = folder.0.join("strip.png");
            let mut bench = choosing(&folder);
            bench.app.request = Some(Request {
                ending: Ending::Straight {
                    copy: false,
                    to: Place::File(file.clone()),
                },
                json: true,
                ..Request::new(What::Scroll)
            });
            a_strip(&mut bench, missing.clone());
            assert!(file.is_file() && bench.has_ended);
            let is_whole = missing.is_empty();
            let report = match bench.app.outcome.take() {
                Some(Ended::Done(report)) if is_whole => report,
                Some(Ended::Partly(report)) if !is_whole => report,
                other => panic!("{other:?} for {missing:?}"),
            };
            assert_eq!(report.missing, Some(missing));
            assert_eq!(report.monitor.as_deref(), Some("DP-2"));
        }
    });
}

/// Nobody else says it when the picture is only copied.
#[test]
fn a_notification_says_what_a_page_lacks() {
    with_globals(|| {
        let request = Request {
            ending: Ending::Straight {
                copy: true,
                to: Place::Folder,
            },
            ..Request::new(What::Scroll)
        };
        let folder = Folder::new("app-strip-note");
        let captures = prefs(&folder).captures;
        let note = |missing| {
            let origin = Origin {
                missing,
                ..Origin::default()
            };
            crate::quick::wanted(&request, &captures, &origin)
                .unwrap()
                .note
        };
        assert_eq!(note(None), None);
        assert_eq!(note(Some(vec![])), None);
        assert!(note(Some(vec![Missing::Rest])).is_some());
    });
}

#[test]
fn the_editor_says_everything_that_a_page_lacks() {
    with_globals(|| {
        let folder = Folder::new("app-strip-editor");
        let mut bench = choosing(&folder);
        a_strip(&mut bench, vec![Missing::Rest, Missing::Gaps]);
        let said = &bench.app.notice.as_ref().unwrap().text;
        for missing in [Missing::Rest, Missing::Gaps] {
            assert!(said.contains(missing.sentence()), "{said}");
        }
    });
}

/// The place on the screen is the one that was chosen, whatever was cut out of it.
#[test]
fn a_capture_is_taken_again_whole_after_a_cut() {
    with_globals(|| {
        let folder = Folder::new("app-again-cut");
        let mut bench = choosing(&folder);
        bench.drag(&[(200.0, 100.0), (300.0, 200.0), (700.0, 450.0)]);
        let region = kept(&bench);
        variant(&mut bench, Tool::Crop, Variant::Crop(Trim::Band));
        bench.settle();
        let view = bench.app.desk().unwrap().table.view.clone();
        let from = view.to_window(Point::new(400.0, 150.0));
        let to = view.to_window(Point::new(402.0, 250.0));
        bench.drag(&[(from.x, from.y), (to.x, to.y)]);
        assert_eq!(kept(&bench).height, region.height - 100);
        bench.update(Message::Finish(Way::Save, After::Stay));
        let mut bench = choosing(&folder);
        bench.write("r");
        assert_eq!(kept(&bench), region);
    });
}

/// What ends at an earlier join is a crop: there is no other half to give back.
#[test]
fn a_join_at_the_edge_has_no_tear_and_no_handle() {
    with_globals(|| {
        let folder = Folder::new("app-edge-join");
        let mut bench = editing(&folder);
        variant(&mut bench, Tool::Crop, Variant::Crop(Trim::Band));
        bench.settle();
        let cut = |bench: &mut Bench, from: f32, to: f32| {
            let view = bench.app.desk().unwrap().table.view.clone();
            let place = |y| view.to_window(Point::new(300.0, y));
            let (from, to) = (place(from), place(to));
            bench.drag(&[(from.x, from.y), (to.x, to.y)]);
            bench.settle();
        };
        cut(&mut bench, 200.0, 300.0);
        assert_eq!(editor(&bench).handles().len(), 1);
        let file = crate::engine::render::flatten(editor(&bench).document());
        let row =
            |file: &RgbaImage, y: u32| (0..60).map(|x| *file.get_pixel(x, y)).collect::<Vec<_>>();
        assert_ne!(row(&file, 200), row(&file, 150), "torn");
        cut(&mut bench, 200.0, -30.0);
        let document = editor(&bench).document();
        assert_eq!(document.visible().y, 200);
        assert!(editor(&bench).handles().is_empty());
        let file = crate::engine::render::flatten(document);
        assert_eq!(row(&file, 0), row(&file, 50));
    });
}
