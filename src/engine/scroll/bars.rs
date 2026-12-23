//! What seems to stay on the screen, from two pictures only: until the page has
//! moved, nothing more is known.

use super::page::{Bits, CELLS, is_same};

/// What looks like something that stays on the screen, as far as two pictures can say.
pub struct Bars {
    /// From the first line on, and up to the last one: a header and a footer.
    top: usize,
    bottom: usize,
    /// The columns of a side bar.
    columns: Bits,
    /// The contours of anything else, and what is between them: a button that floats.
    /// But the words that all of the rows of a list have can look like that too.
    pub others: Vec<Bits>,
}

impl Bars {
    pub fn new(old: &[[u8; CELLS]], new: &[[u8; CELLS]]) -> Self {
        /// Among so many lines of a side bar, one can change.
        const FEW: usize = 20;
        let lines = new.len().min(old.len());
        let is_kept = |line: usize, cell: usize| is_same(old[line][cell], new[line][cell]);
        let is_whole = |line: &usize| (0..CELLS).all(|cell| is_kept(*line, cell));
        let mut bars = Self {
            top: (0..lines).take_while(is_whole).count(),
            bottom: lines - (0..lines).rev().take_while(is_whole).count(),
            columns: 0,
            others: vec![0; lines],
        };
        for cell in 0..CELLS {
            let bit = 1 << cell;
            let changed = (0..lines).filter(|line| !is_kept(*line, cell)).count();
            if changed * FEW <= lines {
                bars.columns |= bit;
            }
            // From one contour that stayed to the next one, as long as all did. The
            // ends of the screen are as good.
            let mut last = is_kept(0, cell).then_some(0);
            for line in 1..lines {
                if !is_kept(line, cell) {
                    last = None;
                } else if !is_same(new[line][cell], new[line - 1][cell]) {
                    for between in &mut bars.others[last.unwrap_or(line)..=line] {
                        *between |= bit;
                    }
                    last = Some(line);
                }
            }
            for between in &mut bars.others[last.unwrap_or(lines)..] {
                *between |= bit;
            }
        }
        bars
    }

    /// The cells of a line that are surely not the page.
    pub fn on(&self, line: usize) -> Bits {
        if line < self.top || line >= self.bottom {
            Bits::MAX
        } else {
            self.columns
        }
    }
}
