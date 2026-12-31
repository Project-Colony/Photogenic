//! Rows that are nearly the same, and bars whose words change: what looks right
//! can be wrong there.

use super::*;

const PAPER: Rgba<u8> = Rgba([250, 250, 248, 255]);
/// A screen with enough rows for a hand to go fast.
const TALL: u32 = 600;

/// The same letter always has the same shape.
fn write(picture: &mut RgbaImage, left: u32, top: u32, words: &str) {
    for (index, letter) in (0..)
        .zip(words.bytes())
        .filter(|(_, letter)| *letter != b' ')
    {
        let mut dice = Dice(u64::from(letter).wrapping_mul(0x9E37_79B9_7F4A_7C15));
        for (x, y) in (0..6).flat_map(|x| (0..10).map(move |y| (x, y))) {
            let x = left + index * 7 + x;
            if dice.below(5) < 2 && x < picture.width() {
                picture.put_pixel(x, top + y, Rgba([40, 42, 50, 255]));
            }
        }
    }
}

/// Lines of words, so many pixels from one to the next.
fn lines(pitch: u32, height: u32, words: impl Fn(u32) -> String) -> RgbaImage {
    let mut page = RgbaImage::from_pixel(560, height, PAPER);
    for line in 0..(height - 14) / pitch {
        write(&mut page, 14, line * pitch + 3, &words(line));
    }
    page
}

fn invoice(line: u32) -> String {
    let number = 24_000 + line;
    format!("INV-{number} Lighthouse of the north  open  12.50  see the notes")
}

fn journal(line: u32) -> String {
    let mut dice = Dice(u64::from(line) + 77);
    let words = ["lamp", "harbour", "keeper", "sea", "wind", "boat"];
    let mut said = format!("Dec 23 20:{:02}:{:02} ada:", line / 60 % 60, line % 60);
    for _ in 0..2 + dice.below(5) {
        said.push(' ');
        said.push_str(words[dice.below(6) as usize]);
    }
    said
}

fn tall(page: &RgbaImage, top: u32) -> RgbaImage {
    part(page, top, top + TALL)
}

/// From the invoice 24021 to the 24027 without a word: that is how it was.
#[test]
fn rows_that_differ_by_a_number_are_all_there_at_any_pace() {
    for pitch in [17, 24] {
        let page = lines(pitch, 5200, invoice);
        for by in [40, 61, 96, 190, 290] {
            let places: Vec<_> = (0..9).map(|step| step * by).collect();
            let strip = scrolled(places, |top| tall(&page, top));
            assert_eq!(strip.gaps(), 0, "{pitch}, {by}");
            assert_same(strip, &part(&page, 0, 8 * by + TALL));
        }
    }
}

/// Nothing tells one row from the next: any answer would be a guess.
#[test]
fn rows_that_are_all_the_same_are_never_guessed() {
    let page = lines(24, 3000, |_| {
        "Lighthouse of the north  open  12.50".to_string()
    });
    let mut strip = Strip::new(tall(&page, 240));
    for top in [280, 330, 395, 470, 560] {
        assert_eq!(strip.push(tall(&page, top)), Step::Lost, "{top}");
    }
}

/// The last line of a pager says where it is, on another ground.
fn above_a_status(page: &RgbaImage, top: u32) -> RgbaImage {
    let mut screen = tall(page, top);
    let mut line = RgbaImage::from_pixel(page.width(), 18, Rgba([200, 204, 210, 255]));
    write(
        &mut line,
        0,
        4,
        &format!("journal.log  {},1  {}%", top / 18, top / 52),
    );
    replace(&mut screen, &line, 0, i64::from(TALL) - 18);
    screen
}

/// A title that sticks, and becomes another one.
fn under_a_title(page: &RgbaImage, top: u32) -> RgbaImage {
    let mut screen = tall(page, top);
    let mut title = RgbaImage::from_pixel(page.width(), 30, Rgba([215, 235, 225, 255]));
    write(&mut title, 20, 10, &format!("Section {}", top / 500 + 1));
    replace(&mut screen, &title, 0, 0);
    screen
}

/// The words that every line starts with were painted over.
#[test]
fn a_bar_that_changes_its_words_erases_nothing() {
    for (pitch, words) in [(18, journal as fn(u32) -> String), (24, invoice)] {
        let page = lines(pitch, 5200, words);
        for by in [3 * pitch, 190] {
            let places = || (0..9).map(move |step| step * by);
            let last = 8 * by;

            let strip = scrolled(places(), |top| above_a_status(&page, top));
            let mut wanted = part(&page, 0, last + TALL);
            let status = crop_imm(&above_a_status(&page, last), 0, TALL - 18, 560, 18).to_image();
            replace(&mut wanted, &status, 0, i64::from(last + TALL - 18));
            assert_same(strip, &wanted);

            let strip = scrolled(places(), |top| under_a_title(&page, top));
            let mut wanted = part(&page, 0, last + TALL);
            let title = crop_imm(&under_a_title(&page, 0), 0, 0, 560, 30).to_image();
            replace(&mut wanted, &title, 0, 0);
            assert_same(strip, &wanted);
        }
    }
}

