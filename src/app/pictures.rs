//! Pictures of the window in each of its states. To look at them, build with
//! `cargo test --no-run`, then:
//!
//! `PHOTOGENIC_PICTURES=<folder> <test program> --ignored window_pictures`
//!
//! `PHOTOGENIC_RENDERER=wgpu` draws them with the graphics card.

mod drawing;
mod long;
mod table;

use super::opening::Shown;
use super::tests::{Bench, frozen, prefs, with_globals};
use super::*;
use crate::engine::capture::Capture;
use crate::engine::geometry::Frame;
use crate::i18n::Locale;
use crate::layer;
use crate::preferences::tests::Folder;
use colony_ui::{FontSize, TextSize};
use iced::keyboard::key::Named;
use iced::mouse;
use jiff::{ToSpan, ZonedDateTime, civil::time};
use std::cell::RefCell;
use std::fs::File;
use tiny_skia::{Color as Ink, FillRule, GradientStop, LinearGradient, Paint, PathBuilder, Pixmap};
use tiny_skia::{Point as At, SpreadMode, Transform};

/// The landscape of the design, `scale` pixels for one point.
fn landscape(scale: f32) -> Arc<RgbaImage> {
    let mut map = Pixmap::new((1160.0 * scale) as u32, (560.0 * scale) as u32).unwrap();
    draw_landscape(&mut map, Transform::from_scale(scale, scale));
    to_image(&map)
}

/// The same on a screen of another shape.
fn landscape_on(width: u32, height: u32) -> Arc<RgbaImage> {
    let mut map = Pixmap::new(width, height).unwrap();
    let (across, down) = (width as f32 / 1160.0, height as f32 / 560.0);
    draw_landscape(&mut map, Transform::from_scale(across, down));
    to_image(&map)
}

fn draw_landscape(map: &mut Pixmap, place: Transform) {
    let ink = |hex: u32| {
        let [_, red, green, blue] = hex.to_be_bytes();
        Ink::from_rgba8(red, green, blue, 255)
    };
    let sky = LinearGradient::new(
        At::from_xy(0.0, 0.0),
        At::from_xy(0.0, 560.0),
        vec![
            GradientStop::new(0.0, ink(0x20304f)),
            GradientStop::new(0.55, ink(0xc9736a)),
            GradientStop::new(1.0, ink(0xf3c78a)),
        ],
        SpreadMode::Pad,
        Transform::identity(),
    );
    let mut fill = |points: &[(f32, f32)], shader: tiny_skia::Shader<'static>| {
        let mut path = PathBuilder::new();
        for (index, (x, y)) in points.iter().enumerate() {
            if index == 0 {
                path.move_to(*x, *y);
            } else {
                path.line_to(*x, *y);
            }
        }
        path.close();
        let paint = Paint {
            shader,
            anti_alias: true,
            ..Paint::default()
        };
        map.fill_path(
            &path.finish().unwrap(),
            &paint,
            FillRule::Winding,
            place,
            None,
        );
    };
    let plain = |hex| tiny_skia::Shader::SolidColor(ink(hex));
    let sun: Vec<_> = (0_u8..90)
        .map(|step| (f32::from(step) * 4.0_f32).to_radians().sin_cos())
        .map(|(y, x)| (780.0 + 52.0 * x, 300.0 + 52.0 * y))
        .collect();
    fill(
        &[(0.0, 0.0), (1160.0, 0.0), (1160.0, 560.0), (0.0, 560.0)],
        sky.unwrap(),
    );
    fill(&sun, plain(0xffe3b0));
    let far = [
        (0.0, 400.0),
        (170.0, 270.0),
        (300.0, 380.0),
        (470.0, 230.0),
        (660.0, 410.0),
        (820.0, 300.0),
        (980.0, 400.0),
        (1160.0, 310.0),
        (1160.0, 560.0),
        (0.0, 560.0),
    ];
    fill(&far, plain(0x3c3350));
    let near = [
        (0.0, 470.0),
        (240.0, 380.0),
        (460.0, 480.0),
        (720.0, 400.0),
        (930.0, 490.0),
        (1160.0, 420.0),
        (1160.0, 560.0),
        (0.0, 560.0),
    ];
    fill(&near, plain(0x221e36));
}

