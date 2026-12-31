//! How far a page has moved between two pictures of the same part of the screen.
//!
//! Each line is cut into cells, and a cell is worth its average brightness. Only
//! the cells that differ from the ones above say anything: a blank line looks like
//! every other. The cells that did not change are not part of the page either: a
//! fixed header, a side bar. What is left votes for the distances that are
//! possible.
//!
//! The rows of a table can differ by one figure only, so that several distances
//! look right. The pixels of the voters then say which of them explains what the
//! others do not. When none of them does, there is no answer.

use super::bars::Bars;
use super::fit::{Fit, SURE};
use super::page::{CELLS, Page, Side, cell_bytes, is_same, nothing};
use super::stays::Stays;
use super::votes::{PART, QUORUM, Trial, Voter, a_few, agrees, moving};
use std::cmp::Reverse;
use std::ops::{Range, RangeInclusive};

/// A page that has moved by more than this share of the screen, or that is found
/// again after a jump, has to be exactly the same.
const FAR: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Motion {
    Still,
    /// By so many lines. More than 0 when the page went up, for who goes down in
    /// it.
    By(isize),
    /// There is nothing in common, or not enough to be sure.
    Lost,
}

/// How `new` has moved since `old`.
pub fn between(old: &Page, new: &Page, stays: &Stays) -> Motion {
    let is_known = |line, cell| stays.is_known(line, cell);
    let bars = Bars::new(&old.sketch, &new.sketch);
    let (before, after) = (old.side(is_known), new.side(is_known));
    let come = moving(&after, &before);
    let gone = moving(&before, &after);
    let most = new.lines() as isize - 1;
    let within = -most..=most;
    let still = Fit::new(&before, &after, 0);
    // This explains what staying there does not. The few lines of a long way are not
    // enough to say so.
    let is_better = |fit: &Fit| {
        let is_long = fit.voters() * PART < still.voters();
        !is_long && fit.is_exact() && fit.against(&still).is_clear()
    };
    let has_moved = |left: &[Possible]| left.iter().any(|one| one.is_enough && is_better(&one.fit));
    if come.len() < QUORUM && gone.len() < QUORUM {
        // The pointer, or a clock. Or a few figures in a list that is all the same.
        let voters = a_few(&moving(&after, &nothing()));
        let is_enough = |fit: &Fit| fit.voters() >= SURE * QUORUM && fit.is_exact();
        let left = possible(&voters, &[], &before, &after, within, None, is_enough);
        return match the_one(&left) {
            Some(fit) if fit.by != 0 => Motion::By(fit.by),
            None if has_moved(&left) => Motion::Lost,
            _ => Motion::Still,
        };
    }
    let (come, gone) = (a_few(&come), a_few(&gone));
    let is_enough = |fit: &Fit| {
        if fit.by.unsigned_abs() * FAR > new.lines() {
            fit.is_exact()
        } else {
            !fit.is_wrong_everywhere()
        }
    };
    let left = possible(
        &come,
        &gone,
        &before,
        &after,
        within,
        Some(&bars),
        is_enough,
    );
    // A header that slides in over a list can look as if the list had moved.
    let is_still = || !has_moved(&left) && is_in_place(old, new, stays);
    match the_one(&left) {
        Some(fit) if is_better(fit) || !is_still() => Motion::By(fit.by),
        None if !is_still() => Motion::Lost,
        _ => Motion::Still,
    }
}

/// What is known of a longer picture, to look for a page in it.
pub struct Known<'a> {
    pub sketch: &'a [[u8; CELLS]],
    pub pixels: &'a [u8],
}

/// What does not move on the screen: so many lines at the top and at the bottom,
/// and the columns between these two of each line that do.
#[derive(Debug, Clone)]
pub struct Fixed {
    pub top: usize,
    pub bottom: usize,
    pub moving: Range<usize>,
}

/// The line of `known` that the first line of `page` is on, among the ones
/// `within`.
pub fn place_in(
    page: &Page,
    fixed: &Fixed,
    stays: &Stays,
    known: &Known,
    within: RangeInclusive<isize>,
) -> Option<isize> {
    let is_beside = |cell| {
        let bytes = cell_bytes(cell, page.stride);
        bytes.start < fixed.moving.start * 4 || bytes.end > fixed.moving.end * 4
    };
    // The longer picture has the header at its top too, and the footer at its end.
    // Whatever floats is still where the screen was at either end.
    let is_under =
        |line: usize, lines: usize| line < fixed.top || line >= lines.saturating_sub(fixed.bottom);
    let (screen, lines) = (page.lines(), known.sketch.len());
    let end = lines.saturating_sub(screen);
    let new = page
        .side(|line, cell| is_under(line, screen) || is_beside(cell) || stays.is_known(line, cell));
    let old = Side {
        stride: page.stride,
        pixels: known.pixels,
        sketch: known.sketch,
        is_hidden: |line: usize, cell: usize| {
            is_under(line, lines)
                || is_beside(cell)
                || stays.is_known(line, cell)
                || line >= end && stays.is_known(line - end, cell)
        },
    };
    let voters = a_few(&moving(&new, &nothing()));
    let left = possible(&voters, &[], &old, &new, within, None, |fit| {
        fit.voters() >= SURE * QUORUM && fit.is_exact()
    });
    the_one(&left).map(|fit| fit.by)
}

/// A distance that the voters do not rule out.
struct Possible {
    trial: Trial,
    fit: Fit,
    /// It could be believed, if it were the only one.
    is_enough: bool,
}

