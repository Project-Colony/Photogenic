//! The side bars of a page: what stays at its left and at its right while the
//! rest scrolls. They are shown once, beside the start of the strip, and not cut
//! in slices all along it.

use super::page::Page;
use std::collections::HashMap;
use std::ops::Range;

/// What the pixels of a column have done so far.
#[derive(Debug, Clone, Copy, Default)]
struct Column {
    /// Not the same as before: it does not stay on the screen.
    changed: usize,
    /// Not the ones of the page.
    stayed: usize,
    /// A contour that has moved with the page. The lines of a log can all start with
    /// the same words: these do not change either.
    moved: usize,
}

impl Column {
    /// A scroll bar has a part that moves too, but not much.
    fn is_page(self) -> bool {
        const LITTLE: usize = 2;
        self.changed * LITTLE > self.stayed
    }

    /// Two links of a menu can be as far from each other as the page has gone, so a
    /// few contours can seem to move.
    fn is_bar(self) -> bool {
        const FEW: usize = 4;
        !self.is_page() && self.stayed > 0 && self.moved <= FEW * self.stayed
    }

    fn has_ink(self) -> bool {
        self.stayed + self.moved > 0
    }
}

pub struct Sides(Vec<Column>);

/// Not every line is read. An odd step does not follow the lines of a text.
const STEP: usize = 3;
const SAME: u8 = 2;

impl Sides {
    /// For lines of so many bytes.
    pub fn new(stride: usize) -> Self {
        Self(vec![Column::default(); stride / 4])
    }

    /// Learns from two pictures, the page having moved by so many lines. Only these
    /// `lines` count: the words of a header are not in a side bar. And only a line that
    /// `has_moved` proves that something on it has not.
    pub fn look<'a>(
        &mut self,
        old: &'a Page,
        new: &'a Page,
        by: isize,
        lines: Range<usize>,
        has_moved: &[bool],
    ) {
        let differ = |a: &[u8; 4], b: &[u8; 4]| a.iter().zip(b).any(|(a, b)| a.abs_diff(*b) > SAME);
        for line in lines.clone().step_by(STEP) {
            let there = usize::try_from(line as isize + by).ok();
            let there = there.filter(|there| has_moved[line] && lines.contains(there));
            let Some(there) = there else {
                continue;
            };
            let pixels = |page: &'a Page, line| page.line(line).as_chunks::<4>().0;
            let (now, before) = (pixels(new, line), pixels(old, line));
            let (above, page) = (pixels(new, line.saturating_sub(1)), pixels(old, there));
            for (index, column) in self.0.iter_mut().enumerate() {
                let is_page = !differ(&now[index], &page[index]);
                column.changed += usize::from(differ(&now[index], &before[index]));
                column.stayed += usize::from(!is_page);
                column.moved += usize::from(is_page && differ(&now[index], &above[index]));
            }
        }
    }

    /// The columns of the two bars, each from its side of the page.
    pub fn bars(&self) -> [Range<usize>; 2] {
        let width = |columns: &mut dyn Iterator<Item = &Column>| {
            // The others can be a part of either: the last sure one counts, with the end
            // of the letter that it is in.
            let columns: Vec<_> = columns.take_while(|column| !column.is_page()).collect();
            let last = columns.iter().rposition(|column| column.is_bar());
            last.map_or(0, |last| {
                let rest = columns[last..].iter();
                last + rest.take_while(|column| column.has_ink()).count()
            })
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