fn to_image(map: &Pixmap) -> Arc<RgbaImage> {
    let pixels = map.data().to_vec();
    Arc::new(RgbaImage::from_raw(map.width(), map.height(), pixels).unwrap())
}

/// A page with small letters, white: the hardest ground for what is above it.
fn white_page(width: u32, height: u32) -> Arc<RgbaImage> {
    Arc::new(RgbaImage::from_fn(width, height, |x, y| {
        let is_line = y % 26 < 9 && x % 640 < 520 && (x / 7 + y / 26 * 5) % 9 != 0 && x % 7 < 5;
        image::Rgba(if is_line {
            [40, 42, 48, 255]
        } else {
            [252, 252, 250, 255]
        })
    }))
}

/// The two photos of the design, and three more under them.
fn fill_folder(folder: &Folder) {
    let today = ZonedDateTime::now();
    let photo = |name: &str, picture: RgbaImage, taken: &ZonedDateTime| {
        let path = folder.0.join(name);
        picture.save(&path).unwrap();
        let taken = std::time::SystemTime::try_from(taken.timestamp()).unwrap();
        File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(taken)
            .unwrap();
    };
    let at = |hour, minute| today.with().time(time(hour, minute, 0, 0)).build().unwrap();
    let mut terminal = RgbaImage::from_pixel(300, 180, image::Rgba([0x22, 0x33, 0x2b, 255]));
    for (line, width) in [(15, 90), (31, 70), (47, 110), (63, 50)] {
        for (x, y) in (13..13 + width).flat_map(|x| (line..line + 6).map(move |y| (x, y))) {
            for (across, down) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let ink = image::Rgba([0x7f, 0xc7, 0x9a, 255]);
                terminal.put_pixel(x * 2 + across, y * 2 + down, ink);
            }
        }
    }
    let mut hills = Pixmap::new(300, 180).unwrap();
    hills.fill(Ink::from_rgba8(0x56, 0x6b, 0x8c, 255));
    let mut path = PathBuilder::new();
    path.move_to(0.0, 180.0);
    for (x, y) in [(102.0, 82.0), (174.0, 142.0), (234.0, 70.0), (300.0, 180.0)] {
        path.line_to(x, y);
    }
    let mut paint = Paint::default();
    paint.set_color_rgba8(0x2c, 0x3a, 0x55, 255);
    paint.anti_alias = true;
    let (path, whole) = (path.finish().unwrap(), Transform::identity());
    hills.fill_path(&path, &paint, FillRule::Winding, whole, None);

    photo("5.png", terminal, &at(14, 7));
    photo("4.png", (*to_image(&hills)).clone(), &at(14, 2));
    let page = white_page(900, 600);
    photo("3.png", (*page).clone(), &at(9, 41));
    let before = |days: i64| today.checked_sub(days.days()).unwrap();
    photo("2.png", (*landscape(0.5)).clone(), &before(1));
    photo("1.png", (*white_page(400, 1800)).clone(), &before(12));
}

/// Draws and saves the pictures, all with the same renderer: one for each runs
/// out on a graphics card.
struct Studio {
    folder: Folder,
    renderer: RefCell<Option<iced::Renderer>>,
    pictures: PathBuf,
}

const DESIGN: Size = Size::new(1160.0, 560.0);
const SCREEN: Size = Size::new(1920.0, 1080.0);

impl Studio {
    fn bench(&self, app: App) -> Bench {
        match self.renderer.take() {
            Some(renderer) => Bench::with(app, renderer),
            None => Bench::new(app),
        }
    }

    fn save(&self, mut bench: Bench, name: &str) {
        let scale = if bench.app.window.width > 1500.0 {
            1.0
        } else {
            1.5
        };
        let (size, pixels) = bench.picture(scale);
        self.write(size, pixels, name);
        self.renderer.replace(Some(bench.renderer));
    }

