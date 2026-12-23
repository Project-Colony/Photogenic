//! Choosing what to keep of the frozen screens: a drag keeps a region, a click
//! keeps the window under the pointer or, on the empty desktop, the screen.
//!
//! It only knows pixels and what the hand and the keys do, in the order they
//! do it. The pixel under the pointer is always a part of the region.

mod shape;
mod snap;

use super::geometry::{Frame, Pixel};
use shape::proportioned;
pub use shape::{Shape, typed};
use snap::Edges;

/// A hand moves a little when it clicks. Under this distance, in pixels of the
/// window, a drag is a click.
pub const CLICK: f32 = 5.0;
/// How near an edge has to be to attract the region, in the same pixels.
pub const REACH: f32 = 6.0;

/// Which way the region grows from its first corner: 1 or -1, to the right and
/// down.
pub type Way = (i32, i32);

/// Where the choice is made: one screen, or several seen as one picture.
#[derive(Debug, Clone, Default)]
pub struct Ground {
    pub limits: Frame,
    /// In the order of the capture.
    pub screens: Vec<Frame>,
    /// From the highest to the lowest.
    pub windows: Vec<Frame>,
}

/// What goes with a move of the hand.
#[derive(Debug, Clone, Copy, Default)]
pub struct Held {
    /// Shift: the region is a square.
    pub square: bool,
    /// Alt: the edges of the windows attract nothing.
    pub loose: bool,
    /// [`CLICK`] and [`REACH`] in pixels of the picture.
    pub click: f32,
    pub reach: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Stage {
    Looking,
    /// The button went down here, and the hand has hardly moved since.
    Pressed(Pixel),
    Drawing {
        from: Pixel,
        by: By,
    },
}

/// What moves the second corner, and so what ends the region.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum By {
    /// The button is down, and its release ends the region.
    Hand,
    Keys,
    /// The desktop has taken the button out of the hand: the next click ends
    /// the region.
    Nobody,
}

/// Something chosen with a key, wherever the pointer is.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Lit {
    Window(usize),
    Screen(usize),
}

#[derive(Debug, Clone)]
pub struct Choice {
    ground: Ground,
    pointer: Option<Pixel>,
    /// The pointer is the one of the keyboard.
    is_cross: bool,
    stage: Stage,
    lit: Option<Lit>,
    shape: Shape,
    held: Held,
    /// From the hand to the pointer: the arrow keys and the edge of the screen
    /// can part them during a drag.
    drift: Pixel,
    /// The last move was a key: it is taken to the pixel.
    is_exact: bool,
    /// Space is held: the hand moves the region and not its corner.
    is_carrying: bool,
}

impl Choice {
    pub fn new(ground: Ground) -> Self {
        Self {
            ground,
            pointer: None,
            is_cross: false,
            stage: Stage::Looking,
            lit: None,
            shape: Shape::Free,
            held: Held::default(),
            drift: Pixel::default(),
            is_exact: false,
            is_carrying: false,
        }
    }

    /// What would be kept if the button was released here. It is lit in the
    /// window, with its size.
    pub fn frame(&self) -> Frame {
        match (self.corner(), self.pointer, self.shape, self.lit) {
            (Some(from), Some(to), ..) => self.region(from, to),
            (_, at, Shape::Size(width, height), _) => {
                self.placed(at.unwrap_or_else(|| self.middle()), width, height)
            }
            (.., Some(Lit::Window(index))) => self.ground.windows[index],
            (.., Some(Lit::Screen(index))) => self.ground.screens[index],
            // The keyboard takes a window with Tab: its pointer sets corners.
            (_, Some(at), ..) if !self.is_cross => self.under(at),
            (_, at, ..) => self.screen_at(at),
        }
    }

    /// The first corner of the region, once there is a region.
    fn corner(&self) -> Option<Pixel> {
        let Stage::Drawing { from, by } = self.stage else {
            return None;
        };
        // Back where the stroke was cut, the next click is one like any other.
        let is_back = by == By::Nobody
            && !self.is_cross
            && self.pointer.is_some_and(|at| self.is_click(from, at));
        (!is_back).then_some(from)
    }

