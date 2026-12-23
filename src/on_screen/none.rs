//! Windows and macOS: a photo has no place there yet.

use super::{Answer, Request};
use std::path::PathBuf;

pub fn ask(_request: &Request) -> Answer {
    Answer::NotHere
}

pub fn take_away(_photos: Vec<PathBuf>) {}
