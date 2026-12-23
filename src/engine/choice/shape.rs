//! The sizes and the proportions that can be typed for a region.

use crate::engine::geometry::{Frame, Pixel};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Shape {
    #[default]
    Free,
    /// Exactly so many pixels: the frame follows the pointer.
    Size(u32, u32),
    /// So much in width for so much in height.
    Ratio(u32, u32),
}

/// The words are neither a size nor a proportion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotAShape;

/// What a key of the top row writes on a French keyboard, without Shift. None
/// of it has another meaning in a size.
const FRENCH_DIGITS: &str = "à&é\"'(-è_ç";

/// `words` with the digits that were meant.
pub fn typed(words: &str) -> String {
    let digit = |letter| FRENCH_DIGITS.chars().position(|french| french == letter);
    let written = words.chars().take(12).map(|letter| match digit(letter) {
        Some(digit) => char::from(b'0' + digit as u8),
        None => letter,
    });
    written.collect()
}

impl Shape {
    /// `1280x720`, `16:9`, or nothing at all.
    pub fn read(words: &str) -> Result<Self, NotAShape> {
        let words: String = typed(words).split_whitespace().collect();
        if words.is_empty() {
            return Ok(Self::Free);
        }
        let pair = |signs: &[char]| {
            let (first, second) = words.split_once(signs)?;
            let number = |digits: &str| digits.parse::<u32>().ok().filter(|number| *number > 0);
            Some((number(first)?, number(second)?))
        };
        if let Some((width, height)) = pair(&['x', 'X', '*', '×']) {
            return Ok(Self::Size(width, height));
        }
        // Above this, one side would not be a pixel wide on any screen.
        pair(&[':', '/'])
            .filter(|(width, height)| (*width).max(*height) <= 10_000)
            .map(|(width, height)| Self::Ratio(width, height))
            .ok_or(NotAShape)
    }

    /// As it can be typed again.
    pub fn written(self) -> String {
        match self {
            Self::Free => String::new(),
            Self::Size(width, height) => format!("{width}x{height}"),
            Self::Ratio(width, height) => format!("{width}:{height}"),
        }
    }
}

/// The region from `from` towards `to` with these proportions, cut down where
/// the ground ends rather than deformed.
pub fn proportioned(from: Pixel, to: Pixel, (across, down): (u32, u32), limits: Frame) -> Frame {
    let (across, down) = (f64::from(across), f64::from(down));
    let room = |from: i32, to: i32, length: u32| {
        let room = if to < from {
            from + 1
        } else {
            length as i32 - from
        };
        f64::from(room)
    };
    let asked = |from: i32, to: i32| f64::from(from.abs_diff(to) + 1);
    let width = asked(from.x, to.x)
        .max(asked(from.y, to.y) * across / down)
        .min(room(from.x, to.x, limits.width))
        .min(room(from.y, to.y, limits.height) * across / down);
    let height = width * down / across;
    let (width, height) = (
        width.round().max(1.0) as u32,
        height.round().max(1.0) as u32,
    );
    let start = |from: i32, to: i32, length: u32| {
        if to < from {
            (from + 1 - length as i32).max(0) as u32
        } else {
            from as u32
        }
    };
    Frame::new(
        start(from.x, to.x, width),
        start(from.y, to.y, height),
        width,
        height,
    )
    .intersection(limits)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_size_a_proportion_or_nothing_can_be_typed() {
        for (words, shape) in [
            ("1280x720", Ok(Shape::Size(1280, 720))),
            (" 1280 X 720 ", Ok(Shape::Size(1280, 720))),
            ("1280*720", Ok(Shape::Size(1280, 720))),
            ("16:9", Ok(Shape::Ratio(16, 9))),
            ("16/9", Ok(Shape::Ratio(16, 9))),
            ("", Ok(Shape::Free)),
            ("  ", Ok(Shape::Free)),
            // The top row of a French keyboard, without Shift.
            ("&éèàxèéà", Ok(Shape::Size(1270, 720))),
            ("&-:ç", Ok(Shape::Ratio(16, 9))),
            ("0x720", Err(NotAShape)),
            ("1280", Err(NotAShape)),
            ("1280x", Err(NotAShape)),
            ("16:0", Err(NotAShape)),
            ("99999:1", Err(NotAShape)),
            ("99999999999x1", Err(NotAShape)),
            ("wide", Err(NotAShape)),
        ] {
            assert_eq!(Shape::read(words), shape, "{words}");
        }
        for shape in [Shape::Free, Shape::Size(30, 20), Shape::Ratio(4, 3)] {
            assert_eq!(Shape::read(&shape.written()), Ok(shape));
        }
    }

    #[test]
    fn proportions_hold_in_each_direction_and_at_the_edge() {
        let limits = Frame::new(0, 0, 1000, 600);
        let from = Pixel::new(500, 300);
        for (to, expected) in [
            ((659, 310), Frame::new(500, 300, 160, 90)),
            ((341, 310), Frame::new(341, 300, 160, 90)),
            ((341, 290), Frame::new(341, 211, 160, 90)),
            // The height decides when it is the larger part.
            ((510, 389), Frame::new(500, 300, 160, 90)),
            // No room for the whole width: smaller, not another shape.
            ((999, 599), Frame::new(500, 300, 500, 281)),
        ] {
            let to = Pixel::new(to.0, to.1);
            assert_eq!(proportioned(from, to, (16, 9), limits), expected);
        }
        let corner = Pixel::new(999, 599);
        let region = proportioned(corner, corner, (1, 100), limits);
        assert!(limits.holds(region) && !region.is_empty(), "{region:?}");
    }
}
