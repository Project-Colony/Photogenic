//! How well a distance explains all that is seen, and not only what the voters say.

use super::bars::Bars;
use super::page::{Bits, CELLS, Side, count, is_same, is_same_cell, runs};
use super::votes::{PART, QUORUM, Score};
use std::ops::Range;

/// After a jump, or beside something that hides the page, it needs so many times the
/// voters.
pub const SURE: usize = 4;
/// The figures of a list are not higher than so many lines, or than its other words.
const FIGURE: usize = 24;
/// Among so many lines, one can differ.
const EXACT: usize = 100;

/// Which cells of the new picture are the ones of the page, for a distance.
pub struct Fit {
    pub by: isize,
    /// What could be compared, on each line.
    seen: Vec<Bits>,
    /// What says something, and is not under a bar.
    telling: Vec<Bits>,
    different: Vec<Bits>,
    /// What is different and not because of a bar.
    strange: Vec<Bits>,
    /// Also without what is as small as a figure and has stayed. It can be a figure
    /// of a list: enough to compare two distances, not to believe one.
    odd: Vec<Bits>,
    /// How many cells say something that only a bar explains.
    excused: usize,
}

impl Fit {
    pub fn new<O, N>(old: &Side<O>, new: &Side<N>, by: isize) -> Self
    where
        O: Fn(usize, usize) -> bool,
        N: Fn(usize, usize) -> bool,
    {
        let lines = new.sketch.len();
        let mut fit = Self {
            by,
            seen: vec![0; lines],
            telling: vec![0; lines],
            different: vec![0; lines],
            strange: Vec::new(),
            odd: Vec::new(),
            excused: 0,
        };
        for line in 0..lines {
            for cell in 0..CELLS {
                let there = old.seen(line, by, cell);
                let Some(there) = there.filter(|_| !(new.is_hidden)(line, cell)) else {
                    continue;
                };
                let bit = 1 << cell;
                fit.seen[line] |= bit;
                let above = new.sketch[line.saturating_sub(1)][cell];
                if !is_same(new.sketch[line][cell], above) {
                    fit.telling[line] |= bit;
                }
                if !is_same_cell(new.line(line), old.line(there), cell) {
                    fit.different[line] |= bit;
                }
            }
        }
        fit.strange = fit.different.clone();
        fit.odd = fit.different.clone();
        fit
    }

    /// Something that stays on the screen can explain a difference, here or where the
    /// page was.
    pub fn beside(mut self, bars: &Bars) -> Self {
        let there = |line: usize| {
            let there = usize::try_from(line as isize + self.by).ok();
            there.filter(|there| *there < bars.others.len())
        };
        for (line, strange) in self.strange.iter_mut().enumerate() {
            *strange &= !(bars.on(line) | there(line).map_or(0, |line| bars.on(line)));
        }
        self.odd.clone_from(&self.strange);
        for (line, large) in large(&self.strange).into_iter().enumerate() {
            let stayed = |line: usize| bars.others.get(line).copied().unwrap_or(0);
            let has_stayed = stayed(line) | there(line).map_or(0, stayed);
            self.strange[line] &= !(has_stayed & large);
            self.odd[line] &= !has_stayed;
        }
        for (line, telling) in self.telling.iter_mut().enumerate() {
            let excused = *telling & self.different[line] & !self.strange[line];
            self.excused += excused.count_ones() as usize;
            *telling &= !excused;
        }
        self
    }

    /// The cells of a line of `bits` that `other` explains, or does not see. What
    /// neither does is not the page: a film, or a status line, which is at the same
    /// place of the old picture for both.
    fn alone(&self, bits: &[Bits], other: &Self, others: &[Bits], line: usize) -> Bits {
        let in_the_other = usize::try_from(line as isize + self.by - other.by).ok();
        let there = in_the_other.and_then(|line| others.get(line));
        bits[line] & !others[line] & !there.copied().unwrap_or(0)
    }

    /// How many cells only one of the two explains.
    pub fn against(&self, other: &Self) -> Score {
        let sum = |fit: &Self, other: &Self| {
            let lines = 0..fit.seen.len();
            count(lines.map(|line| {
                let alone = fit.alone(&fit.odd, other, &other.odd, line);
                alone & other.seen[line]
            }))
        };
        Score {
            better: sum(other, self),
            worse: sum(self, other),
        }
    }

