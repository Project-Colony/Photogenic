//! The card beside a region that scrolls: the strip so far, what to do, and the
//! two ways to end. A picture, like the loupe: it is shown without a window.

use super::aim::Glass;
use super::card::{fill, rounded, straight, write};
use super::text::{self, Glyph};
use crate::engine::document::object::Colour;
use iced::{Font, Point, Rectangle, Size};
use image::RgbaImage;
use tiny_skia::Pixmap;

/// The width of a card that stands, and its height at most, in points.
pub const CARD: Size = Size::new(212.0, 460.0);
/// The size of one that lies above or below the region. It is wider for a long
/// sentence, where there is room.
pub const BAR: Size = Size::new(560.0, 52.0);
/// A card with less than this has no room for the strip.
const LEAST: f32 = 190.0;

const SIDE: f32 = 14.0;
const GAP: f32 = 10.0;
const LETTERS: f32 = 12.5;
const BUTTON: f32 = 34.0;

pub struct Guide<'a> {
    /// "1200 x 5400".
    pub size: &'a str,
    pub sentence: &'a str,
    /// The sentence says that something is wrong.
    pub is_warning: bool,
    /// The two buttons, and the one that is the usual answer.
    pub first: &'a str,
    pub second: &'a str,
    pub usual: Usual,
    /// The strip, for this many pixels at most.
    pub strip: Option<&'a dyn Fn(u32, u32) -> RgbaImage>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Usual {
    First,
    Second,
}

pub struct Drawn {
    pub picture: RgbaImage,
    /// The two buttons, in its pixels.
    pub first: Rectangle,
    pub second: Rectangle,
}

struct Sheet<'a> {
    map: Pixmap,
    glyphs: Vec<Glyph>,
    glass: &'a Glass,
}

impl Sheet<'_> {
    fn px(&self, points: f32) -> f32 {
        points * self.glass.scale
    }

    fn write(&mut self, words: &str, font: Font, at: Point, colour: Colour) -> f32 {
        let (glyphs, width) = text::line(words, font, self.px(LETTERS).round(), at, colour);
        self.glyphs.extend(glyphs);
        width
    }

    /// A button with its words in the middle.
    fn button(&mut self, area: Rectangle, words: &str, fill_: [u8; 4], ink: Colour) {
        let (right, bottom) = (area.x + area.width, area.y + area.height);
        let shape = rounded(area.x, area.y, right, bottom, area.height / 2.0);
        fill(&mut self.map, &shape, fill_);
        let size = self.px(LETTERS).round();
        let glyphs = text::centred(words, self.glass.bold, size, area.center(), ink);
        self.glyphs.extend(glyphs);
    }

    fn finish(self) -> RgbaImage {
        let (width, height) = (self.map.width(), self.map.height());
        let mut picture =
            RgbaImage::from_raw(width, height, straight(&self.map)).expect("the same size");
        for glyph in &self.glyphs {
            write(&mut picture, glyph);
        }
        picture
    }
}

/// `words` in lines that are not wider than `room`. The path of a program can be
/// wider: it goes on after one of its slashes, if it can.
fn in_lines(words: &str, font: Font, size: f32, room: f32) -> Vec<String> {
    let width = |words: &str| text::line(words, font, size, Point::ORIGIN, Colour::WHITE).1;
    let mut lines: Vec<String> = Vec::new();
    for word in words.split(' ') {
        if let Some(line) = lines.last_mut()
            && width(&format!("{line} {word}")) <= room
        {
            line.push(' ');
            line.push_str(word);
            continue;
        }
        let mut word = word;
        while width(word) > room {
            let ends = word
                .char_indices()
                .map(|(at, letter)| at + letter.len_utf8());
            let fits = ends.take_while(|end| width(&word[..*end]) <= room).last();
            let slash = fits.and_then(|end| word[..end].rfind('/'));
            let Some(end) = slash.map(|at| at + 1).or(fits) else {
                break;
            };
            let (line, rest) = word.split_at(end);
            lines.push(line.to_string());
            word = rest;
        }
        lines.push(word.to_string());
    }
    lines
}

