//! Reading the screens from a wlroots-style compositor: Hyprland, Sway, niri.

use super::CaptureError;
use crate::engine::geometry::Frame;
use image::metadata::Orientation;
use image::{DynamicImage, RgbaImage};
use libwayshot::output::{OutputInfo, SingleOutputInfo};
use libwayshot::reexport::Transform;
use libwayshot::{Error, WayshotConnection};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Duration;

/// libwayshot waits for the compositor without a limit, and the compositor can
/// be stuck. The time is for one screen, which takes about 40 ms.
const LIMIT: Duration = Duration::from_secs(3);

/// The picture of a screen, and its place on the desktop in points.
pub struct Shot {
    pub name: String,
    pub picture: RgbaImage,
    pub x: i32,
    pub y: i32,
    pub width: u32,
}

impl Shot {
    pub fn scale(&self) -> f32 {
        self.picture.width() as f32 / self.width.max(1) as f32
    }

    /// The pixels of an area of the desktop, given in points, that this screen
    /// shows.
    pub fn frame_of(&self, [x, y]: [i32; 2], [width, height]: [i32; 2]) -> Frame {
        let scale = self.scale();
        let pixel =
            |point: i32, limit: u32| (point as f32 * scale).round().clamp(0.0, limit as f32) as u32;
        let (x, y) = (x.saturating_sub(self.x), y.saturating_sub(self.y));
        let (screen_width, screen_height) = self.picture.dimensions();
        let left = pixel(x, screen_width);
        let top = pixel(y, screen_height);
        let right = pixel(x.saturating_add(width), screen_width);
        let bottom = pixel(y.saturating_add(height), screen_height);
        Frame::new(
            left,
            top,
            right.saturating_sub(left),
            bottom.saturating_sub(top),
        )
    }
}

/// Every screen, `first` before the others: they are read one after the other,
/// and that is the one where something moves.
pub fn take(with_pointer: bool, first: Option<&str>) -> Result<Vec<Shot>, CaptureError> {
    let first = first.map(str::to_string);
    let (sender, receiver) = mpsc::channel();
    // Left behind if the compositor never answers: a thread cannot be stopped.
    std::thread::spawn(move || {
        let connection = match WayshotConnection::new() {
            Ok(connection) => connection,
            Err(error) => {
                let _ = sender.send(Err(capture_error(error)));
                return;
            }
        };
        let mut outputs = connection.get_all_outputs().to_vec();
        outputs.sort_by_key(|output| Some(&output.name) != first.as_ref());
        for output in &outputs {
            let shot = shoot(&connection, output, with_pointer).map_err(capture_error);
            if sender.send(shot).is_err() {
                return;
            }
        }
    });

    let mut shots = Vec::new();
    loop {
        match receiver.recv_timeout(LIMIT) {
            Ok(shot) => shots.push(shot?),
            Err(RecvTimeoutError::Timeout) => return Err(CaptureError::TimedOut),
            Err(RecvTimeoutError::Disconnected) if shots.is_empty() => {
                return Err(CaptureError::Refused("no screen".to_string()));
            }
            Err(RecvTimeoutError::Disconnected) => return Ok(shots),
        }
    }
}

fn shoot(
    connection: &WayshotConnection,
    output: &OutputInfo,
    with_pointer: bool,
) -> Result<Shot, Error> {
    // Asked for without a turn: whether the frame still has to be turned
    // depends on the compositor, see `upright`.
    let source = SingleOutputInfo::new(output.wl_output.clone());
    let picture = connection.screenshot_single_output(&source, with_pointer)?;
    let logical = output.logical_region.inner;
    let is_portrait = logical.size.height > logical.size.width;
    let mut picture = upright(picture, output.transform, is_portrait).into_rgba8();
    // A screen is opaque, but the fourth byte of some formats means nothing.
    for pixel in picture.as_chunks_mut::<4>().0 {
        pixel[3] = 255;
    }
    Ok(Shot {
        name: output.name.clone(),
        picture,
        x: logical.position.x,
        y: logical.position.y,
        width: logical.size.width,
    })
}

/// Turns the frame of a rotated screen, unless the compositor did it already.
/// Hyprland does since 0.57 and says nothing about it, so the shape decides.
///
/// shortcut: a screen upside down has the same shape both ways and is taken as
/// already turned. Ask the compositor for its name if someone has one on Sway.
fn upright(picture: DynamicImage, transform: Transform, is_portrait: bool) -> DynamicImage {
    let turn = match transform {
        Transform::_90 => Orientation::Rotate90,
        Transform::_270 => Orientation::Rotate270,
        Transform::Flipped90 => Orientation::Rotate90FlipH,
        Transform::Flipped270 => Orientation::Rotate270FlipH,
        _ => return picture,
    };
    if (picture.height() > picture.width()) == is_portrait {
        return picture;
    }
    let mut picture = picture;
    picture.apply_orientation(turn);
    picture
}

fn capture_error(error: Error) -> CaptureError {
    match error {
        Error::Connect(_) => CaptureError::NoWayland,
        Error::Bind(_) | Error::ProtocolNotFound(_) | Error::Unsupported(_) => {
            CaptureError::NotOnThisDesktop
        }
        error => CaptureError::Refused(error.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    fn shot(width: u32, height: u32, points: u32, x: i32, y: i32) -> Shot {
        Shot {
            name: String::new(),
            picture: RgbaImage::new(width, height),
            x,
            y,
            width: points,
        }
    }

    #[test]
    fn a_window_becomes_whole_pixels_at_any_scale_and_place() {
        let second = shot(2560, 1440, 2560, 2560, 0);
        assert_eq!(
            second.frame_of([2600, 50], [800, 600]),
            Frame::new(40, 50, 800, 600)
        );
        let left_of_the_first = shot(1920, 1080, 1536, -1536, -200);
        assert_eq!(left_of_the_first.scale(), 1.25);
        assert_eq!(
            left_of_the_first.frame_of([-1535, -199], [101, 100]),
            Frame::new(1, 1, 127, 125)
        );
    }

    #[test]
    fn a_window_across_two_screens_is_cut_and_one_elsewhere_is_empty() {
        let first = shot(2560, 1440, 2560, 0, 0);
        assert_eq!(
            first.frame_of([2500, 1400], [500, 500]),
            Frame::new(2500, 1400, 60, 40)
        );
        assert!(first.frame_of([2560, 0], [500, 500]).is_empty());
        assert!(first.frame_of([-500, 0], [500, 500]).is_empty());
    }

    #[test]
    fn a_frame_is_turned_once() {
        let mut lying = RgbaImage::new(4, 2);
        lying.put_pixel(0, 0, Rgba([255; 4]));
        let turned = upright(lying.clone().into(), Transform::_90, true).into_rgba8();
        assert_eq!(turned.dimensions(), (2, 4));
        assert_eq!(turned.get_pixel(1, 0).0, [255; 4]);

        let again = upright(turned.clone().into(), Transform::_90, true).into_rgba8();
        assert_eq!(again, turned, "the compositor had turned it");
        let other_way = upright(lying.into(), Transform::_270, true).into_rgba8();
        assert_eq!(other_way.get_pixel(0, 3).0, [255; 4]);
    }
}
