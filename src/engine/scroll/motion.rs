//! How far a page has moved between two pictures of the same part of the screen.
//!
//! Each line is cut into cells, and a cell is worth its average brightness. Only
//! the cells that differ from the ones above or below say anything: a blank
//! line looks like every other. The cells that did not change are not part of the
//! page either: a fixed header, a side bar. What is left votes for a distance,
//! and the pixels have the last word.

use std::ops::{Range, RangeInclusive};

/// The cells of a line.
pub const CELLS: usize = 24;
/// Two cells are the same up to this difference.
const SAME: u8 = 2;
/// The most cells that vote, for each of the two pictures.
const VOTERS: usize = 400;
/// The fewest that can decide.
const QUORUM: usize = 14;
/// What a cell that disagrees takes back. Three out of five have to agree: a
/// film can play in the page.
const AGAINST: f32 = 1.5;
/// The most that the channels of two equal cells differ, on average: a desktop
/// can round a colour in another way.
const CLOSE: u32 = 4;

/// A page that has moved by more than this share of the screen, or that is found
/// again after a jump, has to be exactly the same: two parts of a list can differ by
/// one number only.
const FAR: usize = 3;
/// Among so many lines, one can differ.
const EXACT: usize = 100;

/// One picture of the part that scrolls, in lines across the way of the page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    /// The bytes of a line.
    pub stride: usize,
    /// Red, green, blue and alpha.
    pub pixels: Vec<u8>,
    pub sketch: Vec<[u8; CELLS]>,
}

impl Page {
    /// `length` is the pixels of a line.
    pub fn new(length: usize, pixels: Vec<u8>) -> Self {
        let stride = length * 4;
        let sketch = pixels.chunks_exact(stride).map(sketch_of).collect();
        Self {
            stride,
            pixels,
            sketch,
        }
    }

    pub fn lines(&self) -> usize {
        self.sketch.len()
    }

    pub fn line(&self, line: usize) -> &[u8] {
        &self.pixels[line * self.stride..(line + 1) * self.stride]
    }
}

/// The bytes of a cell, in a line of so many.
fn cell_bytes(cell: usize, stride: usize) -> Range<usize> {
    let pixels = stride / 4;
    cell * pixels / CELLS * 4..(cell + 1) * pixels / CELLS * 4
}

fn sketch_of(line: &[u8]) -> [u8; CELLS] {
    std::array::from_fn(|cell| {
        let pixels = line[cell_bytes(cell, line.len())].as_chunks::<4>().0;
        let light: u64 = pixels
            .iter()
            .map(|[red, green, blue, _]| {
                u64::from(*red) * 77 + u64::from(*green) * 150 + u64::from(*blue) * 29
            })
            .sum();
        (light / 256 / pixels.len().max(1) as u64) as u8
    })
}