    /// Whether `other` is out of the question next to this one. If it `can_be` the
    /// right one, a small difference is not enough.
    pub fn beats(&self, other: &Self, can_be: bool) -> bool {
        let score = self.against(other);
        let wrong_beside = |fit: &Self, other: &Self| {
            let lines = 0..fit.odd.len();
            count(lines.map(|line| fit.alone(&fit.odd, other, &other.odd, line)))
        };
        let (wrong, its_wrong) = (wrong_beside(self, other), wrong_beside(other, self));
        let share = |wrong: usize, right: usize| wrong as f32 / (wrong + right).max(1) as f32;
        // With few of them, this one could have been lucky.
        let mine = share(wrong + 3, self.voters());
        let its = share(its_wrong, other.voters());
        // They can see parts that are far from each other, or the other one only a small
        // part, where the page repeats itself.
        let is_much_better = mine * PART as f32 <= its;
        let is_a_part = other.voters() * PART <= self.voters() && wrong * EXACT <= self.voters();
        let is_a_match = self.voters() * PART >= other.voters();
        let is_clear = score.is_clear()
            || !can_be && (score.worse <= score.better || mine * 3.0 < its || !other.is_seen());
        score.worse == 0 && (is_much_better || is_a_part)
            || is_clear && is_a_match && (mine < its || !other.is_seen())
    }

    /// Whether there is enough of the page beside what hides it.
    pub fn is_seen(&self) -> bool {
        let voters = self.voters();
        let lines = self.seen.iter().filter(|line| **line != 0).count();
        match self.excused {
            _ if lines < FIGURE => false,
            0 => voters >= QUORUM,
            excused => voters >= SURE * QUORUM && 2 * voters >= excused,
        }
    }

    /// How many cells say something.
    pub fn voters(&self) -> usize {
        count(self.telling.iter().copied())
    }

    /// The same all over, but for something that floats or plays over a small part of
    /// it: that is higher than a figure.
    pub fn is_exact(&self) -> bool {
        const SMALL: usize = 16;
        let objects = large(&self.different);
        let hidden = self.strange.iter().zip(&objects);
        let hidden = count(hidden.map(|(strange, object)| strange & object));
        let figures = self.strange.iter().zip(&objects);
        let figures: Vec<_> = figures.map(|(strange, object)| strange & !object).collect();
        let lines = |lines: &[Bits]| lines.iter().filter(|line| **line != 0).count();
        lines(&figures) * EXACT <= lines(&self.seen)
            && hidden * SMALL <= count(self.seen.iter().copied())
    }

    /// A film, a button that floats or a picture that has come is somewhere, and larger
    /// than a word. The figures of a list are on each of its rows, all along the screen.
    pub fn is_wrong_everywhere(&self) -> bool {
        const MANY: usize = 4;
        let seen = self.seen.iter().filter(|line| **line != 0).count();
        let rows = runs(self.telling.iter().map(|line| *line != 0));
        let height: usize = rows.iter().map(Range::len).sum();
        let small = FIGURE.max(2 * height / rows.len().max(1));
        (0..CELLS).any(|cell| {
            let mut figures = runs(self.strange.iter().map(|line| line >> cell & 1 == 1));
            figures.retain(|lines| lines.len() <= small);
            let [first, .., last] = figures.as_slice() else {
                return false;
            };
            figures.len() >= MANY && (last.end - first.start) * 2 > seen
        })
    }
}

/// What is higher than a figure, with its sides: something round is not as high there.
fn large(bits: &[Bits]) -> Vec<Bits> {
    let runs_of = |cell: usize| runs(bits.iter().map(move |line| line >> cell & 1 == 1));
    let all: [Vec<Range<usize>>; CELLS] = std::array::from_fn(runs_of);
    let is_high = |lines: &Range<usize>| lines.len() > FIGURE;
    let is_beside = |lines: &Range<usize>, cell: Option<usize>| {
        let beside = cell.and_then(|cell| all.get(cell));
        let mut high = beside.into_iter().flatten().filter(|run| is_high(run));
        high.any(|run| run.start <= lines.start && lines.end <= run.end)
    };
    let mut large = vec![0; bits.len()];
    for (cell, runs) in all.iter().enumerate() {
        for lines in runs {
            let sides = [cell.checked_sub(1), Some(cell + 1)];
            if is_high(lines) || sides.into_iter().any(|side| is_beside(lines, side)) {
                for line in &mut large[lines.clone()] {
                    *line |= 1 << cell;
                }
            }
        }
    }
    large
}
