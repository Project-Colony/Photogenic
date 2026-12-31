//! Pages that are made up, seen through a small screen, and compared with what
//! comes out.

mod lists;

use super::*;
use image::Rgba;
use image::imageops::{crop_imm, replace, rotate90, rotate270};

const WIDTH: u32 = 260;
const SCREEN: u32 = 220;

/// Numbers that are the same at each run.
struct Dice(u64);

impl Dice {
    fn below(&mut self, limit: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % limit
    }
}

/// Lines of words of any length, 9 pixels high and 16 from one to the next.
fn page_of(width: u32, height: u32, seed: u64) -> RgbaImage {
    let mut dice = Dice(seed * 0x9E37_79B9 + 1);
    let mut page = RgbaImage::from_pixel(width, height, Rgba([248, 248, 246, 255]));
    for top in (4..height.saturating_sub(12)).step_by(16) {
        let end = width - dice.below(u64::from(width) / 2) as u32;
        let mut x = 12;
        while x + 4 < end {
            let letter = 3 + dice.below(5) as u32;
            let (from, to) = (dice.below(4) as u32, 6 + dice.below(4) as u32);
            let ink = 30 + dice.below(60) as u8;
            for (x, y) in
                (x..(x + letter - 1).min(width)).flat_map(|x| (from..to).map(move |y| (x, y)))
            {
                page.put_pixel(x, top + y, Rgba([ink, ink, ink + 20, 255]));
            }
            x += letter + if dice.below(6) == 0 { 6 } else { 0 };
        }
    }
    page
}

fn seen(page: &RgbaImage, top: u32) -> RgbaImage {
    crop_imm(page, 0, top, page.width(), SCREEN).to_image()
}

/// What comes out when the page is seen from each of these places.
fn scrolled(places: impl IntoIterator<Item = u32>, screen: impl Fn(u32) -> RgbaImage) -> Strip {
    let mut places = places.into_iter();
    let mut strip = Strip::new(screen(places.next().unwrap()));
    for place in places {
        strip.push(screen(place));
    }
    strip
}

#[track_caller]
fn assert_same(strip: Strip, page: &RgbaImage) {
    let size = strip.size();
    let picture = strip.finish();
    assert_eq!(picture.dimensions(), size);
    if picture == *page {
        return;
    }
    if let Some(folder) = std::env::var_os("PHOTOGENIC_PICTURES") {
        let folder = std::path::PathBuf::from(folder);
        picture.save(folder.join("strip-is.png")).unwrap();
        page.save(folder.join("strip-wanted.png")).unwrap();
    }
    assert_eq!(picture.dimensions(), page.dimensions());
    let mut rows = picture.rows().zip(page.rows()).enumerate();
    let first = rows.find(|(_, (a, b))| !a.clone().eq(b.clone()));
    panic!("the row {:?} is not the same", first.map(|(row, _)| row));
}

fn part(page: &RgbaImage, top: u32, bottom: u32) -> RgbaImage {
    crop_imm(page, 0, top, page.width(), bottom - top).to_image()
}

#[test]
fn a_page_comes_out_as_it_is() {
    let page = page_of(WIDTH, 1500, 1);
    let places = [
        0, 1, 4, 30, 31, 90, 170, 300, 305, 420, 560, 700, 830, 960, 1100, 1280,
    ];
    let strip = scrolled(places, |top| seen(&page, top));
    assert_eq!((strip.way(), strip.gaps()), (Way::Down, 0));
    assert_same(strip, &page);
}

#[test]
fn going_back_adds_nothing_and_above_the_start_there_is_more() {
    let page = page_of(WIDTH, 1500, 2);
    let mut strip = Strip::new(seen(&page, 600));
    let steps = [
        (700, Step::Grew),
        (800, Step::Grew),
        (720, Step::Still),
        (640, Step::Still),
        (760, Step::Still),
        (900, Step::Grew),
        (780, Step::Still),
        (650, Step::Still),
        (550, Step::Grew),
        (430, Step::Grew),
        (430, Step::Still),
        (520, Step::Still),
        (400, Step::Grew),
    ];
    for (top, step) in steps {
        assert_eq!(strip.push(seen(&page, top)), step, "at {top}");
    }
    assert_same(strip, &part(&page, 400, 900 + SCREEN));
}