/// The cursor of an editor waits at the start of the first line. That is not a side bar,
/// although every line starts with the same words.
#[test]
fn a_cursor_at_the_edge_erases_nothing() {
    // Letters without a blank column, as a real font has.
    let words = |line: u32| format!("{} {}", "Dec".repeat(3), journal(line));
    let mut page = lines(18, 2600, words);
    for (x, y) in (0..143).flat_map(|line| (13..60).map(move |x| (x, line * 18 + 8))) {
        page.put_pixel(x, y, Rgba([40, 42, 50, 255]));
    }
    let block = Rgba([90, 92, 100, 255]);
    for (left, width) in [(12, 1), (12, 3), (13, 1), (13, 8), (12, 12), (20, 2)] {
        for lines_seen in [8, 33] {
            let high = lines_seen * 18 + 6;
            let screen = |top: u32| {
                let mut screen = part(&page, top, top + high);
                replace(
                    &mut screen,
                    &RgbaImage::from_pixel(width, 16, block),
                    left,
                    1,
                );
                screen
            };
            for by in [18, 54] {
                let case = format!("{width} at {left}, {lines_seen} lines, by {by}");
                let strip = scrolled((0..20).map(|step| step * by), screen);
                assert_eq!(strip.gaps(), 0, "{case}");
                let picture = strip.finish();
                // It is in the picture once, at the start.
                let is_the_page = |line: u32| {
                    let mut all = 0..page.width();
                    all.all(|x| picture.get_pixel(x, line) == page.get_pixel(x, line))
                };
                let wrong = (18..picture.height()).find(|line| !is_the_page(*line));
                assert_eq!(wrong, None, "{case}");
            }
        }
    }
}

/// A round button that floats and a wheel that turns do not hide a large movement.
#[test]
fn a_button_over_the_page_does_not_stop_a_fast_hand() {
    let page = lines(18, 5200, journal);
    let mut frame = 0;
    let mut screen = |top: u32| {
        frame += 1;
        let mut screen = tall(&page, top);
        for (x, y) in (0..48).flat_map(|x| (0..48).map(move |y| (x, y))) {
            if (x as f32 - 24.0).hypot(y as f32 - 24.0) < 24.0 {
                screen.put_pixel(490 + x, 520 + y, Rgba([230, 60, 60, 255]));
            }
            let shade = ((x * 6 + frame * 40) % 256) as u8;
            screen.put_pixel(500 + x, 60 + y, Rgba([shade, 255 - shade, 90, 255]));
        }
        screen
    };
    let mut strip = Strip::new(screen(0));
    for step in 1..=14 {
        assert_eq!(strip.push(screen(step * 290)), Step::Grew, "{step}");
    }
    let picture = strip.finish();
    let wanted = part(&page, 0, 14 * 290 + TALL);
    assert_eq!(picture.dimensions(), wanted.dimensions());
    let is_clear = |x: u32| x < 480;
    for (x, y, pixel) in picture.enumerate_pixels().filter(|(x, ..)| is_clear(*x)) {
        assert_eq!(pixel, wanted.get_pixel(x, y), "{x}, {y}");
    }
}

/// A menu with links at regular steps, and the same word here and there: some of them
/// are where the page would have brought them.
#[test]
fn a_menu_of_links_is_there_once_whatever_the_pace() {
    let words = ["island", "sand", "sea", "harbour"];
    let violet = Rgba([238, 238, 255, 255]);
    for seed in 1..=if cfg!(debug_assertions) { 8 } else { 60 } {
        let mut dice = Dice(seed * 0x9E37_79B9 + 5);
        let page = lines(18 + dice.below(3) as u32 * 7, 5200, journal);
        let pitch = 20 + dice.below(25) as u32;
        let mut menu = RgbaImage::from_pixel(150, TALL, violet);
        for link in 0..6 + dice.below(8) as u32 {
            let word = words[dice.below(4) as usize];
            write(
                &mut menu,
                12,
                20 + link * pitch,
                &format!("Link {} {word}", link % 10),
            );
        }
        let mut whole = RgbaImage::from_pixel(710, 5200, violet);
        replace(&mut whole, &page, 150, 0);
        let screen = |top: u32| {
            let mut screen = tall(&whole, top);
            replace(&mut screen, &menu, 0, 0);
            screen
        };
        let most = [30, 60, 120, 190][dice.below(4) as usize];
        let steps = (0..14).scan(0, |top, _| {
            let here = *top;
            *top += 1 + dice.below(most) as u32;
            Some(here)
        });
        let steps: Vec<_> = steps.collect();
        let strip = scrolled(steps.iter().copied(), screen);
        let mut wanted = part(&whole, 0, steps[13] + TALL);
        replace(&mut wanted, &menu, 0, 0);
        assert_eq!(strip.gaps(), 0, "{seed}");
        let picture = strip.finish();
        assert_eq!(picture.dimensions(), wanted.dimensions(), "{seed}");
        let wrong = picture
            .rows()
            .zip(wanted.rows())
            .position(|(is, meant)| !is.eq(meant));
        assert_eq!(wrong, None, "{seed}, {steps:?}");
    }
}
