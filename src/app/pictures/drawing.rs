//! The variants of the tools, what is selected, and the bar that steps aside.
//!
//! `PHOTOGENIC_PICTURES=<folder> <test program> --ignored drawing_pictures`

use super::*;
use crate::engine::document::area::Kind;
use crate::engine::document::arrow::Heads;
use crate::engine::document::badge::Count;
use crate::engine::document::object::{Cover, Dress};

#[test]
#[ignore = "writes pictures to look at"]
fn drawing_pictures() {
    in_the_studio("drawing", |studio| {
        capsules(studio);
        variants(studio);
        selection(studio);
        the_bar(studio);
        out_of_the_way(studio);
        help_and_preferences(studio);
        readme(studio);
    });
}

fn colour(name: &str) -> Message {
    let found = Colour::choices().find(|(key, _)| *key == name);
    Message::Colour(found.expect("a colour of the bar").1)
}

fn blank_page(studio: &Studio, picture: Arc<RgbaImage>) -> Bench {
    let mut app = studio.app(DESIGN);
    app.show(Document::new(picture, 1.0));
    studio.bench(app)
}

/// Draws with a variant, then lets go of it.
fn draw(bench: &mut Bench, tool: Tool, variant: Variant, path: &[(f32, f32)]) {
    bench.tool(tool);
    bench.update(Message::Variant(variant));
    bench.drag(path);
    bench.named(Named::Escape);
}

fn write(bench: &mut Bench, dress: Dress, at: (f32, f32), words: &str) {
    bench.tool(Tool::Text);
    bench.update(Message::Variant(Variant::Text(dress)));
    bench.click(at.0, at.1);
    bench.write(words);
    bench.named(Named::Escape);
    bench.named(Named::Escape);
}

fn capsules(studio: &Studio) {
    for (tool, name) in [
        (Tool::Arrow, "70-variants-arrow"),
        (Tool::Rectangle, "70b-variants-rectangle"),
        (Tool::Text, "70c-variants-text"),
        (Tool::Mask, "70d-variants-mask"),
    ] {
        let mut bench = studio.main();
        bench.tool(Tool::Move);
        bench.tool(tool);
        bench.tool(tool);
        studio.save(bench, name);
    }
    let mut bench = studio.main();
    bench.tool(Tool::Number);
    bench.click(300.0, 330.0);
    bench.tool(Tool::Number);
    studio.save(bench, "70e-variants-number-with-its-value");

    let mut bench = studio.main();
    bench.tool(Tool::Rectangle);
    bench.update(Message::Variant(Variant::Area(Kind::CallOut)));
    bench.drag(&[(740.0, 260.0), (780.0, 280.0), (830.0, 330.0)]);
    bench.tool(Tool::Rectangle);
    studio.save(bench, "70f-variants-call-out-with-its-size");
}