    fn write(&self, size: Size<u32>, pixels: Vec<u8>, name: &str) {
        let picture = RgbaImage::from_raw(size.width, size.height, pixels).unwrap();
        let picture = image::DynamicImage::ImageRgba8(picture).into_rgb8();
        picture
            .save(self.pictures.join(format!("{name}.png")))
            .unwrap();
    }

    fn app(&self, window: Size) -> App {
        let mut app = App::new(prefs(&self.folder));
        app.desktop = Desktop::HyprlandLua;
        app.program = "/home/ada/.local/share/Colony/apps/photogenic".into();
        app.window = window;
        app
    }

    /// The design: the picture fills the window, with a mask, a number and an
    /// arrow, drawn by the pointer.
    fn design(&self, window: Size, picture: Arc<RgbaImage>) -> Bench {
        let mut app = self.app(window);
        app.scale_factor = picture.width() as f32 / window.width;
        let scale = app.scale_factor;
        app.show(Document::new(picture, scale));
        let mut bench = self.bench(app);
        let load = bench.app.load_photos(false);
        bench.run(load);
        let (across, down) = (window.width / 1160.0, window.height / 560.0);
        let at = |x: f32, y: f32| (x * across, y * down);
        bench.tool(Tool::Mask);
        bench.drag(&[at(170.0, 130.0), at(250.0, 160.0), at(362.0, 178.0)]);
        let green = Colour::choices()
            .find(|(name, _)| *name == "settings_accent_green")
            .unwrap()
            .1;
        bench.update(Message::Colour(green));
        bench.tool(Tool::Number);
        let (x, y) = at(530.0, 160.0);
        bench.click(x, y);
        bench.named(Named::Escape);
        bench.update(Message::Colour(Colour::WHITE));
        bench.tool(Tool::Arrow);
        let path: Vec<_> = (0..=24)
            .map(|step| {
                let t = step as f32 / 24.0;
                let along = |a: f32, b: f32, c: f32| {
                    a * (1.0 - t).powi(2) + 2.0 * b * t * (1.0 - t) + c * t * t
                };
                at(along(560.0, 650.0, 716.0), along(168.0, 180.0, 244.0))
            })
            .collect();
        bench.drag(&path);
        bench.named(Named::Escape);
        bench.point_at(window.width * 0.1, window.height * 0.75);
        bench
    }

    fn main(&self) -> Bench {
        self.design(DESIGN, landscape(1.5))
    }

    fn home(&self, window: Size) -> Bench {
        let mut bench = self.bench(self.app(window));
        let load = bench.app.load_photos(false);
        bench.run(load);
        bench
    }
}

fn theme(bench: &mut Bench, family: &'static str, variant: &'static str) {
    bench.update(Message::Preference(Change::Theme { family, variant }));
    bench.app.notice = None;
}

#[test]
#[ignore = "writes pictures to look at"]
fn window_pictures() {
    in_the_studio("window", |studio| {
        design(studio);
        states(studio);
        choice(studio);
        home(studio);
        comfort(studio);
        sizes(studio);
        preferences(studio);
    });
}

fn in_the_studio(name: &str, work: impl FnOnce(&Studio)) {
    let pictures = std::env::var_os("PHOTOGENIC_PICTURES").expect("a folder for the pictures");
    with_globals(|| {
        let studio = Studio {
            folder: Folder::new(&format!("pictures-{name}")),
            renderer: RefCell::new(None),
            pictures: PathBuf::from(pictures),
        };
        fill_folder(&studio.folder);
        set_locale_french();
        work(&studio);
    });
}

fn set_locale_french() {
    i18n::set_locale(Locale::Fr);
}

