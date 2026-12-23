//! The long picture that grows while the user scrolls.
//!
//! It knows where in it the last picture of the screen is, so going back adds
//! nothing. What is new goes to its end, or before its start. After a jump that is
//! too large to be followed, it goes on in another part, and the two are joined
//! once the user has come back over what is between them.

use super::motion::{Fixed, Known, Motion, between, is_in_place, place_in};
use super::page::{CELLS, Page};
use super::sides::{Sides, plain_line};
use super::stays::Stays;
use crate::engine::open::{MAX_PIXELS, MAX_SIDE};
use image::RgbaImage;
use image::imageops::{FilterType, resize};
use std::ops::{Range, RangeInclusive};

/// How many pictures in a row have to show the same unknown place: a page that
/// is still moving can be found again.
const SETTLED: u32 = 3;
/// The share of the screen, at each end, where bars slide in and out: what is seen
/// there is not written over what is known.
const EDGE: usize = 6;
/// Between two parts that could not be joined, in lines, and its stripes.
const GAP: usize = 48;
const STRIPE: usize = 16;

/// What became of a picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// Nothing new in it.
    Still,
    Grew,
    /// The place is not known, for now.
    Lost,
    /// It went on after a gap.
    Apart,
    /// The largest size is reached.
    Full,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    Down,
    /// To the right. The pictures are turned, and the strip back at the end.
    Across,
}

/// Lines that follow each other in the page.
#[derive(Default)]
struct Part {
    pixels: Vec<u8>,
    sketch: Vec<[u8; CELLS]>,
}

pub struct Strip {
    /// Not known before the first movement.
    way: Option<Way>,
    parts: Vec<Part>,
    /// The part and the line where the last picture is.
    part: usize,
    at: isize,
    last: Page,
    /// What came last came before the start. A jump to an unknown place is taken for
    /// one to that side.
    goes_back: bool,
    sides: Sides,
    stays: Stays,
    /// The last picture that could not be placed, and how many times it came.
    lost: Option<(Page, u32)>,
    is_full: bool,
    most: usize,
}

impl Part {
    fn lines(&self) -> usize {
        self.sketch.len()
    }

    /// Replaces the lines from `start` on by the ones of `page` from `from` on.
    fn write(&mut self, start: usize, page: &Page, from: usize) {
        self.sketch.truncate(start);
        self.sketch.extend_from_slice(&page.sketch[from..]);
        self.pixels.truncate(start * page.stride);
        let more = &page.pixels[from * page.stride..];
        if self.pixels.capacity() - self.pixels.len() < more.len() {
            // Twice as much would be too much for a picture of this size.
            let room = more.len().max(self.pixels.len() / 4);
            self.pixels.reserve_exact(room);
        }
        self.pixels.extend_from_slice(more);
    }

    /// Replaces the first `end` lines by the ones of `page` up to `to`.
    fn write_before(&mut self, end: usize, page: &Page, to: usize) {
        self.sketch.splice(..end, page.sketch[..to].iter().copied());
        let bytes = page.pixels[..to * page.stride].iter().copied();
        self.pixels.splice(..end * page.stride, bytes);
    }

    fn truncate(&mut self, lines: usize, stride: usize) {
        self.sketch.truncate(lines);
        self.pixels.truncate(lines * stride);
    }
}

impl Strip {
    /// Starts with what is on the screen.
    pub fn new(first: RgbaImage) -> Self {
        let last = page(first, Way::Down);
        let mut strip = Self {
            way: None,
            parts: Vec::new(),
            part: 0,
            at: 0,
            sides: Sides::new(last.stride),
            stays: Stays::default(),
            goes_back: false,
            lost: None,
            is_full: false,
            most: most_lines(last.stride),
            last,
        };
        strip.start();
        strip
    }

    /// The last picture is all there is.
    fn start(&mut self) {
        let mut part = Part::default();
        part.write(0, &self.last, 0);
        self.parts = vec![part];
        self.sides = Sides::new(self.last.stride);
        self.most = most_lines(self.last.stride);
    }