/// The bars of a site: they stay on the screen, above and below the page.
fn between_bars(page: &RgbaImage, top: u32) -> RgbaImage {
    let mut screen = seen(page, top);
    replace(&mut screen, &page_of(WIDTH, 36, 70), 0, 0);
    replace(
        &mut screen,
        &page_of(WIDTH, 20, 71),
        0,
        i64::from(SCREEN - 20),
    );
    screen
}

#[test]
fn a_header_and_a_footer_are_there_once() {
    let page = page_of(WIDTH, 1300, 3);
    let mut wanted = part(&page, 200, 1000 + SCREEN);
    let end = i64::from(wanted.height());
    replace(&mut wanted, &page_of(WIDTH, 36, 70), 0, 0);
    replace(&mut wanted, &page_of(WIDTH, 20, 71), 0, end - 20);

    let down = [200, 240, 330, 450, 560, 520, 610, 730, 850, 960, 1000];
    let strip = scrolled(down, |top| between_bars(&page, top));
    assert_same(strip, &wanted);
    let up = [1000, 900, 790, 670, 700, 580, 450, 330, 200];
    let strip = scrolled(up, |top| between_bars(&page, top));
    assert_same(strip, &wanted);
    // From the middle, both ways.
    let both = [600, 700, 830, 920, 1000, 880, 760, 640, 520, 400, 290, 200];
    let strip = scrolled(both, |top| between_bars(&page, top));
    assert_same(strip, &wanted);
}

/// A bar with words at the left, then its border.
fn beside_a_bar(page: &RgbaImage, top: u32) -> RgbaImage {
    let mut screen = seen(page, top);
    let mut bar = page_of(61, SCREEN - 80, 90);
    for y in 0..bar.height() {
        bar.put_pixel(60, y, Rgba([120, 120, 160, 255]));
    }
    let empty = RgbaImage::from_fn(61, SCREEN, |x, _| match x {
        60 => Rgba([120, 120, 160, 255]),
        _ => Rgba([248, 248, 246, 255]),
    });
    replace(&mut screen, &empty, 0, 0);
    replace(&mut screen, &bar, 0, 0);
    screen
}

#[test]
fn a_side_bar_is_there_once_beside_the_start() {
    let page = page_of(WIDTH, 1200, 4);
    let places = [100, 160, 250, 360, 300, 480, 590, 700];
    let strip = scrolled(places, |top| beside_a_bar(&page, top));
    let mut wanted = part(&page, 100, 700 + SCREEN);
    let line = |x| match x {
        60 => Rgba([120, 120, 160, 255]),
        _ => Rgba([248, 248, 246, 255]),
    };
    let empty = RgbaImage::from_fn(61, wanted.height(), |x, _| line(x));
    replace(&mut wanted, &empty, 0, 0);
    let first = crop_imm(&beside_a_bar(&page, 100), 0, 0, 61, SCREEN).to_image();
    replace(&mut wanted, &first, 0, 0);
    assert_same(strip, &wanted);
}

/// It moves a little when the page moves a lot.
#[test]
fn a_scroll_bar_is_not_cut_in_pieces() {
    let page = page_of(WIDTH, 1200, 24);
    let track = Rgba([225, 225, 225, 255]);
    let bar = |height: u32, top: u32| {
        RgbaImage::from_fn(9, height, |_, y| {
            let is_thumb = (top..top + 40).contains(&y);
            if is_thumb {
                Rgba([130, 130, 130, 255])
            } else {
                track
            }
        })
    };
    let screen = |top: u32| {
        let mut screen = seen(&page, top);
        replace(
            &mut screen,
            &bar(SCREEN, top * 180 / 980),
            i64::from(WIDTH) - 9,
            0,
        );
        screen
    };
    let strip = scrolled((0..=16).map(|step| step * 50), screen);
    let mut wanted = part(&page, 0, 800 + SCREEN);
    let once = bar(800 + SCREEN, 800 * 180 / 980);
    replace(&mut wanted, &once, i64::from(WIDTH) - 9, 0);
    assert_same(strip, &wanted);
}

