//! Numbered badges. A badge does not know its number: it is counted among the
//! badges of its series, see `Document::number`.

use iced::Point;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Badge {
    /// The middle of the disc.
    pub at: Point,
    /// Badges are counted among the ones of the same series.
    pub series: u32,
    pub count: Count,
    /// The number that was given to it by hand, or kept. The badges after it go
    /// on from there.
    pub set: Option<usize>,
}

/// How a series is counted and written.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Count {
    #[default]
    Digits,
    Small,
    Capital,
    /// Digits that stay the same when another badge goes, for who has already
    /// written about number 4.
    Fixed,
}

impl Count {
    pub fn label(self, number: usize) -> String {
        match self {
            Self::Digits | Self::Fixed => number.to_string(),
            Self::Small => letters(number, b'a'),
            Self::Capital => letters(number, b'A'),
        }
    }
}

/// a to z, then aa, ab, as the columns of a spreadsheet.
fn letters(mut number: usize, first: u8) -> String {
    let mut letters = Vec::new();
    while number > 0 {
        let rank = ((number - 1) % 26) as u8;
        letters.push(char::from(first + rank));
        number = (number - 1) / 26;
    }
    letters.iter().rev().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_go_on_after_z() {
        let written = |number| Count::Small.label(number);
        assert_eq!(
            [1, 26, 27, 52, 53].map(written),
            ["a", "z", "aa", "az", "ba"]
        );
        assert_eq!(Count::Capital.label(702), "ZZ");
        assert_eq!(Count::Capital.label(703), "AAA");
        assert_eq!(Count::Fixed.label(12), "12");
    }
}