    /// Columns and rows so far, as the picture will be.
    pub fn size(&self) -> (u32, u32) {
        let lines: usize = self.kept().iter().map(|kept| kept.len()).sum();
        let lines = lines + (self.parts.len() - 1) * GAP;
        let across = (self.last.stride / 4) as u32;
        match self.way {
            Some(Way::Across) => (lines as u32, across),
            _ => (across, lines as u32),
        }
    }

    pub fn way(&self) -> Way {
        self.way.unwrap_or(Way::Down)
    }

    /// How many places are missing.
    pub fn gaps(&self) -> usize {
        self.parts.len() - 1
    }

    /// Adds what is new in the next picture of the same part of the screen.
    pub fn push(&mut self, picture: RgbaImage) -> Step {
        if self.is_full {
            return Step::Full;
        }
        let Some(way) = self.way else {
            return self.find_the_way(picture);
        };
        self.add(page(picture, way))
    }

    /// The first movement says which way the page goes.
    fn find_the_way(&mut self, picture: RgbaImage) -> Step {
        let down = page(picture, Way::Down);
        if down.pixels.len() != self.last.pixels.len() || down.stride != self.last.stride {
            return Step::Lost;
        }
        match between(&self.last, &down, &self.stays) {
            Motion::Still => return Step::Still,
            Motion::By(_) => self.way = Some(Way::Down),
            Motion::Lost => {
                let turned = |page: &Page| {
                    let pixels = transposed(&page.pixels, page.stride / 4);
                    Page::new(page.lines(), pixels)
                };
                let (first, across) = (turned(&self.last), turned(&down));
                if let Motion::By(_) = between(&first, &across, &self.stays) {
                    self.way = Some(Way::Across);
                    self.last = first;
                    self.start();
                    self.lost = None;
                    return self.add(across);
                }
                // Down is the usual way, once it is clear that the page is lost.
                let step = self.lose(down);
                if step != Step::Lost {
                    self.way = Some(Way::Down);
                }
                return step;
            }
        }
        self.lost = None;
        self.add(down)
    }

    fn add(&mut self, page: Page) -> Step {
        if page.pixels.len() != self.last.pixels.len() || page.stride != self.last.stride {
            return Step::Lost;
        }
        if page.pixels == self.last.pixels {
            self.lost = None;
            return Step::Still;
        }
        match between(&self.last, &page, &self.stays) {
            Motion::Still => {
                self.lost = None;
                if is_in_place(&self.last, &page, &self.stays) {
                    self.refresh(page);
                }
                Step::Still
            }
            Motion::By(by) => {
                let has_moved = self.stays.look(&self.last, &page, by);
                let (top, bottom) = self.stays.ends();
                let between_ends = top..page.lines().saturating_sub(bottom);
                self.sides
                    .look(&self.last, &page, by, between_ends, &has_moved);
                self.place(page, self.part, self.at + by)
            }
            Motion::Lost => match self.find(&page) {
                Some((part, at)) => self.place(page, part, at),
                None => self.lose(page),
            },
        }
    }

    /// Something has changed where the page is: a picture that came late, for one.
    fn refresh(&mut self, page: Page) {
        let (top, _) = self.stays.ends();
        let from = top.max(page.lines() / EDGE);
        let part = &mut self.parts[self.part];
        if self.at + page.lines() as isize == part.lines() as isize {
            part.write((self.at + from as isize) as usize, &page, from);
        }
        self.last = page;
    }

    /// What does not move, as far as it is known.
    fn fixed(&self) -> Fixed {
        let (top, bottom) = self.stays.ends();
        let [left, right] = self.sides.bars();
        Fixed {
            top,
            bottom,
            moving: left.end..right.start,
        }
    }

    /// Where `page` is, in all that is known.
    fn find(&self, page: &Page) -> Option<(usize, isize)> {
        let parts = self.parts.iter().enumerate();
        // The last ones first: the user has just been there.
        parts.rev().find_map(|(index, part)| {
            let most = part.lines() as isize - 1;
            Some((
                index,
                self.place_in(page, part, 1 - page.lines() as isize..=most)?,
            ))
        })
    }