/// Every variant, on a page and on the landscape.
fn variants(studio: &Studio) {
    for (picture, name) in [
        (white_page(1160, 560), "71-every-variant-on-a-page"),
        (landscape(1.0), "71b-every-variant-on-the-landscape"),
        (dark_page(1160, 560), "71c-every-variant-on-a-dark-page"),
    ] {
        let mut bench = blank_page(studio, picture);
        let red = colour("settings_accent_red");
        bench.update(red.clone());
        for (index, heads) in [Heads::End, Heads::Both, Heads::None]
            .into_iter()
            .enumerate()
        {
            let y = 110.0 + 50.0 * index as f32;
            let path = [(60.0, y), (110.0, y - 26.0), (170.0, y - 26.0), (230.0, y)];
            draw(&mut bench, Tool::Arrow, Variant::Arrow(heads), &path);
        }
        for (index, kind) in [Kind::Outline, Kind::Full, Kind::Ellipse]
            .into_iter()
            .enumerate()
        {
            let x = 280.0 + 140.0 * index as f32;
            let path = [(x, 80.0), (x + 60.0, 100.0), (x + 110.0, 150.0)];
            draw(&mut bench, Tool::Rectangle, Variant::Area(kind), &path);
        }
        bench.update(Message::Colour(Colour::WHITE));
        let marker = Variant::Area(Kind::Highlight);
        draw(
            &mut bench,
            Tool::Rectangle,
            marker,
            &[(280.0, 186.0), (400.0, 192.0), (520.0, 183.0)],
        );
        bench.update(colour("settings_accent_green"));
        draw(
            &mut bench,
            Tool::Rectangle,
            marker,
            &[(280.0, 212.0), (400.0, 215.0), (460.0, 212.0)],
        );
        bench.update(red.clone());
        draw(
            &mut bench,
            Tool::Rectangle,
            marker,
            &[(280.0, 240.0), (400.0, 255.0), (480.0, 290.0)],
        );
        let copy = Variant::Area(Kind::CallOut);
        draw(
            &mut bench,
            Tool::Rectangle,
            copy,
            &[(720.0, 100.0), (740.0, 110.0), (790.0, 135.0)],
        );
        for (index, dress) in [Dress::Plain, Dress::Outline, Dress::Pill]
            .into_iter()
            .enumerate()
        {
            let y = 230.0 + 55.0 * index as f32;
            write(&mut bench, dress, (60.0, y), "Été là-bas");
        }
        bench.update(Message::Colour(Colour::WHITE));
        for (index, dress) in [Dress::Plain, Dress::Outline, Dress::Pill]
            .into_iter()
            .enumerate()
        {
            let y = 330.0 + 45.0 * index as f32;
            write(&mut bench, dress, (300.0, y), "Blanc");
        }
        for (index, count) in [Count::Digits, Count::Small, Count::Capital]
            .into_iter()
            .enumerate()
        {
            let y = 330.0 + 50.0 * index as f32;
            bench.update(colour(
                [
                    "settings_accent_green",
                    "settings_accent_blue",
                    "colour_white",
                ][index],
            ));
            bench.tool(Tool::Number);
            bench.update(Message::Variant(Variant::Number(count)));
            for step in 0..3 {
                bench.click(520.0 + 60.0 * step as f32, y);
            }
            bench.named(Named::Escape);
        }
        let covers = [Cover::Squares, Cover::Block];
        for (index, cover) in covers.into_iter().enumerate() {
            let x = 740.0 + 160.0 * index as f32;
            let path = [(x, 330.0), (x + 60.0, 350.0), (x + 130.0, 375.0)];
            draw(&mut bench, Tool::Mask, Variant::Mask(cover), &path);
        }
        studio.save(bench, name);
    }

    let mut bench = studio.main();
    let light = Variant::Area(Kind::Spotlight);
    draw(
        &mut bench,
        Tool::Rectangle,
        light,
        &[(480.0, 110.0), (600.0, 200.0), (860.0, 380.0)],
    );
    draw(
        &mut bench,
        Tool::Rectangle,
        light,
        &[(60.0, 260.0), (100.0, 300.0), (240.0, 390.0)],
    );
    bench.click(870.0, 60.0);
    studio.save(bench, "72-two-spotlights");
}

fn dark_page(width: u32, height: u32) -> Arc<RgbaImage> {
    let mut page = (*white_page(width, height)).clone();
    for pixel in page.pixels_mut() {
        for channel in &mut pixel.0[..3] {
            *channel = 24 + (255 - *channel) / 255 * 8 + (255 - *channel) / 2;
        }
    }
    Arc::new(page)
}