/// The only distance that explains what is seen: the one that puts all of the others
/// out of the question.
fn the_one(left: &[Possible]) -> Option<&Fit> {
    /// In a plain picture, the next lines look as good.
    const NEXT: usize = 2;
    let is_alone = |one: &&Possible| {
        let by = one.fit.by;
        let mut others = left.iter().filter(|other| other.fit.by != by);
        one.is_enough
            && others.all(|other| {
                let is_next = by.abs_diff(other.fit.by) <= NEXT;
                one.fit.beats(&other.fit, other.is_enough)
                    || is_next
                        && !other.fit.beats(&one.fit, true)
                        && !other.trial.is_closer(&one.trial)
            })
    };
    left.iter().find(is_alone).map(|one| &one.fit)
}

/// The distances that explain most of what the voters see: a line of the new picture is
/// so many lines further in the old one. `is_enough` says whether one can be believed.
fn possible<O, N>(
    come: &[Voter],
    gone: &[Voter],
    old: &Side<O>,
    new: &Side<N>,
    within: RangeInclusive<isize>,
    bars: Option<&Bars>,
    is_enough: impl Fn(&Fit) -> bool,
) -> Vec<Possible>
where
    O: Fn(usize, usize) -> bool,
    N: Fn(usize, usize) -> bool,
{
    /// So many of the ones with the most voters, and of the ones that the fewest are
    /// against.
    const MOST: usize = 16;
    let mut possible: Vec<(isize, usize, usize)> = within
        .filter_map(|by| {
            let (mut same, mut others) = (0, 0);
            let mut count = |here: u8, there: Option<u8>| match there {
                Some(there) if is_same(here, there) => same += 1,
                Some(_) => others += 1,
                None => {}
            };
            for Voter { line, cell } in come {
                let there = old.seen(*line, by, *cell);
                let there = there.map(|there| old.sketch[there][*cell]);
                count(new.sketch[*line][*cell], there);
            }
            for Voter { line, cell } in gone {
                let there = new.seen(*line, -by, *cell);
                let there = there.map(|there| new.sketch[there][*cell]);
                count(old.sketch[*line][*cell], there);
            }
            agrees(same, others).then_some((by, same, others))
        })
        .collect();
    possible.sort_by_key(|(_, same, others)| Reverse(*same as isize - 2 * *others as isize));
    let mut chosen: Vec<isize> = possible.iter().take(MOST).map(|(by, ..)| *by).collect();
    possible.sort_by_key(|(_, same, others)| (others * 1000 / (same + others), Reverse(*same)));
    chosen.extend(possible.iter().take(MOST).map(|(by, ..)| *by));
    chosen.sort_unstable();
    chosen.dedup();

    let trials = chosen
        .iter()
        .filter_map(|by| Trial::new(*by, come, gone, old, new));
    let trials: Vec<Trial> = trials.collect();
    let is_left: Vec<bool> = trials
        .iter()
        .map(|trial| !trials.iter().any(|other| other.beats(trial)))
        .collect();
    let left = trials
        .into_iter()
        .zip(is_left)
        .filter(|(_, is_left)| *is_left);
    left.map(|(trial, _)| {
        let mut fit = Fit::new(old, new, trial.by);
        if let Some(bars) = bars {
            fit = fit.beside(bars);
        }
        let is_enough = fit.is_seen() && is_enough(&fit);
        Possible {
            trial,
            fit,
            is_enough,
        }
    })
    .collect()
}

/// The cells of `new` that say something, and whether each was there in `old`: the
/// same to the last bit, with what is above it. The blank under a word looks like the
/// one under another word.
fn telling<'a>(old: &'a Page, new: &'a Page) -> impl Iterator<Item = (usize, usize, bool)> + 'a {
    let is_kept = |line: usize, cell: usize| {
        let bytes = cell_bytes(cell, new.stride);
        is_same(new.sketch[line][cell], old.sketch[line][cell])
            && new.line(line)[bytes.clone()] == old.line(line)[bytes]
    };
    (1..new.lines().min(old.lines()))
        .flat_map(|line| (0..CELLS).map(move |cell| (line, cell)))
        .filter(|(line, cell)| new.is_telling(*line, *cell))
        .map(move |(line, cell)| (line, cell, is_kept(line, cell) && is_kept(line - 1, cell)))
}

/// Whether the page is where it was, and only a part of it is not the same: a film
/// plays, or a picture has come.
///
/// What says so is what has not changed above or below that part. What stays on the
/// screen in any case says nothing. As long as nobody has scrolled, a header is not
/// known for one, so there has to be much more.
pub fn is_in_place(old: &Page, new: &Page, stays: &Stays) -> bool {
    /// So many times what has not changed is enough.
    const KNOWN: usize = 8;
    const UNKNOWN: usize = 1;
    /// Fewer cells than this in a column are the pointer, or a caret.
    const FEW: usize = 3;
    let (mut changed, mut same) = ([0; CELLS], [0; CELLS]);
    for (line, cell, is_kept) in telling(old, new) {
        if stays.is_known(line, cell) {
            continue;
        }
        if is_kept {
            same[cell] += 1;
        } else {
            changed[cell] += 1;
        }
    }
    let columns = (0..CELLS).filter(|cell| changed[*cell] >= FEW);
    let (changed, same) = columns.fold((0, 0), |(all, kept), cell| {
        (all + changed[cell], kept + same[cell])
    });
    let times = if stays.is_empty() { UNKNOWN } else { KNOWN };
    let is_most = same >= 2 * QUORUM && same * times >= changed;
    let is_hidden = |line, cell| stays.is_known(line, cell);
    // The numbers of a list change too, when it has gone by whole rows.
    (changed < QUORUM || is_most)
        && !Fit::new(&old.side(is_hidden), &new.side(is_hidden), 0).is_wrong_everywhere()
}