    fn place_in(&self, page: &Page, part: &Part, within: RangeInclusive<isize>) -> Option<isize> {
        let known = Known {
            sketch: &part.sketch,
            pixels: &part.pixels,
        };
        place_in(page, &self.fixed(), &self.stays, &known, within)
    }

    /// `page` is at the line `at` of a part.
    fn place(&mut self, page: Page, part: usize, at: isize) -> Step {
        let (top, bottom) = self.stays.ends();
        let lines = page.lines();
        let known = self.parts[part].lines();
        let mut at = at;
        let mut step = Step::Still;
        self.lost = None;
        self.part = part;

        // What the user has just gone past is written again: a picture that came
        // late is there now, and the pointer no longer is, on a desktop that draws it.
        let edge = lines / EDGE;
        if at + lines as isize > known as isize {
            let at = at.max(0) as usize;
            let new = at + lines - known;
            let mut from = lines - (new + bottom).min(lines);
            if at + top <= known {
                from = from.max(top).min(edge.max(top));
            }
            let room = self.room(at + lines, known);
            self.parts[part].write(at + from, &page, from);
            self.parts[part].truncate(room, page.stride);
            self.goes_back = false;
            step = Step::Grew;
        } else if at < 0 {
            let new = at.unsigned_abs();
            let most = lines.saturating_sub(bottom).max(new);
            let to = (new + top).max(lines - edge).min(most);
            let room = self.room(known + new, known);
            self.parts[part].write_before(to - new, &page, to);
            self.parts[part].truncate(room, page.stride);
            at = 0;
            self.goes_back = true;
            step = Step::Grew;
        }
        self.at = at;
        self.last = page;
        if step == Step::Grew {
            self.join();
        }
        if self.is_full { Step::Full } else { step }
    }

    /// How many lines a part can have, when it wants to go from `known` to
    /// `wanted`.
    fn room(&mut self, wanted: usize, known: usize) -> usize {
        let all: usize = self.parts.iter().map(Part::lines).sum();
        let others = all - known + (self.parts.len() - 1) * GAP;
        let room = self.most.saturating_sub(others);
        self.is_full |= wanted >= room;
        wanted.min(room)
    }

    /// Nothing is known around `page`. Once it stays there, it starts a part.
    fn lose(&mut self, page: Page) -> Step {
        let mut times = 1;
        if let Some((before, already)) = self.lost.take() {
            match between(&before, &page, &self.stays) {
                Motion::Still => times += already,
                // The page is still going somewhere: this is the way of the jump.
                Motion::By(by) => self.goes_back = by < 0,
                Motion::Lost => {}
            }
        }
        if times < SETTLED {
            self.lost = Some((page, times));
            return Step::Lost;
        }
        let place = if self.goes_back {
            self.part
        } else {
            self.part + 1
        };
        self.parts.insert(place, Part::default());
        let room = self.room(page.lines(), 0);
        self.parts[place].write(0, &page, 0);
        self.parts[place].truncate(room, page.stride);
        (self.part, self.at, self.last) = (place, 0, page);
        if self.is_full {
            Step::Full
        } else {
            Step::Apart
        }
    }

    /// Joins the part in use to another one, once the last picture shows the end of
    /// one and the start of the other. It can be any of them: which side of the others
    /// a jump went to was a guess.
    fn join(&mut self) {
        let lines = self.last.lines() as isize;
        let here = self.parts[self.part].lines() as isize;
        let is_at_the_start = self.at < lines / 2;
        let is_at_the_end = self.at + lines + lines / 2 > here;
        for (index, other) in self.parts.iter().enumerate() {
            if index == self.part {
                continue;
            }
            let known = other.lines() as isize;
            if is_at_the_start
                && let Some(at) = self.place_in(&self.last, other, known - lines + 1..=known - 1)
            {
                self.merge(index, self.part, at - self.at);
                return;
            }
            if is_at_the_end
                && let Some(at) = self.place_in(&self.last, other, 1 - lines..=lines / 2)
            {
                self.merge(self.part, index, self.at - at);
                return;
            }
        }
    }

