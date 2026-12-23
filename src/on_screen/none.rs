//! Windows and macOS: a photo has no place there yet.

use super::{Answer, Request};

pub fn ask(_request: &Request) -> Answer {
    Answer::NotHere
}
