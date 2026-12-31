//! A picture of the part that scrolls, made ready to be compared with others.
//!
//! Each line is cut into cells, and a cell is worth its average brightness.

use std::ops::Range;

/// The cells of a line.
pub const CELLS: usize = 24;
/// Two cells are the same up to this difference.
const SAME: u8 = 2;
/// The most that the channels of two equal cells differ, on average: a desktop
/// can round a colour in another way.
const CLOSE: u32 = 4;
/// And the most for one pixel: a figure is small in a wide cell.
const SHARP: u8 = 48;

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

    /// Whether this cell is not like the one above it.
    pub fn is_telling(&self, line: usize, cell: usize) -> bool {
        line > 0 && !is_same(self.sketch[line][cell], self.sketch[line - 1][cell])
    }

    pub fn side<H: Fn(usize, usize) -> bool>(&self, is_hidden: H) -> Side<'_, H> {
        Side {
            stride: self.stride,
            pixels: &self.pixels,
            sketch: &self.sketch,
            is_hidden,
        }
    }
}

/// Lines to compare, and the cells of them that are not the page.
pub struct Side<'a, H> {
    pub stride: usize,
    pub pixels: &'a [u8],
    pub sketch: &'a [[u8; CELLS]],
    pub is_hidden: H,
}

impl<H: Fn(usize, usize) -> bool> Side<'_, H> {
    pub fn line(&self, line: usize) -> &[u8] {
        &self.pixels[line * self.stride..(line + 1) * self.stride]
    }

    /// The line that is so many further than another one, if the page is seen there.
    pub fn seen(&self, line: usize, by: isize, cell: usize) -> Option<usize> {
        let there = usize::try_from(line as isize + by).ok()?;
        (there < self.sketch.len() && !(self.is_hidden)(there, cell)).then_some(there)
    }
}

/// What is not the same as anything.
pub fn nothing() -> Side<'static, impl Fn(usize, usize) -> bool> {
    Side {
        stride: 0,
        pixels: &[],
        sketch: &[],
        is_hidden: |_, _| true,
    }
}

/// The bytes of a cell, in a line of so many.
pub fn cell_bytes(cell: usize, stride: usize) -> Range<usize> {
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

/// The cells of a line, one bit each.
pub type Bits = u32;

pub fn is_same(a: u8, b: u8) -> bool {
    a.abs_diff(b) <= SAME
}

/// How far apart the pixels of two cells are, in eighths of a shade.
pub fn apart(a: &[u8], b: &[u8], cell: usize) -> (u32, u8) {
    let bytes = cell_bytes(cell, a.len());
    let (a, b) = (&a[bytes.clone()], &b[bytes]);
    let (mut sum, mut most) = (0, 0);
    for (a, b) in a.iter().zip(b) {
        let apart = a.abs_diff(*b);
        sum += u32::from(apart);
        most = most.max(apart);
    }
    (sum * 8 / a.len().max(1) as u32, most)
}

pub fn is_close(sum: u32, most: u8) -> bool {
    sum <= CLOSE * 8 && most <= SHARP
}

pub fn is_same_cell(a: &[u8], b: &[u8], cell: usize) -> bool {
    let bytes = cell_bytes(cell, a.len());
    let (sum, most) = if a[bytes.clone()] == b[bytes] {
        (0, 0)
    } else {
        apart(a, b, cell)
    };
    is_close(sum, most)
}

pub fn count(lines: impl Iterator<Item = Bits>) -> usize {
    lines.map(|line| line.count_ones() as usize).sum()
}

/// The lines that follow each other, and that are something. The parts of a letter are
/// one.
pub fn runs(lines: impl Iterator<Item = bool>) -> Vec<Range<usize>> {
    const LETTER: usize = 3;
    let mut runs: Vec<Range<usize>> = Vec::new();
    for (line, _) in lines.enumerate().filter(|(_, is_one)| *is_one) {
        match runs.last_mut() {
            Some(last) if line - last.end < LETTER => last.end = line + 1,
            _ => runs.push(line..line + 1),
        }
    }
    runs
}
