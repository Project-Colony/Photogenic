//! Letters: where they go and the pixels they cover.
//!
//! It is the text engine of the window, with the same fonts. A text field laid
//! over the picture, with [`annotation_font`], `Thickness::text_size` and
//! [`LINE_HEIGHT`], has its letters where the picture has them.

use crate::engine::document::object::{Colour, Text, Thickness};
use colony_ui::fonts;
use cosmic_text::{Attrs, Buffer, FontSystem, Metrics, Shaping, SwashCache, SwashContent, Wrap};
use iced::advanced::graphics::text::{self as engine, cosmic_text};
use iced::font::Weight;
use iced::{Font, Point, Rectangle, Size, Vector};
use std::sync::PoisonError;

/// From one line to the next, as a multiple of the letter size.
pub const LINE_HEIGHT: f32 = 1.25;
/// The size of a badge's digit, as a share of its radius.
const DIGIT_SIZE: f32 = 1.1;

/// The font of a new text.
pub fn annotation_font() -> Font {
    font(fonts::is_dyslexia_font())
}

/// One of the two fonts of the annotations. OpenDyslexic has a single weight:
/// asked for a bold, the text engine would take another font.
pub fn font(is_dyslexia: bool) -> Font {
    if is_dyslexia {
        Font::with_name(fonts::DYSLEXIA_FAMILY)
    } else {
        Font {
            weight: Weight::Bold,
            ..Font::with_name(fonts::APP_FAMILY)
        }
    }
}

/// The one of the caption under a photo.
pub fn caption_font(is_dyslexia: bool) -> Font {
    Font {
        weight: Weight::Normal,
        ..font(is_dyslexia)
    }
}

/// A letter, ready to be laid on the picture.
#[derive(Debug, Clone, PartialEq)]
pub struct Glyph {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub ink: GlyphInk,
}

#[derive(Debug, Clone, PartialEq)]
pub enum GlyphInk {
    /// How much each pixel is covered, in one colour.
    Plain { cover: Vec<u8>, colour: Colour },
    /// Pixels in red, green, blue and alpha: an emoji has colours of its own.
    Coloured(Vec<u8>),
}

impl Glyph {
    pub fn bounds(&self) -> Rectangle {
        Rectangle::new(
            Point::new(self.x as f32, self.y as f32),
            Size::new(self.width as f32, self.height as f32),
        )
    }

    /// Some of the places it covers.
    pub fn places(&self) -> impl Iterator<Item = Point> {
        const STEP: usize = 7;
        let cover: &[u8] = match &self.ink {
            GlyphInk::Plain { cover, .. } => cover,
            GlyphInk::Coloured(_) => &[],
        };
        let places = (0..self.width * self.height).zip(cover).step_by(STEP);
        places.filter(|(_, cover)| **cover > 0).map(|(rank, _)| {
            let (column, row) = (rank % self.width, rank / self.width);
            self.bounds().position() + Vector::new(column as f32, row as f32)
        })
    }

    /// The letter with `by` pixels more on every side, in another colour.
    /// `None` for an emoji, which has its own outline.
    pub fn wider(&self, by: f32, colour: Colour) -> Option<Self> {
        let GlyphInk::Plain { cover, .. } = &self.ink else {
            return None;
        };
        let margin = by.ceil() as u32;
        let steps = -(margin as i32)..=margin as i32;
        // A disc with a smooth border.
        let disc: Vec<_> = steps
            .clone()
            .flat_map(|y| steps.clone().map(move |x| (x, y)))
            .map(|(x, y)| (x, y, by + 0.5 - (x as f32).hypot(y as f32)))
            .filter(|(_, _, strength)| *strength > 0.0)
            .map(|(x, y, strength)| (x, y, (strength.min(1.0) * 256.0) as u32))
            .collect();
        let (width, height) = (self.width + 2 * margin, self.height + 2 * margin);
        let mut wider = vec![0; width as usize * height as usize];
        for (index, cover) in (0..).zip(cover).filter(|(_, cover)| **cover > 0) {
            let (column, row) = (index % self.width, index / self.width);
            for (x, y, strength) in &disc {
                let column = (column + margin).wrapping_add_signed(*x);
                let row = (row + margin).wrapping_add_signed(*y);
                let covered = &mut wider[row as usize * width as usize + column as usize];
                let share = (u32::from(*cover) * strength / 256) as u8;
                *covered = share.max(*covered);
            }
        }
        Some(Self {
            x: self.x - margin as i32,
            y: self.y - margin as i32,
            width,
            height,
            ink: GlyphInk::Plain {
                cover: wider,
                colour,
            },
        })
    }
}

/// The space that the lines of `text` take in the picture.
pub fn measure(text: &Text, thickness: Thickness, scale: f32) -> Size {
    let letters = with_layout_of(text, thickness, scale, |buffer, _| {
        engine::measure(buffer).0
    });
    Size::new(text.width.unwrap_or(letters.width), letters.height)
}

