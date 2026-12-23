//! The side bars of a page: what stays at its left and at its right while the
//! rest scrolls. They are shown once, beside the start of the strip, and not cut
//! in slices all along it.

use super::motion::Page;
use std::collections::HashMap;
use std::ops::Range;

/// What each column of pixels has done so far.
#[derive(Debug, Clone, Copy)]
struct Column {
    /// It has never changed.
    is_fixed: bool,
    /// It is not a part of the page: moving with it, it would have changed.
    stays_behind: bool,
}

pub struct Sides(Vec<Column>);

/// Not every line is read. An odd step does not follow the lines of a text.
const STEP: usize = 3;
const SAME: u8 = 2;

impl Sides {
    /// For lines of so many bytes.
    pub fn new(stride: usize) -> Self {
        let column = Column {
            is_fixed: true,
            stays_behind: false,
        };
        Self(vec![column; stride / 4])
    }

    /// Learns from two pictures, the page having moved by so many lines.
    pub fn look(&mut self, old: &Page, new: &Page, by: isize) {
        let differ = |a: &[u8; 4], b: &[u8; 4]| a.iter().zip(b).any(|(a, b)| a.abs_diff(*b) > SAME);
        for line in (0..new.lines()).step_by(STEP) {
            let now = new.line(line).as_chunks::<4>().0;
            let before = old.line(line).as_chunks::<4>().0;
            for (column, (now, before)) in self.0.iter_mut().zip(now.iter().zip(before)) {
                column.is_fixed &= !differ(now, before);
            }
            let moved = usize::try_from(line as isize + by).ok();
            if let Some(moved) = moved.filter(|line| *line < old.lines()) {
                let moved = old.line(moved).as_chunks::<4>().0;
                for (column, (now, moved)) in self.0.iter_mut().zip(now.iter().zip(moved)) {
                    column.stays_behind |= differ(now, moved);
                }
            }
        }
    }

    /// The columns of the two bars, each from its side of the page.
    pub fn bars(&self) -> [Range<usize>; 2] {
        let width = |columns: &mut dyn Iterator<Item = &Column>| {
            let fixed = columns.take_while(|column| column.is_fixed).enumerate();
            let last = fixed.filter(|(_, column)| column.stays_behind).last();
            last.map_or(0, |(index, _)| index + 1)
        };
        let count = self.0.len();
        let (left, right) = (width(&mut self.0.iter()), width(&mut self.0.iter().rev()));
        if left + right >= count {
            // Nothing would be left of the page.
            return [0..0, count..count];
        }
        [0..left, count - right..count]
    }
}

/// The most common line of a bar: what is under its words.
pub fn plain_line<'a>(page: &'a Page, bar: &Range<usize>, lines: Range<usize>) -> &'a [u8] {
    let part = |line| &page.line(line)[bar.start * 4..bar.end * 4];
    let mut counts: HashMap<&[u8], usize> = HashMap::new();
    for line in lines.clone() {
        *counts.entry(part(line)).or_default() += 1;
    }
    let most = lines.max_by_key(|line| counts[part(*line)]);
    part(most.unwrap_or(0))
}
