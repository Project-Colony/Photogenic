//! The edges of the windows attract the region that is being drawn.

use super::Ground;
use crate::engine::geometry::{Frame, Pixel};

pub struct Edges<'a> {
    pub ground: &'a Ground,
    /// In pixels. With 0 nothing is attracted.
    pub reach: i32,
}

/// Which way an edge runs.
#[derive(Clone, Copy)]
enum Side {
    Upright,
    Level,
}

impl Edges<'_> {
    /// The columns from the one of `first` to the one of `last`, the end not
    /// included.
    pub fn columns(&self, first: Pixel, last: Pixel) -> (i32, i32) {
        self.between(Side::Upright, (first.x, first.y), (last.x, last.y))
    }

    pub fn rows(&self, first: Pixel, last: Pixel) -> (i32, i32) {
        self.between(Side::Level, (first.y, first.x), (last.y, last.x))
    }

    /// Each end is a place along the way and the place beside it.
    fn between(&self, side: Side, first: (i32, i32), last: (i32, i32)) -> (i32, i32) {
        let (start, end) = (first.0, last.0 + 1);
        let near_start = self.near(side, start, first.1).unwrap_or(start);
        let near_end = self.near(side, end, last.1).unwrap_or(end);
        if near_start < near_end {
            (near_start, near_end)
        } else {
            // Both ends went to the same edge.
            (start, end)
        }
    }

    /// Moves a frame of a fixed size to an edge near one of its sides.
    pub fn slide(&self, corner: Pixel, width: u32, height: u32) -> Pixel {
        let limits = self.ground.limits;
        let along = |side, start: i32, length: u32, beside: i32, whole: u32| {
            let length = length as i32;
            let start_edge = self.near(side, start, beside);
            let end_edge = self.near(side, start + length, beside);
            start_edge
                .or(end_edge.map(|edge| edge - length))
                .filter(|start| (0..=whole as i32 - length).contains(start))
                .unwrap_or(start)
        };
        let middle = corner.plus(width as i32 / 2, height as i32 / 2);
        Pixel::new(
            along(Side::Upright, corner.x, width, middle.y, limits.width),
            along(Side::Level, corner.y, height, middle.x, limits.height),
        )
    }

    /// The nearest edge that can be seen beside `beside`.
    fn near(&self, side: Side, at: i32, beside: i32) -> Option<i32> {
        if self.reach == 0 {
            return None;
        }
        let frames = self.ground.windows.iter().chain(&self.ground.screens);
        frames
            .enumerate()
            .flat_map(|(index, frame)| {
                let (start, end, from, to) = match side {
                    Side::Upright => (frame.x, frame.right(), frame.y, frame.bottom()),
                    Side::Level => (frame.y, frame.bottom(), frame.x, frame.right()),
                };
                let (start, end) = (start as i32, end as i32);
                let along = beside.clamp(from as i32, (to as i32 - 1).max(from as i32));
                let is_beside = (along - beside).abs() <= self.reach;
                [(start, start), (end, end - 1)]
                    .into_iter()
                    .filter(move |_| is_beside)
                    .map(move |(edge, inside)| (index, edge, inside, along))
            })
            .filter(|(_, edge, ..)| (edge - at).abs() <= self.reach)
            .filter(|(index, _, inside, along)| {
                let pixel = match side {
                    Side::Upright => Pixel::new(*inside, *along),
                    Side::Level => Pixel::new(*along, *inside),
                };
                !self.is_covered(*index, pixel)
            })
            .map(|(_, edge, ..)| edge)
            .min_by_key(|edge| (edge - at).abs())
    }

    /// Whether a window above the one of `index` hides `pixel`.
    fn is_covered(&self, index: usize, pixel: Pixel) -> bool {
        let above = self.ground.windows.iter().take(index);
        above.into_iter().any(|window: &Frame| pixel.is_in(*window))
    }
}