    /// The first line of the part `second` is the line `offset` of the part `first`.
    /// They become one, where the one that is not in use was.
    fn merge(&mut self, first: usize, second: usize, offset: isize) {
        let (top, bottom) = self.stays.ends();
        let stride = self.last.stride;
        let part = std::mem::take(&mut self.parts[first]);
        let second_part = std::mem::take(&mut self.parts[second]);
        if self.part == second {
            self.at += offset;
        }
        let mut place = if self.part == second { first } else { second };
        self.parts.remove(self.part);
        place -= usize::from(place > self.part);
        self.part = place;
        self.parts[place] = part;
        let part = &mut self.parts[place];
        let second = second_part;
        // Without the header of the second one, nor the footer of the first one.
        let from = top.max((-offset).max(0) as usize).min(second.lines());
        let limit = part.lines().saturating_sub(bottom);
        let too_far = ((offset + from as isize).max(0) as usize).saturating_sub(limit);
        let from = from - too_far.min(from);
        let start = ((offset + from as isize).max(0) as usize).min(part.lines());
        part.truncate(start, stride);
        part.sketch.extend_from_slice(&second.sketch[from..]);
        let more = &second.pixels[from * stride..];
        part.pixels.reserve_exact(more.len());
        part.pixels.extend_from_slice(more);
    }

    /// The lines of each part that are in the picture: the header is only in the
    /// first one, and the footer in the last one.
    fn kept(&self) -> Vec<Range<usize>> {
        let (top, bottom) = self.stays.ends();
        let last = self.parts.len() - 1;
        let parts = self.parts.iter().enumerate();
        parts
            .map(|(index, part)| {
                let start = if index > 0 { top.min(part.lines()) } else { 0 };
                // The last part can be cut short by the largest size.
                let footer = if index < last { bottom } else { 0 };
                let end = part.lines().saturating_sub(footer);
                start..end.max(start)
            })
            .collect()
    }

    /// The whole of it, small enough for this space. Once that would be a thread,
    /// only the part where the last lines came.
    pub fn small(&self, width: u32, height: u32) -> RgbaImage {
        /// How many pixels of the strip make one, each way.
        const SEEN: u32 = 3;
        /// The thinnest that something can be recognised in, as a share of the space.
        const THREAD: f32 = 0.4;
        let (all_width, all_height) = self.size();
        let (mut whole_width, mut whole_height) = (all_width, all_height);
        let ratio = width as f32 / height as f32;
        match self.way() {
            Way::Down => {
                let most = all_width as f32 / (ratio * THREAD);
                whole_height = whole_height.min(most as u32).max(1);
            }
            Way::Across => {
                let most = all_height as f32 * ratio / THREAD;
                whole_width = whole_width.min(most as u32).max(1);
            }
        }
        let (left, top) = if self.goes_back {
            (0, 0)
        } else {
            (all_width - whole_width, all_height - whole_height)
        };
        let ratio = (width as f32 / whole_width as f32).min(height as f32 / whole_height as f32);
        let along = |length: u32| ((length as f32 * ratio.min(1.0)) as u32).max(1);
        let (width, height) = (along(whole_width), along(whole_height));
        let place = |at: u32, of: u32, whole: u32| {
            ((u64::from(2 * at + 1) * u64::from(whole)) / u64::from(2 * of)) as u32
        };
        let kept = self.kept();
        let seen = RgbaImage::from_fn(width * SEEN, height * SEEN, |x, y| {
            let x = left + place(x, width * SEEN, whole_width);
            let y = top + place(y, height * SEEN, whole_height);
            image::Rgba(match self.way() {
                Way::Down => self.pixel(&kept, y as usize, x as usize),
                Way::Across => self.pixel(&kept, x as usize, y as usize),
            })
        });
        resize(&seen, width, height, FilterType::Triangle)
    }

    fn pixel(&self, kept: &[Range<usize>], line: usize, column: usize) -> [u8; 4] {
        let mut line = line;
        for (part, kept) in self.parts.iter().zip(kept) {
            if line < kept.len() {
                let start = (kept.start + line) * self.last.stride / 4;
                return part.pixels.as_chunks::<4>().0[start + column];
            }
            line -= kept.len();
            if line < GAP {
                return stripe(line, column);
            }
            line -= GAP;
        }
        [0; 4]
    }