/// Where the caret goes in `text`, before the byte `column` of the line `line`
/// of its content: from the corner of the text to the top of the caret.
pub fn caret(
    text: &Text,
    thickness: Thickness,
    scale: f32,
    (line, column): (usize, usize),
) -> Vector {
    with_layout_of(text, thickness, scale, |buffer, _| {
        // A line that was cut has several runs: the last one that starts
        // before the caret.
        let start =
            |run: &cosmic_text::LayoutRun| run.glyphs.first().map_or(0, |glyph| glyph.start);
        let run = buffer
            .layout_runs()
            .filter(|run| run.line_i == line && start(run) <= column)
            .last();
        run.map_or(Vector::ZERO, |run| {
            let after = run.glyphs.iter().find(|glyph| glyph.start >= column);
            let end = run.glyphs.last().map_or(0.0, |glyph| glyph.x + glyph.w);
            Vector::new(after.map_or(end, |glyph| glyph.x), run.line_top)
        })
    })
}

pub fn glyphs(text: &Text, thickness: Thickness, scale: f32, colour: Colour) -> Vec<Glyph> {
    // On whole pixels, so that a text is as sharp wherever it is.
    with_layout_of(text, thickness, scale, |buffer, fonts| {
        rasterise(buffer, fonts, text.at, colour)
    })
}

/// The number or the letter of a badge, in the middle of its circle.
pub fn digits(label: &str, centre: Point, radius: f32, colour: Colour) -> Vec<Glyph> {
    let shrink = [1.0, 0.8, 0.6][label.len().clamp(1, 3) - 1];
    let size = radius * DIGIT_SIZE * shrink;
    centred(label, fonts::ui_font_bold(), size, centre, colour)
}

/// A line of text around `centre`, by what is seen: the space a font leaves
/// above and below its digits is not even.
pub fn centred(line: &str, font: Font, size: f32, centre: Point, colour: Colour) -> Vec<Glyph> {
    let mut glyphs = with_layout(line, font, size, None, |buffer, fonts| {
        rasterise(buffer, fonts, Point::ORIGIN, colour)
    });
    let left = glyphs.iter().map(|glyph| glyph.x).min().unwrap_or(0);
    let top = glyphs.iter().map(|glyph| glyph.y).min().unwrap_or(0);
    let right = glyphs
        .iter()
        .map(|glyph| glyph.x + glyph.width as i32)
        .max();
    let bottom = glyphs
        .iter()
        .map(|glyph| glyph.y + glyph.height as i32)
        .max();
    let middle = |start: i32, end: Option<i32>| (start + end.unwrap_or(0)) as f32 / 2.0;
    let x = (centre.x - middle(left, right)).round() as i32;
    let y = (centre.y - middle(top, bottom)).round() as i32;
    for glyph in &mut glyphs {
        glyph.x += x;
        glyph.y += y;
    }
    glyphs
}

/// One line that starts at `at`, the top left of its space, and its width.
pub fn line(line: &str, font: Font, size: f32, at: Point, colour: Colour) -> (Vec<Glyph>, f32) {
    with_layout(line, font, size, None, |buffer, fonts| {
        let width = engine::measure(buffer).0.width;
        (rasterise(buffer, fonts, at, colour), width)
    })
}

fn with_layout_of<T>(
    text: &Text,
    thickness: Thickness,
    scale: f32,
    read: impl FnOnce(&Buffer, &mut FontSystem) -> T,
) -> T {
    let size = thickness.text_size(scale);
    with_layout(&text.content, text.font, size, text.width, read)
}

fn with_layout<T>(
    content: &str,
    font: Font,
    size: f32,
    width: Option<f32>,
    read: impl FnOnce(&Buffer, &mut FontSystem) -> T,
) -> T {
    let mut fonts = engine::font_system()
        .write()
        .unwrap_or_else(PoisonError::into_inner);
    let fonts = fonts.raw();
    let attributes: Attrs = engine::to_attributes(font);
    let mut buffer = Buffer::new(fonts, Metrics::relative(size, LINE_HEIGHT));
    buffer.set_wrap(fonts, Wrap::WordOrGlyph);
    buffer.set_size(fonts, width, None);
    buffer.set_text(fonts, content, &attributes, Shaping::Advanced, None);
    buffer.shape_until_scroll(fonts, false);
    read(&buffer, fonts)
}

