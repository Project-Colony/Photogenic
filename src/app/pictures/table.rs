//! The table of all the photos, and what else becomes of a photo.
//!
//! `PHOTOGENIC_PICTURES=<folder> <test program> --ignored table_pictures`

use super::*;
use crate::app::leftover::Earlier;
use crate::engine::negative::Drawer;
use crate::engine::negative::tests::drawn;
use crate::engine::unfinished;

#[test]
#[ignore = "writes pictures to look at"]
fn table_pictures() {
    in_the_studio("table", |studio| {
        let months = months();
        the_table(studio, &months);
        finding(studio, &months);
        the_bin(studio, &months);
        the_pile(studio, &months);
        questions(studio);
        keeping(studio);
        from_the_table(studio);
        readme(studio, &months);
    });
}

/// Three months of captures, as a tool that names them by their time writes
/// them.
fn months() -> Folder {
    let folder = Folder::new("months");
    let today = ZonedDateTime::now();
    let programs = ["firefox", "kitty", "blender", "dolphin", "steam"];
    let mut number = 0_u32;
    for (days, count) in [
        (0, 7),
        (1, 12),
        (2, 3),
        (5, 9),
        (9, 1),
        (26, 14),
        (27, 5),
        (40, 8),
        (61, 22),
    ] {
        let day = today.checked_sub(i64::from(days).days()).unwrap();
        for rank in 0..count {
            number += 1;
            let program = programs[(number as usize * 7) % programs.len()];
            let hour = 9 + i8::try_from(rank / 3).unwrap();
            let minute = i8::try_from((rank * 17) % 60).unwrap();
            let taken = day.with().time(time(hour, minute, 4, 0)).build().unwrap();
            let name = format!("{}-{program}.png", taken.strftime("%Y-%m-%d-%H%M%S"));
            sample(number).save(folder.0.join(name)).unwrap();
        }
    }
    folder
}

/// A picture that looks like something, another one for each number.
fn sample(number: u32) -> RgbaImage {
    if number.is_multiple_of(5) {
        return (*white_page(480 + number * 3, 320)).clone();
    }
    let mut picture = (*landscape(0.42)).clone();
    let turn = number as f32 * 0.9;
    let tint = [turn.sin(), (turn + 2.1).sin(), (turn + 4.2).sin()];
    let tint = tint.map(|share| 0.75 + 0.25 * share);
    let is_window = number.is_multiple_of(3);
    for (x, y, pixel) in picture.enumerate_pixels_mut() {
        let is_title = is_window && y < 18;
        let is_line = is_window && x > 24 && x < 90 + (y / 16 * 53) % 260 && y % 16 < 5;
        if is_window {
            pixel.0 = [30, 34, 40, 255];
        }
        for (channel, tint) in pixel.0.iter_mut().zip(tint) {
            let light = f32::from(*channel) * tint;
            *channel = if is_title || is_line {
                (210.0 * tint) as u8
            } else {
                light as u8
            };
        }
    }
    picture
}

fn laid(studio: &Studio, months: &Folder, window: Size) -> Bench {
    let mut app = studio.app(window);
    app.prefs.captures.folder = Some(months.0.clone());
    let mut bench = studio.bench(app);
    let open = bench.app.open_table();
    bench.run(open);
    bench.update(Message::KeyUp(None));
    bench
}

fn the_table(studio: &Studio, months: &Folder) {
    studio.save(laid(studio, months, DESIGN), "90-table");
    studio.save(laid(studio, months, SCREEN), "91-table-1920x1080");
    let mut bench = laid(studio, months, SCREEN);
    bench.named(Named::PageDown);
    bench.named(Named::PageDown);
    bench.settle();
    studio.save(bench, "91b-table-scrolled");

    let mut bench = laid(studio, months, SCREEN);
    bench.point_at(620.0, 330.0);
    studio.save(bench, "92-table-pointed-at");
    let mut bench = laid(studio, months, SCREEN);
    for (x, y) in [(500.0, 300.0), (900.0, 300.0), (700.0, 500.0)] {
        bench.hold(iced::keyboard::Modifiers::COMMAND);
        bench.click(x, y);
    }
    bench.hold(iced::keyboard::Modifiers::empty());
    studio.save(bench, "93-table-chosen");
    let mut bench = laid(studio, months, DESIGN);
    bench.named(Named::ArrowRight);
    bench.named(Named::ArrowRight);
    studio.save(bench, "93b-table-one-with-the-keys");

    for (family, variant, name) in [
        ("catppuccin", "mocha", "94-table-dark-mocha"),
        ("stellar_blade", "tachy", "94b-table-tachy"),
        ("catppuccin", "latte", "94c-table-latte"),
    ] {
        let mut bench = laid(studio, months, DESIGN);
        theme(&mut bench, family, variant);
        studio.save(bench, name);
        Prefs::default().apply();
        set_locale_french();
    }
    for (width, height, name) in [
        (420.0, 320.0, "95-table-420x320"),
        (480.0, 900.0, "95b-table-480x900"),
        (2560.0, 1440.0, "95c-table-2560x1440"),
    ] {
        studio.save(laid(studio, months, Size::new(width, height)), name);
    }
    let mut bench = laid(studio, months, DESIGN);
    bench.update(Message::Preference(Change::FontSize(FontSize::Large)));
    bench.update(Message::Preference(Change::TextSize(TextSize::XLarge)));
    bench.update(Message::Preference(Change::HighContrast(true)));
    studio.save(bench, "95d-table-largest-text");
    Prefs::default().apply();
    set_locale_french();

    let empty = Folder::new("no-photos");
    let mut app = studio.app(DESIGN);
    app.prefs.captures.folder = Some(empty.0.clone());
    app.show(Document::new(landscape(1.0), 1.0));
    let mut bench = studio.bench(app);
    bench.write("g");
    studio.save(bench, "95e-table-empty");
}