/// A cell that says something.
#[derive(Debug, Clone, Copy)]
struct Voter {
    line: usize,
    cell: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Motion {
    Still,
    /// By so many lines. More than 0 when the page went up, for who goes down in
    /// it.
    By(isize),
    /// There is nothing in common, or not enough to be sure.
    Lost,
}

fn is_same(a: u8, b: u8) -> bool {
    a.abs_diff(b) <= SAME
}

/// The cells of `page` that differ from the line above, and that are not the same
/// in `other` at the same place.
fn moving(page: &[[u8; CELLS]], other: &[[u8; CELLS]]) -> Vec<Voter> {
    let mut voters = Vec::new();
    for line in 1..page.len() {
        for cell in 0..CELLS {
            let now = page[line][cell];
            let is_telling = !is_same(now, page[line - 1][cell]);
            let is_fixed = other
                .get(line)
                .is_some_and(|other| is_same(now, other[cell]));
            if is_telling && !is_fixed {
                voters.push(Voter { line, cell });
            }
        }
    }
    voters
}

/// The cells of a header, of a footer or of a side bar: they say something, and did
/// not change. What the page has under them cannot be compared.
fn bars(old: &[[u8; CELLS]], new: &[[u8; CELLS]]) -> Vec<[bool; CELLS]> {
    let is_bar = |line: usize, cell: usize| {
        is_same(old[line][cell], new[line][cell])
            && line > 0
            && !is_same(new[line][cell], new[line - 1][cell])
    };
    let lines = 0..new.len().min(old.len());
    let is_whole = |line: &usize| {
        let mut cells = old[*line].iter().zip(new[*line]);
        cells.all(|(old, new)| is_same(*old, new))
    };
    // All of the lines at both ends, with the blank between their words.
    let top = lines.clone().take_while(is_whole).count();
    let bottom = lines.end - lines.clone().rev().take_while(is_whole).count();
    lines
        .map(|line| {
            let is_end = line < top || line >= bottom;
            std::array::from_fn(|cell| is_end || is_bar(line, cell))
        })
        .collect()
}

fn is_barred(bars: &[[bool; CELLS]], line: usize, cell: usize) -> bool {
    bars.get(line).is_some_and(|line| line[cell])
}

/// Some of them, from everywhere.
fn a_few(voters: Vec<Voter>) -> Vec<Voter> {
    let step = voters.len().div_ceil(VOTERS).max(1);
    voters.into_iter().step_by(step).collect()
}

/// The cells that stay on the screen while the page moves: words of a header, of a
/// side bar, of a button that floats. Empty before the first movement.
#[derive(Debug, Clone, Default)]
pub struct Stays(Vec<[bool; CELLS]>);

impl Stays {
    /// Learns from two pictures, the page having moved in between.
    pub fn look(&mut self, old: &Page, new: &Page) {
        self.0.resize(new.lines(), [false; CELLS]);
        for (line, cell, is_kept) in telling(old, new) {
            self.0[line][cell] |= is_kept;
        }
    }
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
        .filter(|(line, cell)| !is_same(new.sketch[*line][*cell], new.sketch[line - 1][*cell]))
        .map(move |(line, cell)| (line, cell, is_kept(line, cell) && is_kept(line - 1, cell)))
}

/// How `new` has moved since `old`.
pub fn between(old: &Page, new: &Page, stays: &Stays) -> Motion {
    let come = moving(&new.sketch, &old.sketch);
    let gone = moving(&old.sketch, &new.sketch);
    if come.len() < QUORUM && gone.len() < QUORUM {
        return Motion::Still;
    }
    let (come, gone) = (a_few(come), a_few(gone));
    let bars = bars(&old.sketch, &new.sketch);
    let most = new.lines() as isize - 1;
    // Nothing that has moved is where it was, so 0 never wins.
    match shift(&come, &gone, &old.sketch, &new.sketch, &bars, -most..=most) {
        Some(by)
            if is_true(&come, &gone, old, new, &bars, by)
                && (by.unsigned_abs() * FAR <= new.lines()
                    || is_exact(new, &old.pixels, by, |_, line, cell| {
                        is_barred(&bars, line, cell)
                    })) =>
        {
            Motion::By(by)
        }
        _ if is_in_place(old, new, stays) => Motion::Still,
        _ => Motion::Lost,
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
    known: &Known,
    within: RangeInclusive<isize>,
) -> Option<isize> {
    let lines = fixed.top..page.lines().saturating_sub(fixed.bottom);
    let is_moving = |cell| {
        let bytes = cell_bytes(cell, page.stride);
        bytes.start >= fixed.moving.start * 4 && bytes.end <= fixed.moving.end * 4
    };
    let mut voters = moving(&page.sketch, &[]);
    voters.retain(|voter| lines.contains(&voter.line) && is_moving(voter.cell));
    let voters = a_few(voters);
    let by = shift(&voters, &[], known.sketch, &page.sketch, &[], within)?;
    let (mut same, mut others) = (0, 0);
    for voter in &voters {
        let line = usize::try_from(voter.line as isize + by).ok();
        if let Some(line) = line.filter(|line| *line < known.sketch.len()) {
            let line = &known.pixels[line * page.stride..(line + 1) * page.stride];
            if is_same_cell(page.line(voter.line), line, voter.cell) {
                same += 1;
            } else {
                others += 1;
            }
        }
    }
    // The longer picture has the header at its top too, and the footer at its end.
    let known_lines = fixed.top..known.sketch.len().saturating_sub(fixed.bottom);
    let is_fixed = |side, line, cell| {
        let lines = match side {
            Side::Page => &lines,
            Side::Known => &known_lines,
        };
        !lines.contains(&line) || !is_moving(cell)
    };
    let is_found = agrees(same, others) && is_exact(page, known.pixels, by, is_fixed);
    is_found.then_some(by)
}

#[derive(Clone, Copy)]
enum Side {
    Page,
    Known,
}

/// Whether the lines of `page` are the ones of `known`, `by` lines further, but for
/// the cells that do not move, on one side or the other.
fn is_exact(
    page: &Page,
    known: &[u8],
    by: isize,
    is_fixed: impl Fn(Side, usize, usize) -> bool,
) -> bool {
    let (mut all, mut others) = (0, 0);
    for line in 0..page.lines() {
        let Ok(there) = usize::try_from(line as isize + by) else {
            continue;
        };
        let Some(known) = known.get(there * page.stride..(there + 1) * page.stride) else {
            break;
        };
        let is_seen = |cell: &usize| {
            !is_fixed(Side::Page, line, *cell) && !is_fixed(Side::Known, there, *cell)
        };
        let mut seen = (0..CELLS).filter(is_seen).peekable();
        if seen.peek().is_some() {
            all += 1;
            others += usize::from(!seen.all(|cell| is_same_cell(page.line(line), known, cell)));
        }
    }
    others * EXACT <= all
}

/// The distance that most voters agree on: a line of the new picture is so many
/// lines further in the old one.
fn shift(
    come: &[Voter],
    gone: &[Voter],
    old: &[[u8; CELLS]],
    new: &[[u8; CELLS]],
    bars: &[[bool; CELLS]],
    within: RangeInclusive<isize>,
) -> Option<isize> {
    let mut best: Option<(f32, isize)> = None;
    for by in within {
        let (mut same, mut others) = (0, 0);
        let mut count = |voters: &[Voter], from: &[[u8; CELLS]], to: &[[u8; CELLS]], by: isize| {
            for Voter { line, cell } in voters {
                let place = usize::try_from(*line as isize + by).ok();
                let there = place.filter(|line| !is_barred(bars, *line, *cell));
                if let Some(there) = there.and_then(|line| to.get(line)) {
                    if is_same(from[*line][*cell], there[*cell]) {
                        same += 1;
                    } else {
                        others += 1;
                    }
                }
            }
        };
        count(come, new, old, by);
        count(gone, old, new, -by);
        if !agrees(same, others) {
            continue;
        }
        let score = same as f32 - AGAINST * others as f32;
        // In lines that repeat themselves, the shortest way is the right one.
        let is_better = best.is_none_or(|(most, chosen)| {
            score > most || score == most && by.unsigned_abs() < chosen.unsigned_abs()
        });
        if is_better {
            best = Some((score, by));
        }
    }
    best.map(|(_, by)| by)
}

fn agrees(same: usize, others: usize) -> bool {
    same >= QUORUM && same as f32 > AGAINST * others as f32
}

/// Whether the pixels say the same as the sketches.
fn is_true(
    come: &[Voter],
    gone: &[Voter],
    old: &Page,
    new: &Page,
    bars: &[[bool; CELLS]],
    by: isize,
) -> bool {
    let (mut same, mut others) = (0, 0);
    let come = come.iter().map(|voter| (voter, new, old, by));
    let gone = gone.iter().map(|voter| (voter, old, new, -by));
    for (voter, from, to, by) in come.chain(gone) {
        let there = usize::try_from(voter.line as isize + by).ok();
        let is_seen = |line: &usize| *line < to.lines() && !is_barred(bars, *line, voter.cell);
        let Some(there) = there.filter(is_seen) else {
            continue;
        };
        if is_same_cell(from.line(voter.line), to.line(there), voter.cell) {
            same += 1;
        } else {
            others += 1;
        }
    }
    agrees(same, others)
}

fn is_same_cell(a: &[u8], b: &[u8], cell: usize) -> bool {
    let bytes = cell_bytes(cell, a.len());
    let (a, b) = (&a[bytes.clone()], &b[bytes]);
    let apart: u32 = a
        .iter()
        .zip(b)
        .map(|(a, b)| u32::from(a.abs_diff(*b)))
        .sum();
    apart <= CLOSE * a.len() as u32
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
        if !is_kept {
            changed[cell] += 1;
        } else if !is_barred(&stays.0, line, cell) {
            same[cell] += 1;
        }
    }
    let columns = (0..CELLS).filter(|cell| changed[*cell] >= FEW);
    let (changed, same) = columns.fold((0, 0), |(all, kept), cell| {
        (all + changed[cell], kept + same[cell])
    });
    let times = if stays.0.is_empty() { UNKNOWN } else { KNOWN };
    changed < QUORUM || same >= 2 * QUORUM && same * times >= changed
}

/// How many lines did not change, from the first one down and from the last one
/// up.
pub fn fixed_ends(old: &Page, new: &Page) -> (usize, usize) {
    let is_fixed = |line: &usize| is_close_line(old.line(*line), new.line(*line));
    let first = (0..new.lines()).take_while(is_fixed).count();
    let last = (0..new.lines()).rev().take_while(is_fixed).count();
    (first, last)
}

fn is_close_line(a: &[u8], b: &[u8]) -> bool {
    a == b || a.iter().zip(b).all(|(a, b)| a.abs_diff(*b) <= SAME)
}