fn design(studio: &Studio) {
    studio.save(studio.main(), "01-main-1160x560");
    let bench = studio.design(SCREEN, landscape_on(1920, 1080));
    studio.save(bench, "02-main-1920x1080");
    for (family, variant, name) in [
        ("stellar_blade", "enya", "03-theme-light-enya"),
        ("catppuccin", "latte", "03-theme-light-latte"),
        ("catppuccin", "mocha", "04-theme-dark-mocha"),
        ("gruvbox", "dark", "04-theme-dark-gruvbox"),
    ] {
        let mut bench = studio.main();
        theme(&mut bench, family, variant);
        studio.save(bench, name);
        Prefs::default().apply();
        set_locale_french();
    }
}

fn states(studio: &Studio) {
    let mut bench = studio.main();
    bench.point_at(438.0, 484.0);
    bench.settle();
    // The names come after a while, by the clock of iced.
    std::thread::sleep(Duration::from_millis(400));
    bench.settle();
    studio.save(bench, "10-hover-tool");

    let mut bench = studio.main();
    bench.point_at(828.0, 484.0);
    bench.button(mouse::Button::Left, true);
    studio.save(bench, "11-pressed-done");

    let mut bench = studio.main();
    for _ in 0..5 {
        bench.named(Named::Tab);
    }
    studio.save(bench, "12-focus-tool");

    let mut bench = studio.main();
    bench.click(698.0, 484.0);
    studio.save(bench, "13-colours");

    let mut bench = studio.main();
    bench.point_at(828.0, 484.0);
    bench.button(mouse::Button::Right, true);
    studio.save(bench, "14-endings");

    let mut bench = studio.main();
    bench.point_at(1040.0, 440.0);
    bench.settle();
    bench.settle();
    studio.save(bench, "15-photos-spread");

    let mut bench = studio.main();
    bench.tool(Tool::Move);
    bench.click(640.0, 187.0);
    studio.save(bench, "16-arrow-selected");

    let mut bench = studio.main();
    bench.tool(Tool::Text);
    bench.click(150.0, 260.0);
    bench.write("Ici, là où ça coince");
    bench.named(Named::Enter);
    bench.write("deux lignes");
    studio.save(bench, "17-typing");

    let mut bench = studio.main();
    bench.tool(Tool::Crop);
    bench.point_at(150.0, 90.0);
    bench.button(mouse::Button::Left, true);
    bench.point_at(500.0, 300.0);
    bench.point_at(900.0, 430.0);
    studio.save(bench, "18-crop-dragging");

    let mut bench = studio.main();
    bench.tool(Tool::Crop);
    bench.drag(&[(150.0, 90.0), (500.0, 300.0), (900.0, 430.0)]);
    bench.tool(Tool::Arrow);
    studio.save(bench, "19-cropped");

    let mut bench = studio.main();
    bench.tool(Tool::Move);
    bench.point_at(640.0, 187.0);
    bench.button(mouse::Button::Right, true);
    bench.settle();
    studio.save(bench, "18b-menu");

    let mut bench = studio.main();
    bench.tool(Tool::Rectangle);
    bench.point_at(250.0, 260.0);
    bench.button(mouse::Button::Left, true);
    bench.point_at(600.0, 430.0);
    studio.save(bench, "20-drawing-near-the-bar");

    let mut bench = studio.main();
    bench.command("w");
    studio.save(bench, "21-question");

    let mut bench = studio.main();
    bench.named(Named::F1);
    studio.save(bench, "22-help");

    let mut bench = studio.main();
    let long = "/mnt/Disque externe/Captures/Projets/Une très longue arborescence de dossiers/2026/décembre/photogenic-2026-12-22-140712.png";
    let problem = t_with(
        "save_failed",
        &[
            ("path", long),
            ("reason", trouble::plain(std::io::ErrorKind::StorageFull)),
        ],
    );
    let _ = bench.app.warn(
        [
            problem.as_str(),
            &t_with("save_elsewhere", &[("keys", "Ctrl+Maj+S")]),
        ]
        .join("\n"),
    );
    studio.save(bench, "23-problem-long");

    let mut bench = studio.main();
    let _ = bench.app.say(t_with(
        "saved_to",
        &[(
            "path",
            "~/Images/Photogenic/photogenic-2026-12-22-140712.png",
        )],
    ));
    studio.save(bench, "24-saved");

    let mut bench = studio.main();
    bench.app.leaving = Some(After::Close);
    let now = bench.app.now;
    bench.app.motion.flight.go(1.0, now);
    bench.frame(Duration::from_millis(70));
    let (size, pixels) = bench.picture_now(1.5);
    studio.write(size, pixels, "25-leaving");
    studio.renderer.replace(Some(bench.renderer));

    let mut bench = studio.main();
    bench.update(Message::Act(Action::Hide));
    studio.save(bench, "26-only-the-picture");

    let mut app = studio.app(DESIGN);
    app.show(Document::new(white_page(1160, 560), 1.0));
    let mut bench = studio.bench(app);
    bench.drag(&[(300.0, 200.0), (400.0, 210.0), (520.0, 300.0)]);
    bench.tool(Tool::Rectangle);
    bench.drag(&[(560.0, 100.0), (600.0, 110.0), (720.0, 200.0)]);
    bench.tool(Tool::Number);
    bench.click(800.0, 150.0);
    bench.tool(Tool::Text);
    bench.click(560.0, 280.0);
    bench.write("Sur une page");
    bench.named(Named::Escape);
    bench.named(Named::Escape);
    studio.save(bench, "27-white-page");

    let mut app = studio.app(DESIGN);
    app.show(Document::new(landscape(0.35), 1.0));
    let bench = studio.bench(app);
    studio.save(bench, "28-small-picture");

    let mut app = studio.app(DESIGN);
    app.show(Document::new(landscape_on(940, 420), 1.0));
    let bench = studio.bench(app);
    studio.save(bench, "28b-as-high-as-it-goes");

    let mut app = studio.app(DESIGN);
    let tall = After::Show(Shown::plain((*white_page(700, 6000)).clone()));
    drop(app.go(tall));
    let bench = studio.bench(app);
    studio.save(bench, "29-tall-picture");
}