impl Guide<'_> {
    /// A card for a space of this size, in points: it stands when it can.
    pub fn draw(&self, room: Size, glass: &Glass) -> Drawn {
        if room.height >= LEAST {
            self.standing(room, glass)
        } else {
            self.lying(room, glass)
        }
    }

    fn ink(&self, glass: &Glass) -> Colour {
        if self.is_warning {
            glass.warning
        } else {
            glass.muted
        }
    }

    fn standing(&self, room: Size, glass: &Glass) -> Drawn {
        let px = |points: f32| points * glass.scale;
        let room = room * (glass.pixels / glass.scale);
        // Without a strip there is only something to read: it can be wider.
        let widest = CARD.width * if self.strip.is_some() { 1.0 } else { 1.4 };
        let width = widest.min(room.width);
        let inside = px(width - 2.0 * SIDE);
        let size = px(LETTERS).round();
        let line = size * text::LINE_HEIGHT;
        let words = in_lines(self.sentence, glass.font, size, inside);

        let under = px(GAP) + line + px(4.0) + words.len() as f32 * line + px(GAP);
        let buttons = 2.0 * px(BUTTON) + px(6.0) + px(SIDE);
        let most = px(CARD.height.min(room.height)) - px(SIDE) - under - buttons;
        let strip = self.strip.filter(|_| most >= px(30.0));
        let small = strip.map(|strip| strip(inside as u32, most as u32));
        // The strip, and the space under it.
        let shown = small
            .as_ref()
            .map_or(0.0, |small| small.height() as f32 + px(GAP));
        let height = px(SIDE) + shown + under - px(GAP) + buttons;

        let (pixels, lines) = (px(width).ceil(), height.ceil());
        let mut sheet = sheet(pixels, lines, px(18.0), glass);
        let mut y = px(SIDE) + shown;
        let left = px(SIDE);
        sheet.write(self.size, glass.bold, Point::new(left, y), glass.ink);
        y += line + px(4.0);
        for words in &words {
            sheet.write(words, glass.font, Point::new(left, y), self.ink(glass));
            y += line;
        }
        y += px(GAP);
        let button = |y| Rectangle::new(Point::new(left, y), Size::new(inside, px(BUTTON)));
        let first = button(y);
        let second = button(y + px(BUTTON + 6.0));
        self.buttons(&mut sheet, first, second);
        let mut picture = sheet.finish();
        if let Some(small) = small {
            let x = (pixels as u32 - small.width()) / 2;
            image::imageops::overlay(&mut picture, &small, x.into(), px(SIDE) as i64);
        }
        Drawn {
            picture,
            first,
            second,
        }
    }

    fn lying(&self, room: Size, glass: &Glass) -> Drawn {
        let px = |points: f32| points * glass.scale;
        let room = room * (glass.pixels / glass.scale);
        let size = px(LETTERS).round();
        let length = |words: &str, font| text::line(words, font, size, Point::ORIGIN, glass.ink).1;
        let buttons = length(self.first, glass.bold) + length(self.second, glass.bold);
        let around = px(SIDE + 6.0 + GAP + 2.0 * 26.0 + 6.0 + 9.0) + 2.0;
        let wanted = length(self.sentence, glass.font) + buttons + around;
        let width = wanted.max(px(BAR.width)).min(px(room.width));
        let height = px(BAR.height);
        let mut sheet = sheet(width.ceil(), height.ceil(), height / 2.0, glass);
        let button = |right: f32, words: &str| {
            let width = length(words, glass.bold) + px(26.0);
            let corner = Point::new(right - width, (height - px(BUTTON)) / 2.0);
            Rectangle::new(corner, Size::new(width, px(BUTTON)))
        };
        let first = button(width - px(9.0), self.first);
        let second = button(first.x - px(6.0), self.second);
        self.buttons(&mut sheet, first, second);
        let line = size * text::LINE_HEIGHT;
        let left = px(SIDE + 6.0);
        // The two of them on one line each: what does not fit is not shown.
        let sentence = in_lines(self.sentence, glass.font, size, second.x - left - px(GAP));
        let top = (height - 2.0 * line) / 2.0;
        sheet.write(self.size, glass.bold, Point::new(left, top), glass.ink);
        if let Some(sentence) = sentence.first() {
            let at = Point::new(left, top + line);
            sheet.write(sentence, glass.font, at, self.ink(glass));
        }
        Drawn {
            picture: sheet.finish(),
            first,
            second,
        }
    }

    fn buttons(&self, sheet: &mut Sheet<'_>, first: Rectangle, second: Rectangle) {
        let glass = sheet.glass;
        let buttons = [
            (first, self.first, Usual::First),
            (second, self.second, Usual::Second),
        ];
        for (area, words, which) in buttons {
            let (Colour([red, green, blue]), alpha, ink) = if which == self.usual {
                (glass.accent, 255, glass.on_accent)
            } else {
                (glass.ink, 34, glass.ink)
            };
            sheet.button(area, words, [red, green, blue, alpha], ink);
        }
    }
}