#[test]
fn a_blank_part_and_a_plain_photo_are_not_lost() {
    let mut page = page_of(WIDTH, 1400, 5);
    let blank = RgbaImage::from_pixel(WIDTH, 150, Rgba([248, 248, 246, 255]));
    replace(&mut page, &blank, 0, 500);
    let photo = RgbaImage::from_fn(WIDTH, 170, |x, y| {
        Rgba([(x / 3) as u8, (y / 2) as u8 + 60, 150, 255])
    });
    replace(&mut page, &photo, 0, 800);
    let places = (0..=59).map(|step| step * 20);
    let strip = scrolled(places, |top| seen(&page, top));
    assert_same(strip, &page);
}

/// A table whose lines are all the same but for their number.
#[test]
fn lines_that_repeat_themselves_are_all_there() {
    let line = page_of(WIDTH, 16, 6);
    let numbers = page_of(30, 1600, 7);
    let mut page = RgbaImage::new(WIDTH, 1600);
    for top in (0..1600).step_by(16) {
        replace(&mut page, &line, 0, top);
    }
    replace(&mut page, &numbers, 0, 0);
    let places = [0, 16, 48, 60, 100, 164, 260, 356, 452, 540, 600, 690];
    let strip = scrolled(places, |top| seen(&page, top));
    assert_same(strip, &part(&page, 0, 690 + SCREEN));
}

fn film(screen: &mut RgbaImage, top: i64, frame: u32) {
    let film = RgbaImage::from_fn(120, 70, |x, y| {
        let shade = ((x * 7 + frame * 31) ^ (y * 5 + frame * 17)) as u8;
        Rgba([shade, shade / 2, 200 - shade / 2, 255])
    });
    replace(screen, &film, 60, top);
}

#[test]
fn a_film_does_not_stop_the_page_nor_move_it() {
    let page = page_of(WIDTH, 1300, 8);
    // It plays at 400 in the page.
    let mut frame = 0;
    let mut screen = |top: u32| {
        frame += 1;
        let mut screen = seen(&page, top);
        film(&mut screen, 400 - i64::from(top), frame);
        screen
    };
    let mut strip = Strip::new(screen(100));
    let mut places = vec![100; 6];
    places.extend([150, 220, 290, 290, 290, 350, 410, 470, 580, 700, 800]);
    for top in places {
        let step = strip.push(screen(top));
        assert_ne!(step, Step::Lost, "at {top}");
    }
    assert_eq!(strip.size(), (WIDTH, 700 + SCREEN));
    let picture = strip.finish();
    for (x, y, pixel) in picture.enumerate_pixels() {
        let is_film = (60..180).contains(&x) && (300..370).contains(&y);
        assert!(is_film || pixel == page.get_pixel(x, y + 100), "{x}, {y}");
    }
}

/// A picture that the site loads once the user is there.
#[test]
fn what_comes_late_replaces_what_was_empty() {
    let page = page_of(WIDTH, 1000, 9);
    let mut empty = page.clone();
    let hole = RgbaImage::from_pixel(WIDTH, 60, Rgba([230, 230, 230, 255]));
    replace(&mut empty, &hole, 0, 500);
    let mut strip = Strip::new(seen(&empty, 200));
    strip.push(seen(&empty, 300));
    strip.push(seen(&empty, 360));
    // There while nobody moves, then on the way.
    strip.push(seen(&page, 360));
    strip.push(seen(&page, 480));
    assert_same(strip, &part(&page, 200, 480 + SCREEN));
}

