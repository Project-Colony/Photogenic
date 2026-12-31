//! Surfaces of the desktop that lie over everything, without iced: they are
//! there in a few milliseconds, on the screen that is wanted, and can leave
//! the keyboard and the pointer to what is under them.
//!
//! Hyprland, Sway and niri have them. Elsewhere there are none, and only what
//! Photogenic shows before its window, or beside it, is missing.

mod paint;
#[cfg_attr(target_os = "linux", path = "wayland.rs")]
#[cfg_attr(not(target_os = "linux"), path = "none.rs")]
mod system;

use crate::engine::geometry::Frame;
use iced::time::Instant;
use iced::{Point, Vector};
use image::RgbaImage;
#[cfg(test)]
pub use paint::paint;
pub use paint::{Corners, Light, Marks, Sticker};
use std::sync::Arc;
pub use system::Layers;

/// A sheet to lay over a screen.
pub struct Spec {
    /// The name of the screen. `None` is the one in use.
    pub screen: Option<String>,
    pub place: Place,
    /// The picture of this screen, or nothing.
    pub ground: Option<Arc<RgbaImage>>,
    pub marks: Marks,
    pub touch: Touch,
    /// Whether it gets the keys, until the user goes elsewhere.
    pub takes_keys: bool,
}

/// What a sheet covers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// The whole screen, over everything.
    Screen,
    /// A part of it, over the windows and under one that has the whole screen.
    Part(Part),
}

/// In points, from the corner of the screen. It can go over its edge.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Part {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// What the pointer can touch of a sheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Touch {
    Everything,
    /// A part, in points from its corner. The rest goes to what is under it.
    Only(Frame),
}

/// What happens to a sheet, by its index. Places are in points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Seen {
    /// The sheet has this size, in points, and this number of pixels in one.
    Sized(usize, (u32, u32), u32),
    Moved(usize, Point),
    Pressed,
    Released(Instant),
    /// Pressed with the other button.
    Asked,
    /// Pressed with the one in the middle.
    PressedMiddle,
    /// The wheel, in lines. Up is more than 0.
    Turned(f32),
    /// The pointer is no longer on a sheet.
    Left,
    /// The hand has moved the pointer by this much, wherever the sheet is. Only
    /// for a sheet that covers a part of a screen, and can be moved.
    Shifted(Vector),
    /// The desktop has closed a sheet: its screen is gone.
    Closed,
    Escape,
}
