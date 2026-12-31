//! What stays on the screen while the page moves under it: a header, a status line,
//! a button that floats, with whatever plays or is counted in them.
//!
//! Something that never changes is not enough to say so, and something that does can
//! be there as well. What proves it is the page: a place of the screen that does not
//! show what the page has there is not the page.

use super::page::{CELLS, Page, is_same_cell};

/// How often a place was the page, and how often it was something else.
#[derive(Debug, Clone, Copy, Default)]
struct Seen {
    page: u32,
    other: u32,
}

#[derive(Debug, Clone)]
struct Line {
    cells: [Seen; CELLS],
    /// It has not changed since the first movement.
    is_the_same: bool,
}

/// Empty before the first movement.
#[derive(Debug, Clone, Default)]
pub struct Stays(Vec<Line>);

impl Stays {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Whether this cell of the screen is known not to be the page.
    pub fn is_known(&self, line: usize, cell: usize) -> bool {
        /// A film that goes past is not the page either, for a while.
        const TIMES: u32 = 3;
        let seen = self.0.get(line).map(|line| line.cells[cell]);
        seen.is_some_and(|seen| seen.other > 0 && seen.page * TIMES <= seen.other)
    }

    /// Learns from two pictures, the page having moved by so many lines in between.
    /// Says for each line of the new one whether something on it has moved with the page.
    pub fn look(&mut self, old: &Page, new: &Page, by: isize) -> Vec<bool> {
        let lines = new.lines();
        if self.0.len() != lines {
            let line = Line {
                cells: [Seen::default(); CELLS],
                is_the_same: true,
            };
            self.0 = vec![line; lines];
        }
        let mut moved = vec![false; lines];
        let mut was_page = [false; CELLS];
        for (line, has_moved) in moved.iter_mut().enumerate() {
            let (now, before) = (new.line(line), old.line(line));
            let is_kept: [bool; CELLS] =
                std::array::from_fn(|cell| is_same_cell(now, before, cell));
            self.0[line].is_the_same &= is_kept.iter().all(|is_kept| *is_kept);
            let there = usize::try_from(line as isize + by).ok();
            let Some(there) = there.filter(|there| *there < lines) else {
                was_page = [false; CELLS];
                continue;
            };
            for (cell, is_kept) in is_kept.into_iter().enumerate() {
                let is_page = is_same_cell(now, old.line(there), cell);
                // With what is above it: the blank under a word is like any other.
                let is_whole = is_page && was_page[cell] && new.is_telling(line, cell);
                was_page[cell] = is_page;
                *has_moved |= is_whole && !is_kept;
                // Either of the two places can be the one that is not the page.
                for line in [line, there] {
                    let seen = &mut self.0[line].cells[cell];
                    seen.page += u32::from(is_whole);
                    seen.other += u32::from(!is_page);
                }
            }
        }
        moved
    }

    /// How many lines are not the page, from the first one down and from the last one
    /// up.
    pub fn ends(&self) -> (usize, usize) {
        /// A cell can look like the page by accident.
        const TIMES: u32 = 40;
        let is_fixed = |line: &&Line| {
            let (page, other) = line.cells.iter().fold((0, 0), |(page, other), seen| {
                (page + seen.page, other + seen.other)
            });
            if line.is_the_same {
                page <= other
            } else {
                other > 0 && page * TIMES <= other
            }
        };
        let first = self.0.iter().take_while(is_fixed).count();
        let last = self.0.iter().rev().take_while(is_fixed).count();
        (first, last)
    }
}