fn selection(studio: &Studio) {
    let mut bench = studio.main();
    bench.update(colour("settings_accent_green"));
    bench.tool(Tool::Number);
    bench.drag(&[
        (300.0, 340.0),
        (360.0, 300.0),
        (440.0, 290.0),
        (500.0, 320.0),
    ]);
    studio.save(bench, "73-arrow-pulled-from-a-number");

    let mut bench = studio.main();
    bench.tool(Tool::Move);
    bench.drag_without_release(&[(480.0, 100.0), (600.0, 200.0), (790.0, 300.0)]);
    studio.save(bench, "74-frame-that-selects");

    let mut bench = studio.main();
    bench.command("a");
    studio.save(bench, "74b-everything-selected");

    let mut bench = studio.main();
    bench.tool(Tool::Text);
    bench.click(500.0, 300.0);
    bench.write("Un texte long qui va à la ligne tout seul");
    bench.named(Named::Escape);
    let right = bench.app.desk().unwrap().editor.handles()[1].1;
    bench.drag(&[
        (right.x / 1.5 - 1.0, right.y / 1.5),
        (760.0, 300.0),
        (740.0, 300.0),
    ]);
    studio.save(bench, "75-text-cut-at-its-width");

    let mut bench = studio.main();
    bench.tool(Tool::Text);
    bench.update(Message::Variant(Variant::Text(Dress::Pill)));
    bench.click(150.0, 260.0);
    bench.write("Ici, là où ça coince");
    studio.save(bench, "75b-typing-on-a-colour");

    let mut bench = studio.main();
    bench.tool(Tool::Rectangle);
    bench.update(Message::Variant(Variant::Area(Kind::CallOut)));
    bench.drag(&[(740.0, 260.0), (780.0, 280.0), (830.0, 330.0)]);
    studio.save(bench, "76-call-out-selected");

    let mut bench = studio.main();
    bench.tool(Tool::Move);
    bench.point_at(640.0, 187.0);
    bench.button(mouse::Button::Right, true);
    studio.save(bench, "77-menu-of-an-object");
}

fn the_bar(studio: &Studio) {
    let mut bench = studio.main();
    bench.tool(Tool::Crop);
    bench.drag(&[(250.0, 160.0), (500.0, 300.0), (900.0, 490.0)]);
    studio.save(bench, "78-bar-at-the-top");

    let mut app = studio.app(Size::new(860.0, 560.0));
    app.show(Document::new(landscape(1.0), 1.0));
    let mut bench = studio.bench(app);
    let load = bench.app.load_photos(false);
    bench.run(load);
    bench.tool(Tool::Rectangle);
    bench.tool(Tool::Rectangle);
    studio.save(bench, "79-colours-in-one-dot");

    let mut app = studio.app(Size::new(420.0, 700.0));
    app.show(Document::new(landscape(1.0), 1.0));
    let mut bench = studio.bench(app);
    bench.tool(Tool::Rectangle);
    bench.tool(Tool::Rectangle);
    studio.save(bench, "79b-variants-in-a-narrow-window");
}

