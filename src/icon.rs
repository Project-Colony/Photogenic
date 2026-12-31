//! The icon of the program, for its windows and its notifications. The `.exe` has it
//! from `build.rs`.

use iced::window;
use image::{ImageFormat, RgbaImage};

const PNG: &[u8] = include_bytes!("../assets/icons/icon.png");
/// Enough for a list of windows on a dense screen.
const SIDE: u32 = 128;

fn picture() -> Option<RgbaImage> {
    let icon = image::load_from_memory_with_format(PNG, ImageFormat::Png).ok()?;
    Some(image::imageops::thumbnail(&icon.to_rgba8(), SIDE, SIDE))
}

/// Wayland takes the icon of a window from the menu entry of its program, so there is
/// nothing to read there: the window comes a little sooner.
pub fn of_the_window() -> Option<window::Icon> {
    if cfg!(target_os = "linux") && std::env::var_os("WAYLAND_DISPLAY").is_some() {
        return None;
    }
    window::icon::from_rgba(picture()?.into_raw(), SIDE, SIDE).ok()
}

#[cfg(target_os = "linux")]
pub fn of_a_notification() -> Option<notify_rust::Image> {
    let side = SIDE.try_into().ok()?;
    notify_rust::Image::from_rgba(side, side, picture()?.into_raw()).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_icon_can_be_read() {
        let picture = picture().expect("a picture");
        assert_eq!(picture.dimensions(), (SIDE, SIDE));
        assert!(picture.pixels().any(|pixel| pixel.0[3] == 0), "no corner");
        assert!(window::icon::from_rgba(picture.into_raw(), SIDE, SIDE).is_ok());
        #[cfg(target_os = "linux")]
        assert!(of_a_notification().is_some());
    }
}