fn rasterise(buffer: &Buffer, fonts: &mut FontSystem, at: Point, colour: Colour) -> Vec<Glyph> {
    let mut rasteriser = SwashCache::new();
    let mut glyphs = Vec::new();
    for run in buffer.layout_runs() {
        for letter in run.glyphs {
            let place = letter.physical((at.x.round(), at.y.round() + run.line_y.round()), 1.0);
            let Some(image) = rasteriser.get_image_uncached(fonts, place.cache_key) else {
                continue;
            };
            let ink = match image.content {
                SwashContent::Mask => GlyphInk::Plain {
                    cover: image.data,
                    colour,
                },
                SwashContent::Color => GlyphInk::Coloured(image.data),
                // Never asked for: it suits one kind of screen, not a file.
                SwashContent::SubpixelMask => continue,
            };
            glyphs.push(Glyph {
                x: place.x + image.placement.left,
                y: place.y - image.placement.top,
                width: image.placement.width,
                height: image.placement.height,
                ink,
            });
        }
    }
    glyphs
}

/// Loads the fonts that the window loads at launch, for what has no window.
#[cfg(any(test, target_os = "linux"))]
pub fn load_fonts() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let mut system = engine::font_system().write().unwrap();
        for font in fonts::BYTES {
            system.load_font(font.into());
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::document::object::Dress;

    fn text(content: &str) -> Text {
        load_fonts();
        Text {
            at: Point::new(10.4, 20.0),
            content: content.to_string(),
            font: annotation_font(),
            dress: Dress::Plain,
            width: None,
        }
    }

    fn size(content: &str) -> Size {
        measure(&text(content), Thickness::Medium, 1.0)
    }

    #[test]
    fn lines_and_letters_take_the_space_of_the_font() {
        let one = size("a");
        assert_eq!(one.height, 28.0 * LINE_HEIGHT);
        assert_eq!(size("a\nb").height, one.height * 2.0);
        assert_eq!(size("a\n").height, one.height * 2.0, "an empty last line");
        assert_eq!(size("").height, one.height, "a text not yet typed");
        assert!((size("été ça").width - one.width * 6.0).abs() < 0.1);
        assert!((size("a\nbbb").width - one.width * 3.0).abs() < 0.1);
    }

    #[test]
    fn every_french_letter_is_drawn_inside_the_measure() {
        let content = "éèêëàâîïôùûüçœÉÀÇŒ€";
        let glyphs = glyphs(&text(content), Thickness::Medium, 1.0, Colour::WHITE);
        assert_eq!(glyphs.len(), content.chars().count());
        let size = size(content);
        for glyph in glyphs {
            assert!(glyph.width > 0, "a missing letter");
            assert!(glyph.x >= 9 && glyph.y >= 19);
            assert!((glyph.x + glyph.width as i32) as f32 <= 12.0 + size.width);
            assert!((glyph.y + glyph.height as i32) as f32 <= 21.0 + size.height);
        }
    }

    #[test]
    fn a_text_is_cut_between_words_at_its_width() {
        let letter = size("a").width;
        let cut = Text {
            width: Some(letter * 8.4),
            ..text("one three five\nsix")
        };
        let size = measure(&cut, Thickness::Medium, 1.0);
        assert_eq!(size.width, letter * 8.4, "the width that was asked for");
        assert_eq!(size.height, 28.0 * LINE_HEIGHT * 4.0);

        let line = 28.0 * LINE_HEIGHT;
        let caret = |line, column| caret(&cut, Thickness::Medium, 1.0, (line, column));
        let near = |a: Vector, x: f32, y: f32| (a.x - x).abs() < 0.1 && (a.y - y).abs() < 0.1;
        assert!(near(caret(0, 0), 0.0, 0.0));
        assert!(near(caret(0, 2), letter * 2.0, 0.0));
        assert!(near(caret(0, 6), letter * 2.0, line), "{:?}", caret(0, 6));
        assert!(near(caret(0, 14), letter * 4.0, line * 2.0));
        assert!(near(caret(1, 3), letter * 3.0, line * 3.0));
        // A word longer than the width is cut too, and an empty text works.
        let long = Text {
            width: Some(letter * 4.4),
            ..text("abcdefghij")
        };
        assert_eq!(measure(&long, Thickness::Medium, 1.0).height, line * 3.0);
        assert_eq!(
            super::caret(&text(""), Thickness::Medium, 1.0, (0, 0)),
            Vector::ZERO
        );
    }

    #[test]
    fn any_number_fits_in_its_badge_and_in_its_middle() {
        load_fonts();
        for label in ["1", "7", "10", "42", "100", "999", "a", "g", "W", "WW"] {
            for thickness in Thickness::ALL {
                let radius = thickness.badge_radius(1.0);
                let centre = Point::new(100.0, 100.0);
                let glyphs = digits(label, centre, radius, Colour::WHITE);
                let left = glyphs.iter().map(|glyph| glyph.x).min().unwrap();
                let right = glyphs
                    .iter()
                    .map(|glyph| glyph.x + glyph.width as i32)
                    .max()
                    .unwrap();
                assert!((left + right - 200).abs() <= 1, "{label} {thickness:?}");
                assert!(
                    ((right - left) as f32) < radius * 1.7,
                    "{label} is {} wide in {radius}",
                    right - left
                );
            }
        }
    }
}
