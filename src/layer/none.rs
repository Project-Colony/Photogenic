//! Windows and macOS: nothing is captured, so nothing has to be laid over the
//! screens.

use super::{Marks, Part, Seen, Spec, Touch};

pub enum Layers {}

impl Layers {
    pub fn open(_specs: Vec<Spec>, _tell: impl Fn(Seen) + Send + 'static) -> Option<Self> {
        None
    }

    pub fn show(&self, _sheet: usize, _marks: Marks) {
        match *self {}
    }

    pub fn touch(&self, _sheet: usize, _touch: Touch) {
        match *self {}
    }

    pub fn put(&self, _sheet: usize, _part: Part) {
        match *self {}
    }

    pub fn lift(&self, _sheet: usize) {
        match *self {}
    }

    pub fn leave(self) {
        match self {}
    }
}