/// What opens beside the bar, and what is under the hand.
fn out_of_the_way(studio: &Studio) {
    let mut bench = studio.main();
    bench.tool(Tool::Text);
    bench.click(400.0, 400.0);
    bench.write("Sous la capsule");
    bench.tool(Tool::Text);
    studio.save(bench, "83-capsule-beside-a-text");

    let mut bench = studio.main();
    bench.tool(Tool::Text);
    bench.update(Message::Variant(Variant::Text(Dress::Pill)));
    bench.click(940.0, 300.0);
    bench.write("Tout au bord");
    studio.save(bench, "83b-a-text-above-the-photos");

    // An ellipse that was chosen, with another variant and colour for the next.
    let mut bench = studio.main();
    bench.update(colour("settings_accent_red"));
    draw(
        &mut bench,
        Tool::Rectangle,
        Variant::Area(Kind::Ellipse),
        &[(300.0, 120.0), (350.0, 160.0), (450.0, 230.0)],
    );
    bench.update(Message::Variant(Variant::Area(Kind::Outline)));
    bench.update(colour("settings_accent_green"));
    bench.point_at(375.0, 120.0);
    bench.button(mouse::Button::Right, true);
    bench.named(Named::Escape);
    bench.tool(Tool::Rectangle);
    studio.save(bench, "84-capsule-of-a-chosen-ellipse");

    // A frame, then the marker: two objects.
    let mut bench = blank_page(studio, white_page(1160, 560));
    bench.update(colour("settings_accent_red"));
    bench.tool(Tool::Rectangle);
    bench.drag(&[(300.0, 180.0), (400.0, 200.0), (560.0, 260.0)]);
    bench.tool(Tool::Rectangle);
    bench.click(438.0 + 24.0, 410.0);
    bench.drag(&[(300.0, 320.0), (400.0, 322.0), (700.0, 320.0)]);
    studio.save(bench, "85-frame-then-marker");

    // A page beside a dark window: the marker, and a detail in the middle.
    let (page, dark) = (white_page(1160, 560), dark_page(1160, 560));
    let both = RgbaImage::from_fn(1160, 560, |x, y| {
        *if x < 580 { &page } else { &dark }.get_pixel(x, y)
    });
    let mut bench = blank_page(studio, Arc::new(both));
    let marker = Variant::Area(Kind::Highlight);
    for (index, name) in [
        "colour_white",
        "settings_accent_green",
        "settings_accent_red",
    ]
    .into_iter()
    .enumerate()
    {
        bench.update(colour(name));
        let y = 90.0 + 40.0 * index as f32;
        let path = [(300.0, y), (500.0, y), (860.0 - 120.0 * index as f32, y)];
        draw(&mut bench, Tool::Rectangle, marker, &path);
    }
    bench.update(Message::Colour(Colour::WHITE));
    let all = [(100.0, 200.0), (300.0, 230.0), (660.0, 270.0)];
    draw(&mut bench, Tool::Rectangle, marker, &all);
    bench.update(colour("settings_accent_red"));
    bench.tool(Tool::Rectangle);
    bench.update(Message::Variant(Variant::Area(Kind::CallOut)));
    bench.drag(&[(470.0, 310.0), (500.0, 330.0), (680.0, 440.0)]);
    studio.save(bench, "86-marker-on-two-grounds");

    // The largest letters.
    let mut bench = studio.main();
    bench.update(Message::Preference(Change::TextSize(
        TextSize::ALL[TextSize::ALL.len() - 1],
    )));
    bench.tool(Tool::Rectangle);
    bench.update(Message::Variant(Variant::Area(Kind::CallOut)));
    bench.drag(&[(440.0, 260.0), (460.0, 280.0), (500.0, 300.0)]);
    bench.tool(Tool::Rectangle);
    studio.save(bench, "87-largest-capsule");
    Prefs::default().apply();
    set_locale_french();

    let mut app = studio.app(Size::new(1920.0, 1080.0));
    app.show(Document::new(landscape_on(1920, 1080), 1.0));
    let mut bench = studio.bench(app);
    bench.update(Message::Thickness(Thickness::Thick));
    bench.point_at(960.0, 500.0);
    studio.save(bench, "88-thick-line-on-a-large-screen");
}

/// The one of the README.
fn readme(studio: &Studio) {
    i18n::set_locale(Locale::En);
    let mut app = studio.app(DESIGN);
    app.scale_factor = 1.5;
    app.show(Document::new(landscape(1.5), 1.5));
    let mut bench = studio.bench(app);
    let load = bench.app.load_photos(false);
    bench.run(load);
    bench.update(colour("settings_accent_green"));
    bench.tool(Tool::Number);
    bench.drag(&[
        (520.0, 130.0),
        (600.0, 140.0),
        (680.0, 190.0),
        (735.0, 250.0),
    ]);
    bench.click(120.0, 130.0);
    write(&mut bench, Dress::Pill, (160.0, 130.0), "Two peaks");
    bench.update(Message::Colour(Colour::WHITE));
    bench.tool(Tool::Rectangle);
    bench.update(Message::Variant(Variant::Area(Kind::CallOut)));
    bench.drag(&[(430.0, 215.0), (460.0, 230.0), (510.0, 262.0)]);
    let copy = bench.app.desk().unwrap().editor.handles()[8].1;
    let copy = (copy.x / 1.5, copy.y / 1.5);
    bench.drag(&[copy, (300.0, 280.0), (235.0, 262.0)]);
    bench.tool(Tool::Rectangle);
    studio.save(bench, "82-readme-variants");
    set_locale_french();
}

fn help_and_preferences(studio: &Studio) {
    for (locale, name) in [(Locale::Fr, "80-help"), (Locale::En, "80b-help-in-english")] {
        i18n::set_locale(locale);
        let mut bench = studio.main();
        bench.named(Named::F1);
        studio.save(bench, name);
    }
    set_locale_french();
    let mut bench = studio.main();
    bench.app.window.height = 900.0;
    bench.update(Message::TogglePreferences);
    bench.update(Message::Category(3));
    studio.save(bench, "81-preferences-drawing");
}