const WINDOWS: [Frame; 2] = [Frame::new(560, 90, 480, 300), Frame::new(60, 60, 620, 420)];

impl Studio {
    fn choosing(&self, window: Size, capture: Capture) -> Bench {
        let mut app = self.app(window);
        drop(app.begin(Start::Choice(capture, None)));
        app.has_last_frame = true;
        self.bench(app)
    }

    fn choice(&self, window: Size) -> Bench {
        let picture = landscape_on(window.width as u32, window.height as u32);
        self.choosing(window, frozen(picture, &WINDOWS))
    }

    /// What a sheet over a screen shows, painted without a desktop.
    fn sheet(
        &self,
        ground: Option<&RgbaImage>,
        size: (u32, u32),
        marks: &layer::Marks,
        name: &str,
    ) {
        let pixels = layer::paint(ground, size.0, marks, 0..size.1);
        let straight = pixels.as_chunks::<4>().0.iter();
        let straight = straight.flat_map(|[blue, green, red, _]| [*red, *green, *blue, 255]);
        self.write(Size::new(size.0, size.1), straight.collect(), name);
    }
}

fn choice(studio: &Studio) {
    let mut start = studio.choice(DESIGN);
    start.point_at(1100.0, 30.0);
    studio.save(start, "30-choice-start");
    let mut window = studio.choice(DESIGN);
    window.point_at(200.0, 200.0);
    studio.save(window, "31-choice-window");
    let drag = |window: Size, capture: Capture| {
        let mut region = studio.choosing(window, capture);
        region.point_at(420.0, 170.0);
        region.button(mouse::Button::Left, true);
        region.point_at(700.0, 300.0);
        region.point_at(860.0, 385.0);
        region
    };
    let region = drag(DESIGN, frozen(landscape(1.0), &WINDOWS));
    studio.save(region, "32-choice-region");
    let mut back = studio.choice(DESIGN);
    back.drag_without_release(&[(900.0, 470.0), (700.0, 300.0), (420.0, 260.0)]);
    studio.save(back, "32b-choice-region-backwards");
    let page = drag(DESIGN, frozen(white_page(1160, 560), &[]));
    studio.save(page, "32c-choice-on-a-white-page");
    let mut large = drag(SCREEN, frozen(landscape_on(1920, 1080), &WINDOWS));
    large.point_at(1300.0, 700.0);
    studio.save(large, "32d-choice-region-1920x1080");

    let mut keys = studio.choice(DESIGN);
    keys.named(Named::ArrowLeft);
    keys.named(Named::Space);
    for _ in 0..90 {
        keys.named(Named::ArrowRight);
        keys.named(Named::ArrowDown);
    }
    studio.save(keys, "33-choice-with-keys");
    let mut help = studio.choice(DESIGN);
    help.named(Named::F1);
    studio.save(help, "34-choice-help");
    let mut large = studio.choice(SCREEN);
    large.point_at(200.0, 200.0);
    studio.save(large, "31b-choice-window-1920x1080");

    let field = |words: &str, is_entered: bool| {
        let mut bench = studio.choice(DESIGN);
        bench.point_at(560.0, 290.0);
        bench.update(Message::OpenSize);
        bench.write(words);
        if is_entered {
            bench.named(Named::Enter);
        }
        bench
    };
    let mut empty = studio.choice(DESIGN);
    empty.point_at(1100.0, 30.0);
    empty.update(Message::OpenSize);
    studio.save(empty, "35-size-field");
    studio.save(field("", false), "35a-size-of-the-window");
    studio.save(field("1280x72", false), "35b-size-typed");
    studio.save(field("9000x20", true), "35c-size-refused");
    studio.save(field("400x300", true), "35d-size-in-use");
    let mut proportions = field("16:9", true);
    proportions.drag_without_release(&[(300.0, 120.0), (400.0, 200.0), (760.0, 300.0)]);
    studio.save(proportions, "35e-proportions-in-use");

    let two = |scale: f32| {
        let mut capture = frozen(landscape(1.0), &WINDOWS);
        let mut second = frozen(landscape_on(900, 700), &[]).screens.remove(0);
        second.name = "DP-2".to_string();
        second.scale = scale;
        second.place.x = 1160.0;
        capture.screens.push(second);
        capture
    };
    let mut across = studio.choosing(DESIGN, two(1.0));
    across.drag_without_release(&[(800.0, 150.0), (1100.0, 200.0), (1500.0, 420.0)]);
    let Stage::Choosing(choosing) = &across.app.stage else {
        panic!("a choice");
    };
    let second = landscape_on(900, 700);
    studio.sheet(
        Some(&second),
        (900, 700),
        &choosing.marks(1),
        "36b-two-screens-second",
    );
    studio.save(across, "36-two-screens-first");
    let mut stopped = studio.choosing(DESIGN, two(1.25));
    stopped.drag_without_release(&[(800.0, 150.0), (1100.0, 200.0), (1500.0, 420.0)]);
    studio.save(stopped, "36c-another-scale");
    let mut low = studio.choosing(DESIGN, two(1.25));
    low.drag_without_release(&[(500.0, 150.0), (1100.0, 200.0), (1500.0, 505.0)]);
    low.point_at(620.0, 505.0);
    studio.save(low, "36d-another-scale-at-the-bottom");

    let mut alone = studio.choice(DESIGN);
    alone.point_at(200.0, 200.0);
    let Stage::Choosing(choosing) = &alone.app.stage else {
        panic!("a choice");
    };
    let (_, origin, scale) = choosing.window().unwrap();
    let window = image::imageops::crop_imm(&*landscape(1.0), 60, 60, 620, 380).to_image();
    let answer = Some(Ok(Arc::new(window)));
    alone.update(Message::Alone(answer, origin, scale, false));
    studio.save(alone, "37-window-alone");
    let mut none = studio.choice(DESIGN);
    none.point_at(1100.0, 30.0);
    none.write("w");
    studio.save(none, "37b-no-window-to-take");

    for left in 1..=3 {
        let (mut marks, _) = crate::countdown::marks(left, 3, (1160, 560), 1);
        marks.light = layer::Light::Everywhere;
        let name = format!("38-countdown-{left}");
        studio.sheet(Some(&landscape(1.0)), (1160, 560), &marks, &name);
    }

    let mut strong = studio.choice(DESIGN);
    strong.update(Message::Preference(Change::HighContrast(true)));
    strong.update(Message::Preference(Change::TextSize(TextSize::XLarge)));
    strong.drag_without_release(&[(420.0, 170.0), (700.0, 300.0), (860.0, 385.0)]);
    studio.save(strong, "39-choice-large-letters");
    let mut hover = studio.choice(DESIGN);
    hover.point_at(300.0, 200.0);
    studio.save(hover, "39b-choice-start-large-letters");
    Prefs::default().apply();
    i18n::set_locale(Locale::En);
    let mut english = studio.choice(DESIGN);
    english.point_at(300.0, 200.0);
    english.named(Named::F1);
    studio.save(english, "39c-choice-help-english");
    set_locale_french();
}