#[test]
fn a_jump_leaves_a_gap_that_the_way_back_closes() {
    let page = page_of(WIDTH, 2400, 10);
    let mut strip = Strip::new(between_bars(&page, 100));
    for top in [180, 260] {
        strip.push(between_bars(&page, top));
    }
    // Two pictures on the way are not enough to give up.
    assert_eq!(strip.push(between_bars(&page, 900)), Step::Lost);
    assert_eq!(strip.push(between_bars(&page, 1200)), Step::Lost);
    let mut steps = [Step::Still; 3];
    for step in &mut steps {
        *step = strip.push(between_bars(&page, 1300));
    }
    assert_eq!(steps, [Step::Lost, Step::Lost, Step::Apart]);
    strip.push(between_bars(&page, 1400));
    assert_eq!(strip.gaps(), 1);
    // The header is not after the gap, nor the footer before it.
    let (_, height) = strip.size();
    let parts = (160 + SCREEN - 20) + (100 + SCREEN - 36);
    assert_eq!(height, parts + GAP as u32);
    assert_eq!(strip.push(between_bars(&page, 1290)), Step::Grew);

    for top in (260..1290).rev().step_by(90) {
        assert_ne!(strip.push(between_bars(&page, top)), Step::Lost, "{top}");
    }
    assert_eq!(strip.gaps(), 0);
    let mut wanted = part(&page, 100, 1400 + SCREEN);
    let end = i64::from(wanted.height());
    replace(&mut wanted, &page_of(WIDTH, 36, 70), 0, 0);
    replace(&mut wanted, &page_of(WIDTH, 20, 71), 0, end - 20);
    assert_same(strip, &wanted);
}

#[test]
fn a_gap_that_stays_is_seen_and_a_jump_back_finds_its_place() {
    let page = page_of(WIDTH, 2400, 11);
    let mut strip = Strip::new(seen(&page, 0));
    strip.push(seen(&page, 100));
    for _ in 0..3 {
        strip.push(seen(&page, 1500));
    }
    assert_eq!(strip.gaps(), 1);
    // Straight to a known place, in the other part.
    assert_eq!(strip.push(seen(&page, 40)), Step::Still);
    assert_eq!(strip.push(seen(&page, 160)), Step::Grew);
    assert_eq!(strip.push(seen(&page, 1560)), Step::Grew);
    let picture = strip.finish();
    let first = 160 + SCREEN;
    assert_eq!(picture.height(), first + GAP as u32 + 60 + SCREEN);
    assert!(part(&picture, 0, first) == part(&page, 0, first));
    let second = part(&picture, first + GAP as u32, picture.height());
    assert!(second == part(&page, 1500, 1560 + SCREEN));
    for row in picture.rows().skip(first as usize).take(GAP) {
        assert!(row.into_iter().all(|pixel| pixel[0] == pixel[2]));
    }
}

/// Two lines of a list that only differ by their number, far from each other: it
/// is a jump, and not a way back.
#[test]
fn a_part_that_looks_like_another_is_not_taken_for_it() {
    let line = page_of(WIDTH, 16, 20);
    let mut page = page_of(WIDTH, 3000, 21);
    // The same 700 rows twice, but for a small number.
    let twice = part(&page, 0, 700);
    replace(&mut page, &twice, 0, 1400);
    let number = crop_imm(&line, 12, 0, 14, 16).to_image();
    replace(&mut page, &number, 200, 1400 + 260);
    let mut strip = Strip::new(seen(&page, 100));
    strip.push(seen(&page, 170));
    strip.push(seen(&page, 240));
    for _ in 0..3 {
        strip.push(seen(&page, 1400 + 130));
    }
    assert_eq!(strip.gaps(), 1);
}