    fn is_click(&self, from: Pixel, to: Pixel) -> bool {
        f32::hypot((to.x - from.x) as f32, (to.y - from.y) as f32) < self.held.click
    }

    /// The pixel that the hand or the keys aim at: the corner that moves, once
    /// there is one. `None` before the pointer comes, and when a key has lit
    /// something elsewhere.
    pub fn aim(&self) -> Option<Pixel> {
        let at = self.pointer.filter(|_| self.lit.is_none())?;
        let Some(from) = self.corner() else {
            return Some(at);
        };
        let region = self.region(from, at);
        let side = |from: i32, to: i32, start: u32, end: u32| {
            if to < from {
                start as i32
            } else {
                end as i32 - 1
            }
        };
        Some(Pixel::new(
            side(from.x, at.x, region.x, region.right()),
            side(from.y, at.y, region.y, region.bottom()),
        ))
    }

    /// The side of the pointer that the region does not cover.
    pub fn way(&self) -> Way {
        let (Some(from), Some(at)) = (self.corner(), self.pointer) else {
            return (1, 1);
        };
        let along = |from, at| if at < from { -1 } else { 1 };
        (along(from.x, at.x), along(from.y, at.y))
    }

    /// The pointer of the keyboard, when it has the hand.
    pub fn cross(&self) -> Option<Pixel> {
        self.aim().filter(|_| self.is_cross)
    }

    pub fn is_drawing(&self) -> bool {
        self.corner().is_some()
    }

    /// Whether the button is down.
    pub fn is_held(&self) -> bool {
        matches!(
            self.stage,
            Stage::Pressed(_) | Stage::Drawing { by: By::Hand, .. }
        )
    }

    pub fn shape(&self) -> Shape {
        self.shape
    }

    /// The window that is lit, if it is one.
    pub fn window(&self) -> Option<usize> {
        if self.is_drawing() || self.has_size() {
            return None;
        }
        match (self.lit, self.pointer) {
            (Some(Lit::Window(index)), _) => Some(index),
            (None, Some(at)) if !self.is_cross => self.window_under(at),
            _ => None,
        }
    }

    fn window_under(&self, at: Pixel) -> Option<usize> {
        let windows = &self.ground.windows;
        windows.iter().position(|window| at.is_in(*window))
    }

    fn under(&self, at: Pixel) -> Frame {
        self.window_under(at)
            .map_or_else(|| self.screen_at(Some(at)), |at| self.ground.windows[at])
    }

    /// The screen under the pointer. Between two screens, or without a
    /// pointer, the first one.
    fn screen_at(&self, at: Option<Pixel>) -> Frame {
        let screens = &self.ground.screens;
        at.and_then(|at| screens.iter().find(|screen| at.is_in(**screen)))
            .or(screens.first())
            .copied()
            .unwrap_or(self.ground.limits)
    }

    fn middle(&self) -> Pixel {
        Pixel::under(self.screen_at(None).to_rectangle().center())
    }

    fn region(&self, from: Pixel, to: Pixel) -> Frame {
        let limits = self.ground.limits;
        let ratio = match self.shape {
            _ if self.held.square => Some((1, 1)),
            Shape::Ratio(width, height) => Some((width, height)),
            _ => None,
        };
        if let Some(ratio) = ratio {
            return proportioned(from, to, ratio, limits);
        }
        let edges = self.edges();
        let (first, last) = if from.x <= to.x {
            (from, to)
        } else {
            (to, from)
        };
        let (left, right) = edges.columns(first, last);
        let (first, last) = if from.y <= to.y {
            (from, to)
        } else {
            (to, from)
        };
        let (top, bottom) = edges.rows(first, last);
        Frame::new(
            left as u32,
            top as u32,
            (right - left) as u32,
            (bottom - top) as u32,
        )
    }

