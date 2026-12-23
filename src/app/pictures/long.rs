//! Pictures larger than the window, and bands cut out of them.
//!
//! `PHOTOGENIC_PICTURES=<folder> <test program> --ignored long_pictures`

use super::*;
use crate::engine::document::cuts::Axis;
use crate::engine::document::object::{Dress, Ink};
use crate::engine::document::variants::Trim;
use crate::engine::editor::Editor;
use crate::engine::render::text;
use tiny_skia::Rect;

#[test]
#[ignore = "writes pictures to look at"]
fn long_pictures() {
    in_the_studio("long", |studio| {
        tall(studio);
        cuts(studio);
        scrolling(studio);
    });
}

const PARAGRAPHS: [&str; 4] = [
    "Le phare a été construit en 1862, à la pointe de l’île. Sa lanterne se voit à vingt milles par temps clair, et les bateaux de pêche s’en servent encore pour rentrer le soir.",
    "On y monte par un escalier de deux cent quarante marches. Au troisième palier, une fenêtre donne sur la passe et sur le banc de sable que la marée découvre deux fois par jour.",
    "Le gardien tenait un cahier de ses veilles. Il y notait le vent, la hauteur de la mer et le nom des navires, d’une petite écriture droite qui n’a pas changé en trente ans.",
    "La lampe actuelle date de 1978. Elle consomme moins qu’un four de cuisine et s’allume seule, une demi-heure après le coucher du soleil.",
];

/// An article with its pictures, as long as asked.
pub fn article(width: u32, height: u32) -> RgbaImage {
    // The last part is whole there, and cut here.
    let mut whole = whole_article(width, height + 1000);
    image::imageops::crop(&mut whole, 0, 0, width, height).to_image()
}

fn whole_article(width: u32, height: u32) -> RgbaImage {
    text::load_fonts();
    let mut map = Pixmap::new(width, height).unwrap();
    map.fill(tiny_skia::Color::from_rgba8(250, 250, 247, 255));
    let mut block = |x: f32, y: f32, across: f32, down: f32, [red, green, blue]: [u8; 3]| {
        let mut paint = Paint::default();
        paint.set_color_rgba8(red, green, blue, 255);
        let area = Rect::from_xywh(x, y, across, down).unwrap();
        map.fill_rect(area, &paint, Transform::identity(), None);
    };
    let (margin, column) = (width as f32 * 0.1, width as f32 * 0.8);
    let mut words = Vec::new();
    let mut y = 60.0;
    let mut part = 0_usize;
    while y < height as f32 {
        words.push((format!("{}. Le phare", part + 1), y, Thickness::Thick));
        y += 90.0;
        for paragraph in [part, part + 1] {
            let paragraph = PARAGRAPHS[paragraph % PARAGRAPHS.len()];
            let lines = in_lines(paragraph, (column / 11.4) as usize);
            let height = lines.lines().count() as f32 * 23.4;
            words.push((lines, y, Thickness::Fine));
            y += height + 22.0;
        }
        let shade = (part * 47 % 90) as u8;
        block(margin, y, column, 260.0, [60 + shade, 92, 150 - shade]);
        block(margin, y + 180.0, column, 80.0, [30, 46 + shade / 2, 70]);
        block(margin + column * 0.7, y + 40.0, 70.0, 70.0, [250, 220, 150]);
        y += 310.0;
        part += 1;
    }
    let dark = Ink {
        colour: Colour([40, 44, 48]),
        ..Ink::default()
    };
    let variants = Variants {
        text: Dress::Plain,
        ..Variants::default()
    };
    let mut document = Document::new(to_image(&map), 1.0);
    document.set_edges(false);
    let mut editor = Editor::new(document, Tool::Text, dark, variants);
    for (content, y, thickness) in words {
        editor.set_thickness(thickness);
        editor.press(crate::engine::editor::Pointer {
            at: Point::new(margin, y + thickness.text_size(1.0) / 2.0),
            pixel: 1.0,
            straight: false,
            from_centre: false,
        });
        editor.type_text(&content);
        editor.finish_text();
        // Or the next thickness would be for this one too.
        editor.escape();
    }
    crate::engine::render::flatten(editor.document())
}

/// `words` in lines of so many letters at most.
fn in_lines(words: &str, most: usize) -> String {
    let mut lines = String::new();
    let mut length = 0;
    for word in words.split(' ') {
        let more = word.chars().count() + 1;
        if length + more > most {
            lines.push('\n');
            length = 0;
        } else if length > 0 {
            lines.push(' ');
        }
        lines.push_str(word);
        length += more;
    }
    lines
}