fn home(studio: &Studio) {
    let mut first = studio.home(DESIGN);
    first.app.prefs.welcomed = false;
    first.update(Message::KeyUp(None));
    studio.save(first, "40-first-run");
    let mut copied = studio.home(DESIGN);
    copied.app.prefs.welcomed = false;
    copied.update(Message::CopyShortcuts(String::new()));
    studio.save(copied, "40b-first-run-copied");
    let mut other = studio.home(DESIGN);
    other.app.prefs.welcomed = false;
    other.app.desktop = Desktop::Other;
    other.update(Message::KeyUp(None));
    studio.save(other, "40c-first-run-other");
    let mut never = studio.home(DESIGN);
    never.app.prefs.welcomed = false;
    never.app.cannot_capture = Some(CaptureError::NotOnThisDesktop);
    studio.save(never, "40d-no-capture-here");
    let mut spread = studio.home(DESIGN);
    spread.point_at(1040.0, 440.0);
    spread.settle();
    spread.settle();
    studio.save(spread, "41b-home-spread");
    let mut help = studio.home(DESIGN);
    help.named(Named::F1);
    studio.save(help, "41c-home-help");
    let mut said = studio.home(DESIGN);
    let _ = said.app.warn(OpenError::NotAPicture.message());
    studio.save(said, "41d-home-problem-notice");
    studio.save(studio.home(DESIGN), "41-home");
    studio.save(studio.home(SCREEN), "42-home-1920x1080");

    let mut empty = studio.home(DESIGN);
    empty.app.photos.clear();
    studio.save(empty, "43-home-empty");

    let mut app = studio.app(DESIGN);
    app.stage = Stage::Home {
        problem: Some(t("capture_not_on_this_desktop").to_string()),
    };
    studio.save(studio.bench(app), "44-home-problem");

    let mut app = studio.app(DESIGN);
    app.expect_a_picture();
    studio.save(studio.bench(app), "45-opening");

    let mut dark = studio.home(DESIGN);
    theme(&mut dark, "stellar_blade", "tachy");
    studio.save(dark, "46-home-dark-tachy");
    Prefs::default().apply();
    set_locale_french();

    let mut hover = studio.home(DESIGN);
    hover.named(Named::Tab);
    hover.named(Named::Tab);
    studio.save(hover, "47-home-focus");
}