fn sheet<'a>(width: f32, height: f32, radius: f32, glass: &'a Glass) -> Sheet<'a> {
    let (width, height) = (width.max(1.0), height.max(1.0));
    let mut map = Pixmap::new(width as u32, height as u32).expect("a card has a size");
    let shape = rounded(0.0, 0.0, width, height, radius);
    fill(&mut map, &shape, glass.ground);
    Sheet {
        map,
        glyphs: Vec::new(),
        glass,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::render::aim::tests::glass;

    #[test]
    fn a_card_fits_its_room_and_its_buttons_are_in_it() {
        let strip = |width: u32, height: u32| RgbaImage::new(width.min(40), height);
        let guide = Guide {
            size: "1280 x 40000",
            sentence: "Trop vite. Revenez un peu en arrière, puis continuez plus lentement.",
            is_warning: true,
            first: "Terminer",
            second: "Annuler",
            usual: Usual::First,
            strip: Some(&strip),
        };
        for scale in [1.0, 1.5, 2.0] {
            let glass = glass(scale);
            for room in [
                CARD,
                Size::new(400.0, 1200.0),
                Size::new(180.0, 230.0),
                BAR,
                Size::new(430.0, 60.0),
            ] {
                let Drawn {
                    picture,
                    first,
                    second,
                } = guide.draw(room, &glass);
                let (width, height) = picture.dimensions();
                let all = Rectangle::with_size(Size::new(width as f32, height as f32));
                let limit = room * scale;
                assert!(all.width <= limit.width + 1.0, "{room:?} {width}");
                assert!(all.height <= limit.height + 1.0, "{room:?} {height}");
                assert!(first.is_within(&all) && second.is_within(&all), "{room:?}");
                assert!(first.intersection(&second).is_none(), "{room:?}");
            }
        }
    }

    #[test]
    fn a_path_goes_on_after_a_slash_and_loses_nothing() {
        let glass = glass(1.0);
        let words = "Tapez /home/ada/.local/share/colony/apps/photogenic/bin/photogenic scroll";
        let width = |line: &str| text::line(line, glass.font, 12.0, Point::ORIGIN, glass.ink).1;
        for room in [120.0, 200.0, 1000.0] {
            let lines = in_lines(words, glass.font, 12.0, room);
            assert!(lines.iter().all(|line| width(line) <= room), "{lines:?}");
            assert_eq!(lines.concat().replace(' ', ""), words.replace(' ', ""));
            let is_cut = |line: &&String| line.starts_with('/') && !line.ends_with('/');
            assert!(room > 500.0 || lines.iter().filter(is_cut).count() == 0);
        }
        // One long name has no better place.
        assert!(in_lines(&"x".repeat(90), glass.font, 12.0, 120.0).len() > 3);
    }
}