fn opened(studio: &Studio, window: Size, picture: RgbaImage) -> Bench {
    let mut app = studio.app(window);
    app.show(Document::new(Arc::new(picture), 1.0));
    let mut bench = studio.bench(app);
    let load = bench.app.load_photos(false);
    bench.run(load);
    bench.app.start_readable();
    // Any message brings the window up to date.
    bench.update(Message::KeyUp(None));
    bench.settle();
    bench
}

fn tall(studio: &Studio) {
    let bench = opened(studio, DESIGN, article(900, 9000));
    studio.save(bench, "110-tall-picture");
    let mut bench = opened(studio, SCREEN, article(1100, 12_000));
    bench.named(Named::PageDown);
    bench.named(Named::PageDown);
    bench.tool(Tool::Arrow);
    bench.drag(&[(800.0, 300.0), (860.0, 420.0), (1000.0, 500.0)]);
    bench.named(Named::Escape);
    bench.tool(Tool::Mask);
    bench.drag(&[(560.0, 620.0), (900.0, 700.0)]);
    studio.save(bench, "110b-tall-picture-1920x1080");
    let bench = opened(studio, Size::new(420.0, 700.0), article(700, 12_000));
    studio.save(bench, "110c-tall-picture-in-a-narrow-window");
    let article = article(700, 9000);
    let wide = RgbaImage::from_fn(9000, 700, |x, y| *article.get_pixel(y, x));
    let bench = opened(studio, DESIGN, wide);
    studio.save(bench, "110d-wide-picture");
}

fn cut(bench: &mut Bench, trim: Trim) {
    bench.tool(Tool::Crop);
    bench.update(Message::Variant(Variant::Crop(trim)));
    bench.app.notice = None;
}

fn cuts(studio: &Studio) {
    let mut bench = studio.main();
    bench.tool(Tool::Crop);
    bench.tool(Tool::Crop);
    studio.save(bench, "111-variants-crop");

    let mut bench = opened(studio, DESIGN, article(900, 1500));
    bench.tool(Tool::Crop);
    bench.update(Message::Variant(Variant::Crop(Trim::Band)));
    studio.save(bench, "111b-how-to-cut");

    let mut bench = opened(studio, DESIGN, article(900, 5000));
    cut(&mut bench, Trim::Band);
    bench.drag_without_release(&[(420.0, 200.0), (425.0, 300.0), (430.0, 420.0)]);
    studio.save(bench, "112-a-band-closes");

    let mut bench = studio.main();
    cut(&mut bench, Trim::Band);
    bench.drag_without_release(&[(430.0, 350.0), (520.0, 352.0), (610.0, 354.0)]);
    studio.save(bench, "112b-a-band-of-columns-closes");

    let mut bench = studio.main();
    cut(&mut bench, Trim::Band);
    bench.drag(&[(430.0, 350.0), (520.0, 352.0), (610.0, 354.0)]);
    bench.drag(&[(300.0, 400.0), (300.0, 450.0)]);
    bench.app.notice = None;
    bench.tool(Tool::Crop);
    studio.save(bench, "112c-two-joins");

    let mut bench = opened(studio, DESIGN, article(900, 700));
    cut(&mut bench, Trim::Band);
    bench.drag(&[(420.0, 180.0), (425.0, 300.0)]);
    let joins = |bench: &Bench| {
        let cuts = bench.app.desk().unwrap().editor.document().cuts().clone();
        cuts.joins(Axis::Rows).count()
    };
    assert_eq!(joins(&bench), 1);
    bench.update(Message::Tears(false));
    bench.tool(Tool::Crop);
    studio.save(bench, "112d-a-join-without-a-tear");
}