fn comfort(studio: &Studio) {
    let largest = |bench: &mut Bench| {
        bench.update(Message::Preference(Change::FontSize(FontSize::Large)));
        bench.update(Message::Preference(Change::TextSize(TextSize::XLarge)));
    };
    let back = || {
        Prefs::default().apply();
        set_locale_french();
    };
    let mut bench = studio.main();
    largest(&mut bench);
    studio.save(bench, "50-largest-text");
    let mut bench = studio.home(DESIGN);
    bench.app.prefs.welcomed = false;
    largest(&mut bench);
    studio.save(bench, "51-largest-text-first-run");
    let mut bench = studio.main();
    largest(&mut bench);
    bench.named(Named::F1);
    studio.save(bench, "52-largest-text-help");
    back();

    let mut bench = studio.main();
    bench.update(Message::Preference(Change::DyslexiaFont(true)));
    bench.command("w");
    studio.save(bench, "53-dyslexia-question");
    back();
    let mut bench = studio.home(DESIGN);
    bench.app.prefs.welcomed = false;
    bench.update(Message::Preference(Change::DyslexiaFont(true)));
    studio.save(bench, "54-dyslexia-first-run");
    back();

    let mut bench = studio.main();
    bench.update(Message::Preference(Change::HighContrast(true)));
    studio.save(bench, "55-high-contrast");
    back();

    i18n::set_locale(Locale::En);
    let mut bench = studio.main();
    bench.named(Named::F1);
    studio.save(bench, "56-english-help");
    let mut bench = studio.home(DESIGN);
    bench.app.prefs.welcomed = false;
    bench.update(Message::KeyUp(None));
    studio.save(bench, "57-english-first-run");
    set_locale_french();
}

