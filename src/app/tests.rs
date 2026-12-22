//! The whole window without a display: events go in, tasks run to their end,
//! and pictures can be taken.

use super::keys::Action;
use super::*;
use crate::engine::capture::Screen;
use crate::engine::document::object::{Object, Shape};
use crate::engine::geometry::Frame;
use crate::i18n::{Locale, set_locale};
use crate::preferences::tests::Folder;
use iced::advanced::clipboard;
use iced::advanced::graphics::text::font_system;
use iced::advanced::renderer::{Headless, Style};
use iced::advanced::widget::operation::Outcome;
use iced::keyboard::key::{Code, Named, Physical};
use iced::keyboard::{Key, Location, Modifiers};
use iced::{Font, Pixels, Renderer, Vector, mouse};
use iced_test::runtime::user_interface::{Cache, UserInterface};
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
        };
        let task = bench.app.settle(true);
        bench.run(task);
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
                        self.app.view(),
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
        let mut messages = Vec::new();
        let mut interface = UserInterface::build(
            self.app.view(),
            self.app.window,
            std::mem::take(&mut self.cache),
            &mut self.renderer,
        );
        let (_, statuses) = interface.update(
            std::slice::from_ref(&event),
            self.cursor,
            &mut self.renderer,
            &mut clipboard::Null,
            &mut messages,
        );
        self.cache = interface.into_cache();
        for message in messages {
            self.update(message);
        }
        if let Some(message) = listen(event, statuses[0], window::Id::unique()) {
            self.update(message);
        }
    }

    /// Lets time pass, and draws a frame of it.
    pub fn frame(&mut self, time: Duration) {
        self.app.now += time;
        let now = self.app.now;
        self.send(Event::Window(window::Event::RedrawRequested(now)));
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
            self.app.view(),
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

/// Preferences that write in `folder` only.
pub fn prefs(folder: &Folder) -> Prefs {
    Prefs {
        captures: Captures {
            folder: Some(folder.0.clone()),
            ..Captures::default()
        },
        welcomed: true,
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
    let screen = Screen {
        name: "DP-1".to_string(),
        picture,
        scale: 1.0,
        windows: windows.to_vec(),
        active_window: windows.first().copied(),
    };
    Capture {
        screens: vec![screen],
        knows_windows: !windows.is_empty(),
    }
}

const TERMINAL: Frame = Frame::new(100, 80, 500, 300);

fn choosing(folder: &Folder, is_quick: bool) -> Bench {
    let mut app = App::new(prefs(folder));
    app.window = Size::new(1160.0, 560.0);
    let capture = Ok(frozen(blank(1160, 560), &[TERMINAL]));
    drop(app.begin(Start::Region { capture, is_quick }));
    Bench::new(app)
}

#[test]
fn a_drag_on_the_frozen_screen_opens_that_region() {
    with_globals(|| {
        let folder = Folder::new("app-region");
        let mut bench = choosing(&folder, false);
        bench.drag(&[(200.0, 100.0), (300.0, 200.0), (500.0, 250.0)]);
        let desk = bench.app.desk().expect("the editor");
        let visible = desk.editor.document().visible();
        assert_eq!(visible, Frame::new(200, 100, 300, 150));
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
        let mut bench = choosing(&folder, false);
        bench.click(300.0, 200.0);
        assert_eq!(visible(&bench), TERMINAL);

        let mut bench = choosing(&folder, false);
        bench.point_at(300.0, 200.0);
        bench.named(Named::Enter);
        assert_eq!(visible(&bench), Frame::new(0, 0, 1160, 560));

        // Without a mouse: Tab lights the window.
        let mut bench = choosing(&folder, false);
        bench.named(Named::Tab);
        bench.named(Named::Enter);
        assert_eq!(visible(&bench), TERMINAL);

        // Or two corners with the arrow keys.
        let mut bench = choosing(&folder, false);
        bench.named(Named::ArrowRight);
        bench.named(Named::Space);
        bench.hold(Modifiers::SHIFT);
        for _ in 0..3 {
            bench.named(Named::ArrowRight);
            bench.named(Named::ArrowDown);
        }
        bench.hold(Modifiers::empty());
        bench.named(Named::Space);
        assert_eq!(visible(&bench), Frame::new(581, 280, 30, 30));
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
        let Shape::Rectangle(area) = bench.objects()[0].shape else {
            panic!("a rectangle");
        };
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
        let Shape::Rectangle(area) = bench.objects()[0].shape else {
            panic!("a rectangle");
        };
        assert_eq!(area.size(), Size::new(40.0, 40.0));

        // It is selected now, so the same keys move it.
        bench.named(Named::ArrowDown);
        let Shape::Rectangle(moved) = bench.objects()[0].shape else {
            panic!("a rectangle");
        };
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
        assert!(!bench.has_ended);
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
        assert_eq!(preferences::load(&path).unwrap(), bench.app.prefs);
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