fn finding(studio: &Studio, months: &Folder) {
    let mut bench = laid(studio, months, SCREEN);
    bench.write("steam");
    bench.named(Named::ArrowDown);
    bench.settle();
    studio.save(bench, "96-table-found");
    let mut bench = laid(studio, months, DESIGN);
    bench.write("chrome");
    studio.save(bench, "96b-table-nothing-found");
    for (window, name) in [
        (DESIGN, "96c-table-help"),
        (Size::new(480.0, 640.0), "96d-table-help-narrow"),
    ] {
        let mut bench = laid(studio, months, window);
        bench.named(Named::F1);
        studio.save(bench, name);
    }
}

fn the_bin(studio: &Studio, months: &Folder) {
    let mut bench = laid(studio, months, DESIGN);
    bench.named(Named::ArrowRight);
    bench.hold(iced::keyboard::Modifiers::SHIFT);
    for _ in 0..13 {
        bench.named(Named::ArrowRight);
    }
    bench.hold(iced::keyboard::Modifiers::empty());
    bench.named(Named::Delete);
    studio.save(bench, "97-bin-question");
    let mut bench = laid(studio, months, DESIGN);
    let words = format!("{} {}", t("binned_one"), t("binned_undo"));
    let _ = bench.app.say(words.replace("{keys}", "Ctrl+Z"));
    studio.save(bench, "97b-bin-done");
    let mut bench = laid(studio, months, DESIGN);
    bench.command("a");
    bench.write("p");
    studio.save(bench, "97c-too-many-for-the-screen");
}

/// The pile with work left by a program that has stopped, and a long folder.
fn the_pile(studio: &Studio, months: &Folder) {
    let session = Folder::new("session");
    let work = unfinished::Bench::new(&session.0).unwrap();
    work.write(&drawn()).unwrap();
    drop(work);
    let with_work = || {
        let mut bench = studio.main();
        bench.app.prefs.captures.folder = Some(months.0.clone());
        bench.app.session_folder = Some(session.0.clone());
        let load = bench.app.load_photos(false);
        bench.run(load);
        // The one of this window would clear the folder.
        bench.app.session_folder = None;
        bench
    };
    studio.save(with_work(), "98-pile-unfinished");
    let mut spread = with_work();
    spread.point_at(1040.0, 440.0);
    spread.settle();
    spread.settle();
    studio.save(spread, "98b-pile-spread");
    let mut carried = with_work();
    carried.point_at(1040.0, 440.0);
    carried.settle();
    carried.settle();
    carried.drag_without_release(&[(900.0, 356.0), (700.0, 250.0), (560.0, 200.0)]);
    studio.save(carried, "98c-photo-carried");
}