/// What is over the screens while a page is followed.
fn scrolling(studio: &Studio) {
    use crate::engine::scroll::{Missing, Strip, sentences};
    use crate::scrolling::tests::seen;
    use crate::scrolling::{Monitor, Plan, Word};
    use image::imageops::{crop_imm, replace};

    let page = article(900, 4000);
    let screen = |region: Frame, top: u32| {
        let mut screen = (*landscape_on(1920, 1080)).clone();
        let part = crop_imm(&page, 0, top, region.width, region.height).to_image();
        replace(&mut screen, &part, region.x.into(), region.y.into());
        screen
    };
    let strip = |region: Frame, tops: &[u32]| {
        let part = |top| crop_imm(&page, 0, top, region.width, region.height).to_image();
        let mut strip = Strip::new(part(0));
        for top in tops {
            strip.push(part(*top));
        }
        strip
    };
    let monitor = |name: &str| Monitor {
        name: name.to_string(),
        size: SCREEN,
        scale: 1.0,
    };
    let save = |plan: &Plan, index, strip: Option<&Strip>, word, name| {
        let ground = if index == 0 {
            screen(plan.region, 1800)
        } else {
            (*landscape_on(1920, 1080)).clone()
        };
        let marks = seen(plan, index, strip, word);
        let mut pixels = layer::paint(Some(&ground), 1920, &marks, 0..1080);
        for pixel in pixels.as_chunks_mut::<4>().0 {
            pixel.swap(0, 2);
        }
        studio.write(Size::new(1920, 1080), pixels, name);
    };
    let beside = Plan {
        region: Frame::new(420, 90, 900, 900),
        monitors: vec![monitor("DP-1"), monitor("DP-2")],
    };
    let first = strip(beside.region, &[]);
    save(&beside, 0, Some(&first), Word::Start, "120-scroll-start");
    let some = strip(beside.region, &[300, 700, 1100, 1500, 1800]);
    save(&beside, 0, Some(&some), Word::Going, "120b-scroll-going");
    save(&beside, 0, Some(&some), Word::Lost, "120c-scroll-too-fast");
    save(&beside, 0, Some(&some), Word::Sure, "120i-scroll-give-up");
    let gap = strip(beside.region, &[300, 1900, 1900, 1900, 1900, 2300]);
    save(&beside, 0, Some(&gap), Word::Gap, "120d-scroll-with-a-gap");
    let at_the_right = Plan {
        region: Frame::new(1000, 90, 900, 900),
        ..beside.clone()
    };
    save(
        &at_the_right,
        0,
        Some(&some),
        Word::Going,
        "120e-scroll-at-the-right",
    );
    let wide = Plan {
        region: Frame::new(0, 160, 1920, 920),
        ..beside.clone()
    };
    let page_wide = Strip::new((*landscape_on(1920, 920)).clone());
    save(&wide, 0, Some(&page_wide), Word::Gap, "120f-scroll-above");
    save(
        &wide,
        0,
        Some(&page_wide),
        Word::Sure,
        "120j-scroll-give-up-above",
    );
    let whole = Plan {
        region: Frame::new(0, 0, 1920, 1080),
        ..beside.clone()
    };
    save(
        &whole,
        1,
        Some(&page_wide),
        Word::Going,
        "120g-scroll-on-the-other-screen",
    );
    let alone = Plan {
        monitors: vec![monitor("DP-1")],
        ..whole
    };
    save(&alone, 0, None, Word::Start, "120h-scroll-said-before");

    i18n::set_locale(Locale::En);
    save(&beside, 0, Some(&some), Word::Going, "123-readme-scroll");
    set_locale_french();

    // The choice of what scrolls, then the strip in the editor.
    let mut app = studio.app(SCREEN);
    let ground = Arc::new(screen(Frame::new(420, 90, 900, 900), 0));
    let capture = frozen(ground, &[Frame::new(420, 90, 900, 900)]);
    drop(app.begin(Start::Choice(capture, None)));
    let mut bench = studio.bench(app);
    bench.point_at(700.0, 400.0);
    studio.save(bench, "121-choice-with-scroll");
    let mut app = studio.app(SCREEN);
    let ground = Arc::new(screen(Frame::new(420, 90, 900, 900), 0));
    let capture = frozen(ground, &[Frame::new(420, 90, 900, 900)]);
    drop(app.begin(Start::Choice(capture, None)));
    let mut bench = studio.bench(app);
    bench.point_at(700.0, 400.0);
    bench.write("s");
    studio.save(bench, "121b-choice-of-what-scrolls");
    let missing = [Missing::Rest, Missing::Gaps];
    let said = format!("{} {}", sentences(&missing), t("scroll_cut_them"));
    let gap = gap.finish();
    for (window, name) in [
        (SCREEN, "122-strip-with-a-gap"),
        (DESIGN, "122b-all-that-is-missing"),
        (Size::new(420.0, 700.0), "122c-all-that-is-missing-narrow"),
    ] {
        let mut bench = opened(studio, window, gap.clone());
        bench.named(Named::PageDown);
        if window != SCREEN {
            drop(bench.app.say_for(said.clone(), LONG_NOTICE));
        }
        studio.save(bench, name);
    }
}
