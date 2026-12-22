//! Reading the screens from a wlroots-style compositor: Hyprland, Sway, niri.

use super::CaptureError;
use crate::engine::geometry::Frame;
use image::metadata::Orientation;
use image::{DynamicImage, RgbaImage};
use libwayshot::output::{OutputInfo, SingleOutputInfo};
use libwayshot::reexport::Transform;
use libwayshot::{Error, WayshotConnection, WayshotTarget};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

/// libwayshot waits for the compositor without a limit, and the compositor can
/// be stuck. A screen takes about 40 ms.
const LIMIT: Duration = Duration::from_secs(3);
/// How long the other screens can still take once the one in use is there. One
/// that sleeps never answers, and must not hold each capture for `LIMIT`.
const LIMIT_OF_OTHERS: Duration = Duration::from_millis(500);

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

/// Every screen that answers. Without the one `in_use`, or without any, the
/// error says why.
pub fn take(with_pointer: bool, in_use: Option<&str>) -> Result<Vec<Shot>, CaptureError> {
    let names = within_limit(|| {
        let connection = WayshotConnection::new()?;
        let outputs = connection.get_all_outputs().iter();
        Ok(outputs.map(|output| output.name.clone()).collect())
    });
    let names: Vec<String> = names
        .ok_or(CaptureError::TimedOut)?
        .map_err(capture_error)?;
    let in_use = in_use.filter(|in_use| names.iter().any(|name| name == in_use));

    let (sender, receiver) = mpsc::channel();
    for name in &names {
        let (sender, name) = (sender.clone(), name.clone());
        // Its own connection too: a screen that never answers holds neither
        // the others nor this function.
        thread::spawn(move || {
            let shot = shoot_named(&name, with_pointer);
            let _ = sender.send((name, shot));
        });
    }
    drop(sender);

    let mut shots: Vec<Shot> = Vec::new();
    let mut refused = None;
    let mut end = Instant::now() + LIMIT;
    while let Ok((name, shot)) = receiver.recv_timeout(end - Instant::now().min(end)) {
        let is_in_use = in_use.is_none_or(|in_use| in_use == name);
        match shot {
            Ok(shot) => {
                shots.push(shot);
                if is_in_use {
                    end = end.min(Instant::now() + LIMIT_OF_OTHERS);
                }
            }
            Err(error) => {
                tracing::warn!("no picture of the screen {name}: {error}");
                if is_in_use {
                    refused = Some(capture_error(error));
                }
            }
        }
    }
    let has = |name: &str| shots.iter().any(|shot| shot.name == name);
    for name in names.iter().filter(|name| !has(name)) {
        tracing::warn!("the screen {name} is left out");
    }
    if shots.is_empty() || in_use.is_some_and(|in_use| !has(in_use)) {
        return Err(match refused {
            Some(refused) => refused,
            None if names.is_empty() => CaptureError::Refused("no screen".to_string()),
            None => CaptureError::TimedOut,
        });
    }
    // As the desktop lists them, whichever came first.
    shots.sort_by_key(|shot| names.iter().position(|name| *name == shot.name));
    Ok(shots)
}

/// What prevents every capture on this desktop. Asks for the shape of a
/// picture of the first screen, which is not made.
pub fn why_not() -> Option<CaptureError> {
    let answer = within_limit(|| {
        let connection = WayshotConnection::new()?;
        match connection.get_all_outputs() {
            [] => Ok(()),
            [output, ..] => connection
                .get_available_frame_formats(&WayshotTarget::Screen(output.wl_output.clone()))
                .map(|_| ()),
        }
    });
    answer?.err().map(capture_error).filter(|error| {
        matches!(
            error,
            CaptureError::NoWayland | CaptureError::NotOnThisDesktop
        )
    })
}

/// `None` when the compositor does not answer. The thread is then left behind:
/// it cannot be stopped.
fn within_limit<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, Error> + Send + 'static,
) -> Option<Result<T, Error>> {
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let _ = sender.send(work());
    });
    receiver.recv_timeout(LIMIT).ok()
}

fn shoot_named(name: &str, with_pointer: bool) -> Result<Shot, Error> {
    let connection = WayshotConnection::new()?;
    let mut outputs = connection.get_all_outputs().iter();
    let output = outputs
        .find(|output| output.name == name)
        .ok_or(Error::NoOutputs)?;
    shoot(&connection, output, with_pointer)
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