    fn edges(&self) -> Edges<'_> {
        let attracts = !self.held.loose && !self.is_exact;
        Edges {
            ground: &self.ground,
            reach: if attracts {
                self.held.reach.round() as i32
            } else {
                0
            },
        }
    }

    /// A frame of this size around the pointer. It stays on the ground.
    fn placed(&self, at: Pixel, width: u32, height: u32) -> Frame {
        let limits = self.ground.limits;
        let (width, height) = (width.min(limits.width), height.min(limits.height));
        let along = |at: i32, length: u32, whole: u32| {
            (at - length as i32 / 2).clamp(0, (whole - length) as i32)
        };
        let corner = Pixel::new(
            along(at.x, width, limits.width),
            along(at.y, height, limits.height),
        );
        let corner = self.edges().slide(corner, width, height);
        Frame::new(corner.x as u32, corner.y as u32, width, height)
    }

    /// The hand is at `at`, which can be outside of the ground while it holds
    /// the button.
    pub fn move_to(&mut self, at: Pixel, held: Held) {
        self.held = held;
        self.lit = None;
        self.is_exact = false;
        self.is_cross = false;
        let limits = self.ground.limits;
        let now = at.plus(self.drift.x, self.drift.y);
        if self.is_carrying
            && let (Stage::Drawing { from, .. }, Some(before)) = (self.stage, self.pointer)
        {
            // Both corners by the same distance, as far as the ground goes.
            let by = |from: i32, before: i32, now: i32, length: u32| {
                (now - before).clamp(-from.min(before), length as i32 - 1 - from.max(before))
            };
            let across = by(from.x, before.x, now.x, limits.width);
            let down = by(from.y, before.y, now.y, limits.height);
            self.stage = Stage::Drawing {
                from: from.plus(across, down),
                by: By::Hand,
            };
            self.point(at, before.plus(across, down));
            return;
        }
        self.pointer = Some(now.within(limits));
        if let Stage::Pressed(from) = self.stage
            && !self.has_size()
            && !self.is_click(from, now)
        {
            self.stage = Stage::Drawing { from, by: By::Hand };
        }
    }

    /// Puts the pointer elsewhere than under the hand, and remembers how far.
    fn point(&mut self, hand: Pixel, at: Pixel) {
        self.drift = Pixel::new(at.x - hand.x, at.y - hand.y);
        self.pointer = Some(at);
    }

    /// The button goes down where the pointer is.
    pub fn press(&mut self) {
        let Some(at) = self.pointer else {
            return;
        };
        self.stage = match self.corner() {
            // The first corner is there, the hand sets the other.
            Some(from) => Stage::Drawing { from, by: By::Hand },
            None => Stage::Pressed(at),
        };
    }

    /// Whether the hand draws a region, and not only a click so far.
    pub fn is_stroke(&self) -> bool {
        matches!(self.stage, Stage::Drawing { by: By::Hand, .. })
    }

    /// The desktop has taken the button out of the hand. The region goes on
    /// without it, until a click.
    pub fn go_on_alone(&mut self) {
        if let Stage::Drawing { from, by: By::Hand } = self.stage {
            self.stage = Stage::Drawing {
                from,
                by: By::Nobody,
            };
            self.is_carrying = false;
            self.drift = Pixel::default();
        }
    }

    /// The part to keep. `None` when the button was not pressed here first.
    pub fn release(&mut self) -> Option<Frame> {
        self.is_held().then(|| self.take())
    }

    fn take(&mut self) -> Frame {
        let kept = self.frame();
        self.cancel();
        kept
    }

    /// An arrow key: moves the pointer by whole pixels, or the corner that is
    /// being drawn.
    pub fn step(&mut self, x: i32, y: i32) {
        let from = self.pointer.unwrap_or_else(|| self.middle());
        let at = from.plus(x, y).within(self.ground.limits);
        self.lit = None;
        self.is_exact = true;
        self.is_cross |= !self.is_held();
        if self.is_held() {
            let hand = from.plus(-self.drift.x, -self.drift.y);
            self.point(hand, at);
            if let Stage::Pressed(from) = self.stage
                && !self.has_size()
            {
                self.stage = Stage::Drawing { from, by: By::Hand };
            }
        } else {
            self.pointer = Some(at);
        }
    }

    /// Enter: the first corner where the pointer of the keyboard is, then what
    /// is lit. Without that pointer, the whole screen.
    pub fn enter(&mut self) -> Option<Frame> {
        if self.is_drawing() || self.has_size() || self.lit.is_some() {
            return Some(self.take());
        }
        if self.is_cross {
            self.set_corner();
            return None;
        }
        let screen = self.screen_at(self.pointer);
        self.cancel();
        Some(screen)
    }

    /// Space: a corner, then the other. During a drag, it is held to move the
    /// region: see [`Self::put_down`].
    pub fn space(&mut self) -> Option<Frame> {
        match self.stage {
            Stage::Drawing { by: By::Hand, .. } => {
                self.is_carrying = true;
                None
            }
            Stage::Drawing { .. } => Some(self.take()),
            Stage::Pressed(_) => None,
            Stage::Looking if self.has_size() => Some(self.take()),
            Stage::Looking => {
                self.set_corner();
                None
            }
        }
    }

    fn set_corner(&mut self) {
        self.step(0, 0);
        if let Some(from) = self.pointer {
            self.stage = Stage::Drawing { from, by: By::Keys };
        }
    }

    /// Space is released.
    pub fn put_down(&mut self) {
        self.is_carrying = false;
    }

    /// Lights the window after the one that is lit, or the one before.
    pub fn next_window(&mut self, forward: bool) {
        let now = match self.lit {
            Some(Lit::Window(index)) => Some(index),
            _ => None,
        };
        if let Some(next) = next(now, self.ground.windows.len(), forward) {
            self.light(Lit::Window(next));
        }
    }

    /// Lights a whole screen. `None` when it is not one of this ground.
    pub fn light_screen(&mut self, screen: usize) -> Option<()> {
        self.ground.screens.get(screen)?;
        self.light(Lit::Screen(screen));
        Some(())
    }

    fn light(&mut self, lit: Lit) {
        self.cancel();
        self.is_cross = false;
        self.shape = Shape::Free;
        self.lit = Some(lit);
    }

    pub fn set_shape(&mut self, shape: Shape) {
        if let (Shape::Size(width, height), Some(from), Some(to)) =
            (shape, self.corner(), self.pointer)
        {
            self.place_from_corner(from, to, width, height);
        }
        self.shape = shape;
        self.lit = None;
    }

    /// Ends the drawing of a region with a frame of this size, which starts at
    /// the same corner as far as the ground allows. The pointer goes to its
    /// middle, where [`Self::placed`] finds the frame again.
    fn place_from_corner(&mut self, from: Pixel, to: Pixel, width: u32, height: u32) {
        let (limits, drawn) = (self.ground.limits, self.region(from, to));
        let middle = |is_back: bool, start: u32, end: u32, length: u32, whole: u32| {
            let start = if is_back {
                end.saturating_sub(length)
            } else {
                start.min(whole.saturating_sub(length))
            };
            (start + length / 2) as i32
        };
        let (right, bottom) = (drawn.right(), drawn.bottom());
        let at = Pixel::new(
            middle(to.x < from.x, drawn.x, right, width, limits.width),
            middle(to.y < from.y, drawn.y, bottom, height, limits.height),
        );
        let is_held = self.is_held();
        let hand = to.plus(-self.drift.x, -self.drift.y);
        self.cancel();
        if is_held {
            self.point(hand, at);
            self.stage = Stage::Pressed(at);
        } else {
            self.pointer = Some(at);
        }
        self.is_exact = true;
    }

    fn has_size(&self) -> bool {
        matches!(self.shape, Shape::Size(..))
    }

    /// Lets go of what is being drawn, on Escape. False when there was nothing.
    pub fn cancel(&mut self) -> bool {
        let was_busy = matches!(self.stage, Stage::Drawing { .. });
        self.stage = Stage::Looking;
        self.is_carrying = false;
        self.drift = Pixel::default();
        was_busy
    }
}

/// The index after `now` or before it, going round. `None` without anything to
/// choose from.
pub fn next(now: Option<usize>, count: usize, forward: bool) -> Option<usize> {
    let last = count.checked_sub(1)?;
    Some(match (now, forward) {
        (None, true) => 0,
        (None, false) | (Some(0), false) => last,
        (Some(now), true) => (now + 1) % count,
        (Some(now), false) => now - 1,
    })
}

#[cfg(test)]
mod tests;