/// A side bar and a header full of words around a page with few: they do not say that
/// the page has not moved.
#[test]
fn a_jump_between_bars_full_of_words_is_a_jump() {
    let mut page = page_of(WIDTH, 2400, 22);
    // Two circles for each screen, and nothing else.
    for (x, y) in (0..WIDTH).flat_map(|x| (0..2400).map(move |y| (x, y))) {
        let (dx, dy) = (x as f32 - 160.0, (y % 130) as f32 - 60.0);
        let radius = 20.0 + (y / 130 * 7 % 30) as f32;
        let ink = if dx.hypot(dy) < radius { 90 } else { 230 };
        page.put_pixel(x, y, Rgba([ink, ink, 200, 255]));
    }
    let screen = |top: u32| {
        let mut screen = beside_a_bar(&page, top);
        replace(&mut screen, &page_of(WIDTH, 36, 70), 0, 0);
        screen
    };
    let mut strip = Strip::new(screen(0));
    for top in [30, 70, 110] {
        assert_eq!(strip.push(screen(top)), Step::Grew, "{top}");
    }
    for top in [700, 700, 1500] {
        assert_eq!(strip.push(screen(top)), Step::Lost, "{top}");
    }
    assert_eq!(strip.size().1, 110 + SCREEN);
}

/// It comes where there was an empty space, and fills most of the screen.
#[test]
fn a_large_picture_that_comes_late_is_not_a_jump() {
    let page = page_of(WIDTH, 1200, 23);
    let mut empty = page.clone();
    let hole = RgbaImage::from_pixel(WIDTH, 500, Rgba([240, 240, 240, 255]));
    replace(&mut empty, &hole, 0, 400);
    let mut strip = Strip::new(between_bars(&empty, 100));
    for top in [180, 250] {
        strip.push(between_bars(&empty, top));
    }
    for _ in 0..4 {
        assert_eq!(strip.push(between_bars(&page, 250)), Step::Still);
    }
    assert_eq!(strip.push(between_bars(&page, 330)), Step::Grew);
    assert_eq!(strip.gaps(), 0);
}

#[test]
fn a_page_can_go_across() {
    // Turned, the same page goes to the right.
    let page = page_of(WIDTH, 1400, 12);
    let wide = rotate270(&page);
    let places = [0, 40, 130, 100, 250, 380, 500, 640];
    let strip = scrolled(places, |left| {
        crop_imm(&wide, left, 0, SCREEN, wide.height()).to_image()
    });
    assert_eq!(strip.way(), Way::Across);
    assert_same(
        strip,
        &crop_imm(&wide, 0, 0, 640 + SCREEN, wide.height()).to_image(),
    );
    // Back over the start.
    let strip = scrolled([600, 500, 410, 300], |left| {
        crop_imm(&wide, left, 0, SCREEN, wide.height()).to_image()
    });
    let wanted = crop_imm(&wide, 300, 0, 300 + SCREEN, wide.height()).to_image();
    assert_same(strip, &wanted);
    assert_eq!(rotate90(&wanted).width(), WIDTH);
}

#[test]
fn it_stops_at_the_limit_and_takes_no_more_memory_than_it_needs() {
    let page = page_of(100, 45_000, 13);
    let mut strip = Strip::new(seen(&page, 0));
    let mut last = Step::Still;
    for top in (150..44_700).step_by(150) {
        last = strip.push(seen(&page, top));
        if last == Step::Full {
            break;
        }
    }
    assert_eq!(last, Step::Full);
    assert_eq!(strip.push(seen(&page, 0)), Step::Full);
    let bytes = strip.parts[0].pixels.capacity();
    let needed = 100 * 4 * MAX_SIDE as usize;
    assert!(bytes < needed * 13 / 10, "{bytes} bytes for {needed}");
    assert_same(strip, &part(&page, 0, MAX_SIDE));
    // Two hundred million pixels are less than that for a wide page.
    assert_eq!(most_lines(8000 * 4), 25_000);
}