fn sizes(studio: &Studio) {
    for (width, height, name) in [
        (420.0, 320.0, "60-tiny-420x320"),
        (480.0, 900.0, "61-tall-480x900"),
        (800.0, 600.0, "62-small-800x600"),
        (3440.0, 1440.0, "63-wide-3440x1440"),
    ] {
        let window = Size::new(width, height);
        let bench = studio.design(window, landscape_on(width as u32, height as u32));
        studio.save(bench, name);
    }
    let mut folded = studio.design(Size::new(480.0, 700.0), landscape_on(480, 700));
    folded.update(Message::Sheet(Sheet::Colours));
    studio.save(folded, "64-folded-colours");
    let smallest = || {
        let (width, height) = (420, 320);
        studio.design(crate::ui::look::SMALLEST, landscape_on(width, height))
    };
    let mut question = smallest();
    question.command("w");
    studio.save(question, "66-smallest-question");
    let mut menu = smallest();
    menu.point_at(400.0, 300.0);
    menu.button(mouse::Button::Right, true);
    studio.save(menu, "67-smallest-menu");
    let mut keys = smallest();
    keys.update(Message::ShowKeys);
    studio.save(keys, "68-smallest-preferences");
    let mut small = studio.home(Size::new(420.0, 460.0));
    small.app.prefs.welcomed = false;
    small.update(Message::KeyUp(None));
    studio.save(small, "65-home-420x460");
}

fn preferences(studio: &Studio) {
    let page = |category: usize| {
        let mut bench = studio.main();
        bench.update(Message::TogglePreferences);
        bench.update(Message::Category(category));
        bench
    };
    for (category, name) in [
        (0, "70-preferences-general"),
        (1, "71-preferences-appearance"),
        (2, "71b-preferences-accessibility"),
        (3, "72-preferences-captures"),
        (4, "73-preferences-keys"),
        (5, "74-preferences-about"),
    ] {
        studio.save(page(category), name);
    }
    let mut bench = page(3);
    let _ = bench.app.warn(t_with(
        "preferences_save_failed",
        &[("reason", t("cause_refused"))],
    ));
    studio.save(bench, "72b-preferences-problem");
    let mut bench = page(3);
    theme(&mut bench, "catppuccin", "mocha");
    bench.point_at(700.0, 420.0);
    studio.save(bench, "75-preferences-dark");
    Prefs::default().apply();
    set_locale_french();
    let mut bench = page(3);
    bench.app.window = Size::new(460.0, 640.0);
    let size = Size::new(460.0, 640.0);
    bench.update(Message::Resized(window::Id::unique(), size));
    studio.save(bench, "76-preferences-narrow");
}