    /// Paints the side bars again, once, beside the first lines.
    fn paint_sides(&mut self) {
        let (top, bottom) = self.stays.ends();
        let lines = top..self.last.lines().saturating_sub(bottom).max(top);
        let kept = self.kept();
        let count = kept.iter().map(Range::len).sum::<usize>() + (kept.len() - 1) * GAP;
        for bar in self.sides.bars() {
            if bar.is_empty() || lines.is_empty() {
                continue;
            }
            let plain = plain_line(&self.last, &bar, lines.clone());
            let bytes = bar.start * 4..bar.end * 4;
            let mut start = 0;
            for (part, kept) in self.parts.iter_mut().zip(&kept) {
                let rows = part.pixels.chunks_exact_mut(self.last.stride);
                let rows = rows.skip(kept.start).take(kept.len());
                for (line, row) in (start..count - bottom.min(count)).zip(rows) {
                    let bar = if line < lines.end {
                        &self.last.line(line)[bytes.clone()]
                    } else {
                        plain
                    };
                    row[bytes.clone()].copy_from_slice(bar);
                }
                start += kept.len() + GAP;
            }
        }
    }

    /// The whole picture.
    pub fn finish(mut self) -> RgbaImage {
        self.paint_sides();
        let stride = self.last.stride;
        let kept = self.kept();
        let is_whole = self.parts.len() == 1;
        let pixels = if is_whole {
            // Without a copy: it can be hundreds of megabytes.
            self.parts.remove(0).pixels
        } else {
            let lines = kept.iter().map(Range::len).sum::<usize>() + self.gaps() * GAP;
            let mut pixels = Vec::with_capacity(lines * stride);
            for (index, (part, kept)) in self.parts.iter().zip(&kept).enumerate() {
                if index > 0 {
                    let gap = (0..GAP).flat_map(|line| (0..stride / 4).map(move |x| (line, x)));
                    pixels.extend(gap.flat_map(|(line, column)| stripe(line, column)));
                }
                pixels.extend_from_slice(&part.pixels[kept.start * stride..kept.end * stride]);
            }
            pixels
        };
        let (across, lines) = (stride / 4, pixels.len() / stride);
        let strip = if self.way == Some(Way::Across) {
            RgbaImage::from_raw(lines as u32, across as u32, transposed(&pixels, across))
        } else {
            RgbaImage::from_raw(across as u32, lines as u32, pixels)
        };
        strip.expect("whole lines")
    }
}

/// What stands for the lines that nobody has seen: stripes, which no page has all
/// along.
fn stripe(line: usize, column: usize) -> [u8; 4] {
    let is_edge = !(2..GAP - 2).contains(&line);
    let light = match (line + column) / STRIPE % 2 {
        _ if is_edge => 90,
        0 => 205,
        _ => 170,
    };
    [light, light, light, 255]
}

/// The most lines of so many bytes that a picture can have.
fn most_lines(stride: usize) -> usize {
    (MAX_PIXELS as usize / (stride / 4).max(1)).min(MAX_SIDE as usize)
}

fn page(picture: RgbaImage, way: Way) -> Page {
    let (width, height) = (picture.width() as usize, picture.height() as usize);
    match way {
        Way::Down => Page::new(width, picture.into_raw()),
        Way::Across => Page::new(height, transposed(&picture, width)),
    }
}

/// The rows of a picture as columns.
fn transposed(pixels: &[u8], width: usize) -> Vec<u8> {
    // By small squares: a whole column would be far apart in memory.
    const SQUARE: usize = 32;
    let pixels = pixels.as_chunks::<4>().0;
    let height = pixels.len() / width.max(1);
    let mut turned = vec![[0; 4]; pixels.len()];
    for top in (0..height).step_by(SQUARE) {
        for left in (0..width).step_by(SQUARE) {
            for y in top..(top + SQUARE).min(height) {
                for x in left..(left + SQUARE).min(width) {
                    turned[x * height + y] = pixels[y * width + x];
                }
            }
        }
    }
    turned.into_flattened()
}

#[cfg(test)]
mod tests;