/// Any way, with a header or without, slow and fast.
#[test]
fn whatever_the_hand_does_the_page_is_whole() {
    for seed in 1..=12 {
        let mut dice = Dice(seed * 77);
        let page = page_of(WIDTH, 1600, 100 + seed);
        let has_bars = seed % 2 == 0;
        let screen = |top: u32| match has_bars {
            true => between_bars(&page, top),
            false => seen(&page, top),
        };
        let mut top = dice.below(1300) as u32;
        let (mut first, mut last) = (top, top);
        let mut strip = Strip::new(screen(top));
        for _ in 0..40 {
            let by = dice.below(110) as u32;
            top = if dice.below(5) < 2 {
                top.saturating_sub(by)
            } else {
                (top + by).min(1600 - SCREEN)
            };
            strip.push(screen(top));
            (first, last) = (first.min(top), last.max(top));
        }
        let mut wanted = part(&page, first, last + SCREEN);
        if has_bars {
            let end = i64::from(wanted.height());
            replace(&mut wanted, &page_of(WIDTH, 36, 70), 0, 0);
            replace(&mut wanted, &page_of(WIDTH, 20, 71), 0, end - 20);
        }
        assert_same(strip, &wanted);
    }
}

#[test]
fn the_small_view_has_the_shape_of_the_strip() {
    let page = page_of(WIDTH, 1500, 14);
    let strip = scrolled([0, 100, 200, 300], |top| seen(&page, top));
    let small = strip.small(100, 130);
    assert_eq!(small.dimensions(), (65, 130));
    let light: u32 = small.pixels().map(|pixel| u32::from(pixel[0])).sum();
    let light = light / (65 * 130);
    assert!((150..245).contains(&light), "a page with words: {light}");

    // Much longer, it shows its end.
    let mut page = page_of(WIDTH, 6000, 15);
    let red = RgbaImage::from_pixel(WIDTH, SCREEN, Rgba([200, 0, 0, 255]));
    replace(&mut page, &red, 0, 6000 - i64::from(SCREEN) / 2);
    let strip = scrolled((0..=57).map(|step| step * 100), |top| seen(&page, top));
    assert_eq!(strip.size().1, 5700 + SCREEN);
    let small = strip.small(100, 130);
    assert_eq!(small.dimensions(), (40, 130));
    assert_eq!(small.get_pixel(20, 129).0, [200, 0, 0, 255]);
}

/// Two lines in common are enough, and without any there is no answer rather
/// than a wrong one.
#[test]
fn a_movement_is_followed_as_far_as_it_can_be_and_never_wrongly() {
    let page_at = |page: &RgbaImage, top| super::page(between_bars(page, top), Way::Down);
    let (page, stays) = (page_of(WIDTH, 1300, 3), Stays::default());
    for by in (5..400).step_by(13) {
        for top in (0..850).step_by(97) {
            let (old, new) = (page_at(&page, top), page_at(&page, top + by));
            let by = by as isize;
            for (motion, wanted) in [
                (between(&old, &new, &stays), by),
                (between(&new, &old, &stays), -by),
            ] {
                let can_be_lost = by > 130;
                let is_right =
                    motion == Motion::By(wanted) || can_be_lost && motion == Motion::Lost;
                assert!(is_right, "{motion:?} for {wanted} at {top}");
            }
        }
    }
}

/// Some desktops draw the pointer in what they show, also over an empty part.
#[test]
fn the_pointer_is_only_left_where_it_was_last() {
    let mut page = page_of(WIDTH, 1300, 25);
    let blank = RgbaImage::from_pixel(WIDTH, 90, Rgba([248, 248, 246, 255]));
    replace(&mut page, &blank, 0, 500);
    let pointer = RgbaImage::from_pixel(8, 14, Rgba([0, 0, 0, 255]));
    let screen = |top: u32| {
        let mut screen = between_bars(&page, top);
        replace(&mut screen, &pointer, 130, 120);
        screen
    };
    let picture = scrolled((0..=16).map(|step| step * 50), screen).finish();
    let mut wanted = part(&page, 0, 800 + SCREEN);
    replace(&mut wanted, &page_of(WIDTH, 36, 70), 0, 0);
    replace(
        &mut wanted,
        &page_of(WIDTH, 20, 71),
        0,
        i64::from(800 + SCREEN - 20),
    );
    replace(&mut wanted, &pointer, 130, 800 + 120);
    for (y, (is, meant)) in picture.rows().zip(wanted.rows()).enumerate() {
        assert!(is.eq(meant), "row {y}");
    }
}