fn questions(studio: &Studio) {
    let first = |copied: bool, file: bool| {
        let mut bench = studio.main();
        let plain = Arc::new(Document::new(landscape(1.5), 1.5));
        let path = studio.folder.0.join("5.png");
        let files = file.then_some(Some(path));
        for file in files.into_iter().chain(copied.then_some(None)) {
            bench.app.earlier.push(Earlier {
                file,
                document: plain.clone(),
            });
        }
        bench.named(Named::Enter);
        bench
    };
    studio.save(first(false, true), "99-first-photo-question");
    studio.save(first(true, true), "99b-first-photo-and-copy");
    studio.save(first(true, false), "99c-first-copy-only");
    // Both files were there before the mask, and are kept since.
    let mut bench = first(false, true);
    let mut leftover = match &bench.app.sheet {
        Some(Sheet::Leftover(leftover)) => (**leftover).clone(),
        _ => panic!("a question"),
    };
    leftover.files.push(studio.folder.0.join("4.png"));
    leftover.way = None;
    bench.app.sheet = Some(Sheet::Leftover(Arc::new(leftover)));
    studio.save(bench, "99e-first-photos-at-the-end");
    let mut bench = first(true, true);
    bench.update(Message::Resized(
        window::Id::unique(),
        Size::new(420.0, 320.0),
    ));
    studio.save(bench, "99d-first-photo-smallest");

    let framed = |window: Size, picture: Arc<RgbaImage>| {
        let mut bench = studio.design(window, picture);
        bench.hold(iced::keyboard::Modifiers::ALT);
        bench.named(Named::Enter);
        bench.hold(iced::keyboard::Modifiers::empty());
        bench
    };
    studio.save(framed(DESIGN, landscape(1.5)), "100-as-a-photo");
    let mut bench = framed(SCREEN, landscape_on(1920, 1080));
    bench.update(Message::TypeCaption(
        "Coucher de soleil sur Matsu".to_string(),
    ));
    studio.save(bench, "100b-as-a-photo-1920x1080");
    let small = framed(Size::new(420.0, 320.0), landscape_on(420, 320));
    studio.save(small, "100c-as-a-photo-smallest");

    // The photo as it is sent.
    let bench = studio.main();
    let document = bench.app.desk().unwrap().editor.document().snapshot();
    studio.renderer.replace(Some(bench.renderer));
    let finished = crate::engine::render::flatten(&document);
    use crate::engine::render::card;
    let unit = card::unit_for(finished.dimensions());
    let photo = card::card(&finished, "Coucher de soleil", colony_ui::ui_font(), unit);
    photo
        .save(studio.pictures.join("100d-photo-sent.png"))
        .unwrap();
}

fn keeping(studio: &Studio) {
    let mut bench = studio.main();
    bench.update(Message::TogglePreferences);
    bench.update(Message::Category(3));
    bench.app.window = SCREEN;
    bench.app.prefs.captures.others = vec!["/home/ada/Images/Screenshots".into()];
    bench.app.drawer_size = Some((42, 61_300_000));
    bench.update(Message::Resized(window::Id::unique(), SCREEN));
    studio.save(bench, "101-preferences-captures");
    let mut bench = studio.main();
    bench.update(Message::TogglePreferences);
    bench.update(Message::Category(3));
    bench.app.drawer_size = Some((42, 61_300_000));
    bench.update(Message::AskToErase(true));
    bench.update(Message::Resized(window::Id::unique(), SCREEN));
    studio.save(bench, "101b-preferences-erase");
    let mut bench = studio.main();
    bench.app.desktop = crate::shortcuts::Desktop::HyprlandLua;
    bench.app.cannot_capture = None;
    bench.update(Message::ShowKeys);
    bench.update(Message::Resized(window::Id::unique(), SCREEN));
    studio.save(bench, "101c-preferences-keys");
    let mut bench = studio.main();
    bench.update(Message::Sheet(Sheet::Endings));
    studio.save(bench, "102-endings");
}

/// A photo that was drawn on: found again, changed, and back to the table.
fn from_the_table(studio: &Studio) {
    let folder = Folder::new("changeable-photos");
    let drawer = Drawer::new(folder.0.join("negatives"));
    let with_drawer = || {
        let mut app = studio.app(DESIGN);
        app.prefs.captures.folder = Some(folder.0.clone());
        app.drawer = Some(drawer.clone());
        app
    };
    let path = folder.0.join("2026-12-23-101500-firefox.png");
    let document = drawn();
    crate::engine::render::flatten(&document)
        .save(&path)
        .unwrap();
    drawer.keep(&path, &document).unwrap();
    let mut bench = studio.bench(with_drawer());
    let open = bench.app.open_table();
    bench.run(open);
    bench.point_at(250.0, 200.0);
    studio.save(bench, "104-can-be-changed");

    let mut bench = studio.bench(with_drawer());
    let open = bench.app.open_table();
    bench.run(open);
    bench.named(Named::Home);
    bench.named(Named::Enter);
    let _ = bench.app.say(t("negative_partly").to_string());
    bench.tool(Tool::Arrow);
    bench.drag(&[(300.0, 200.0), (380.0, 260.0), (460.0, 280.0)]);
    bench.named(Named::Escape);
    bench.named(Named::Escape);
    studio.save(bench, "105-back-to-the-table");

    let mut bench = studio.main();
    let _ = bench.app.say(t("negative_partly").to_string());
    studio.save(bench, "106-partly-in-the-picture");
}

fn readme(studio: &Studio, months: &Folder) {
    i18n::set_locale(Locale::En);
    let mut bench = laid(studio, months, DESIGN);
    for _ in 0..2 {
        bench.named(Named::ArrowRight);
    }
    bench.named(Named::Space);
    studio.save(bench, "103-readme-table");
    set_locale_french();
}
