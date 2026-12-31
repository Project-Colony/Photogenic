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

pub struct Sides {
    columns: Vec<Column>,
    /// For each group of [`STEP`] lines of the screen, how often each column was the page
    /// there, and how often it was something else.
    lines: Vec<Vec<(u16, u16)>>,
    looks: usize,
}

/// Not every line is read, but other ones each time: the lines of a text can be as far
/// from each other as some of these steps.
const STEP: usize = 3;
const SAME: u8 = 2;

impl Sides {
    /// For lines of so many bytes.
    pub fn new(stride: usize) -> Self {
        Self {
            columns: vec![Column::default(); stride / 4],
            lines: Vec::new(),
            looks: 0,
        }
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
        self.looks += 1;
        for line in lines.clone().skip(self.looks % STEP).step_by(STEP) {
            let there = usize::try_from(line as isize + by).ok();
            let there = there.filter(|there| has_moved[line] && lines.contains(there));
            let Some(there) = there else {
                continue;
            };
            let pixels = |page: &'a Page, line| page.line(line).as_chunks::<4>().0;
            let (now, before) = (pixels(new, line), pixels(old, line));
            let (above, page) = (pixels(new, line.saturating_sub(1)), pixels(old, there));
            let group = line / STEP;
            if self.lines.len() <= group {
                self.lines.resize(group + 1, Vec::new());
            }
            let counts = &mut self.lines[group];
            counts.resize(self.columns.len(), (0, 0));
            let columns = self.columns.iter_mut().zip(counts).enumerate();
            for (index, (column, (seen, other))) in columns {
                let is_page = !differ(&now[index], &page[index]);
                *seen = seen.saturating_add(u16::from(is_page));
                *other = other.saturating_add(u16::from(!is_page));
                column.changed += usize::from(differ(&now[index], &before[index]));
                column.stayed += usize::from(!is_page);
                column.moved += usize::from(is_page && differ(&now[index], &above[index]));
            }
        }
    }

    /// The columns of the two bars, each from its side of the page.
    pub fn bars(&self) -> [Range<usize>; 2] {
        let width = |indices: &mut dyn Iterator<Item = usize>| {
            // The others can be a part of either: the last sure one counts, with the end
            // of the letter that it is in.
            let column = |index: &usize| self.columns[*index];
            let indices: Vec<_> = indices
                .take_while(|index| !column(index).is_page())
                .collect();
            let last = indices.iter().rposition(|index| column(index).is_bar());
            last.map_or(0, |last| {
                let rest = indices[last..].iter();
                let rest = rest.take_while(|index| column(index).has_ink()).count();
                let widths = [last + rest, last + 1];
                let mut widths = widths.into_iter();
                let sure = widths.find(|width| self.is_sure(&indices[..*width]));
                sure.unwrap_or(0)
            })
        };
        let count = self.columns.len();
        let (left, right) = (width(&mut (0..count)), width(&mut (0..count).rev()));
        if left + right >= count {
            // Nothing would be left of the page.
            return [0..0, count..count];
        }
        [0..left, count - right..count]
    }

    /// Whether there is a bar in these columns, or only something that stays over the
    /// page there, such as the cursor of an editor: what is painted over is lost.
    fn is_sure(&self, columns: &[usize]) -> bool {
        const PLACES: usize = 3;
        /// The space between two words of a menu, in groups of lines.
        const APART: usize = 2;
        const TIMES: u16 = 3;
        /// The blank under the thumb of a scroll bar looks like the blank of the page.
        const HARDLY: usize = 40;
        let sum = |count: fn(&Column) -> usize| -> usize {
            let counts = columns.iter().map(|index| count(&self.columns[*index]));
            counts.sum()
        };
        if sum(|column| column.moved) * HARDLY <= sum(|column| column.stayed) {
            return true;
        }
        let stays = |group: &Vec<(u16, u16)>| {
            let mut counts = columns.iter().filter_map(|index| group.get(*index));
            counts.any(|(page, other)| *other >= TIMES && other / 2 > *page)
        };
        let mut places = 0;
        let mut last = None;
        for group in (0..self.lines.len()).filter(|group| stays(&self.lines[*group])) {
            places += usize::from(last.is_none_or(|last| group - last > APART));
            last = Some(group);
        }
        places >= PLACES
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
