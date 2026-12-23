//! Reading the screens from a wlroots-style compositor: Hyprland, Sway, niri.

use super::CaptureError;
use crate::engine::geometry::Frame;
use crate::shared_memory::unnamed_file;
use crate::trace;
use iced::{Point, Rectangle, Size};
use image::metadata::Orientation;
use image::{DynamicImage, RgbaImage};
use libwayshot::output::{OutputInfo, SingleOutputInfo};
use libwayshot::reexport::Transform;
use libwayshot::{Error, WayshotConnection, WayshotTarget};
use std::fs::File;
use std::os::unix::fs::FileExt;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};
use wayland_client::protocol::wl_shm::Format;

/// libwayshot waits for the compositor without a limit, and the compositor can
/// be stuck. A screen takes about 40 ms.
const LIMIT: Duration = Duration::from_secs(3);
/// The same when the desktop can first ask the user.
const LIMIT_OF_A_QUESTION: Duration = Duration::from_secs(60);
/// How long the other screens can still take once the one in use is there. One
/// that sleeps never answers, and must not hold each capture for `LIMIT`.
const LIMIT_OF_OTHERS: Duration = Duration::from_millis(500);

pub fn limit(can_ask: bool) -> Duration {
    if can_ask { LIMIT_OF_A_QUESTION } else { LIMIT }
}

/// The picture of a screen, and its place on the desktop in points.
pub struct Shot {
    pub name: String,
    pub picture: RgbaImage,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub is_turned: bool,
}

impl Shot {
    pub fn place(&self) -> Rectangle {
        Rectangle::new(
            Point::new(self.x as f32, self.y as f32),
            Size::new(self.width as f32, self.height as f32),
        )
    }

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
pub fn take(
    with_pointer: bool,
    in_use: Option<&str>,
    limit: Duration,
) -> Result<Vec<Shot>, CaptureError> {
    let names = within(LIMIT, || {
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
    let mut end = Instant::now() + limit;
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

/// The name and the place of every screen, as the desktop lists them.
pub fn screens() -> Vec<(String, Rectangle)> {
    let answer = within(LIMIT, || {
        let connection = WayshotConnection::new()?;
        let outputs = connection.get_all_outputs().iter();
        let screens = outputs.map(|output| {
            let area = output.logical_region.inner;
            let corner = Point::new(area.position.x as f32, area.position.y as f32);
            let size = Size::new(area.size.width as f32, area.size.height as f32);
            (output.name.clone(), Rectangle::new(corner, size))
        });
        Ok(screens.collect())
    });
    answer.and_then(Result::ok).unwrap_or_default()
}

/// What prevents every capture on this desktop. Asks for the shape of a
/// picture of the first screen, which is not made.
pub fn why_not() -> Option<CaptureError> {
    let answer = within(LIMIT, || {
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
fn within<T: Send + 'static>(
    limit: Duration,
    work: impl FnOnce() -> Result<T, Error> + Send + 'static,
) -> Option<Result<T, Error>> {
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let _ = sender.send(work());
    });
    receiver.recv_timeout(limit).ok()
}

/// The window of this `identifier`, without what covers it. Hyprland draws it
/// again for this, without its border and its shadow.
pub fn window_alone(
    identifier: &str,
    with_pointer: bool,
    limit: Duration,
) -> Result<RgbaImage, CaptureError> {
    let wanted = identifier.to_string();
    let answer = within(limit, move || {
        let connection = WayshotConnection::new()?;
        if !connection.toplevel_capture_support() {
            return Ok(Err(CaptureError::NoWindowAlone));
        }
        let mut windows = connection.get_all_toplevels().iter();
        let Some(window) = windows.find(|window| window.identifier == wanted) else {
            return Ok(Err(CaptureError::WindowGone));
        };
        let picture = connection.screenshot_toplevel(window, with_pointer)?;
        Ok(Ok(unpremultiplied(picture.into_rgba8())))
    });
    answer
        .ok_or(CaptureError::TimedOut)?
        .map_err(capture_error)?
}

/// The colours of a window that can be seen through come multiplied by how
/// much it covers. A PNG wants them as they are.
fn unpremultiplied(mut picture: RgbaImage) -> RgbaImage {
    let pixels = picture.as_chunks_mut::<4>().0;
    // A format without transparency leaves the fourth byte to chance, and it
    // is 0 on every desktop seen so far.
    if pixels.iter().all(|pixel| pixel[3] == 0) {
        for pixel in pixels {
            pixel[3] = 255;
        }
        return picture;
    }
    for [red, green, blue, alpha] in pixels {
        let cover = u32::from(*alpha);
        if cover == 0 {
            (*red, *green, *blue) = (0, 0, 0);
        } else if cover < 255 {
            for channel in [red, green, blue] {
                let whole = (u32::from(*channel) * 255 + cover / 2) / cover;
                *channel = whole.min(255) as u8;
            }
        }
    }
    picture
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
    trace::mark(&format!("{} is read", output.name));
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
        height: logical.size.height,
        is_turned: output.transform != Transform::Normal,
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

/// The same part of a screen, seen again each time it is asked for. The mouse
/// pointer is not in it.
pub struct Live {
    ask: mpsc::Sender<()>,
    pictures: mpsc::Receiver<Result<RgbaImage, Error>>,
}

impl Live {
    pub fn of(screen: &str, frame: Frame) -> Self {
        let (ask, asked) = mpsc::channel();
        let (sender, pictures) = mpsc::channel();
        let screen = screen.to_string();
        // One connection for all of them. It is left behind if the desktop never
        // answers.
        thread::spawn(move || {
            if let Err(error) = look_again(&screen, frame, &asked, &sender) {
                let _ = sender.send(Err(error));
            }
        });
        Self { ask, pictures }
    }

    pub fn next(&mut self) -> Result<RgbaImage, CaptureError> {
        // Without a listener, the answer below says why.
        let _ = self.ask.send(());
        self.pictures
            .recv_timeout(LIMIT)
            .map_err(|_| CaptureError::TimedOut)?
            .map_err(capture_error)
    }
}

fn look_again(
    screen: &str,
    frame: Frame,
    asked: &mpsc::Receiver<()>,
    sender: &mpsc::Sender<Result<RgbaImage, Error>>,
) -> Result<(), Error> {
    let connection = WayshotConnection::new()?;
    let mut outputs = connection.get_all_outputs().iter();
    let output = outputs
        .find(|output| output.name == screen)
        .ok_or(Error::NoOutputs)?;
    let size = output.physical_size;
    // The same memory for all of them.
    let memory = unnamed_file(u64::from(size.width) * u64::from(size.height) * 4)?;
    while asked.recv().is_ok() {
        let (format, _guard) =
            connection.capture_output_frame_shm_fd(&output.wl_output, 0, &memory, None)?;
        if format.size.width < frame.right() || format.size.height < frame.bottom() {
            // The screen has another size now.
            return Err(Error::NoOutputs);
        }
        let picture = read_part(&memory, format.format, format.stride, frame)?;
        if sender.send(Ok(picture)).is_err() {
            // Nobody looks any more.
            break;
        }
    }
    Ok(())
}

/// A part of a screen, out of the memory where the desktop has written all of it.
fn read_part(memory: &File, format: Format, stride: u32, frame: Frame) -> Result<RgbaImage, Error> {
    let row_bytes = frame.width as usize * 4;
    let mut pixels = vec![0; row_bytes * frame.height as usize];
    for (y, row) in (frame.y..).zip(pixels.chunks_exact_mut(row_bytes)) {
        let start = u64::from(y) * u64::from(stride) + u64::from(frame.x) * 4;
        memory.read_exact_at(row, start)?;
    }
    let pixels_of = pixels.as_chunks_mut::<4>().0;
    match format {
        Format::Xrgb8888 | Format::Argb8888 => {
            for pixel in pixels_of {
                *pixel = [pixel[2], pixel[1], pixel[0], 255];
            }
        }
        Format::Xbgr8888 | Format::Abgr8888 => {
            for pixel in pixels_of {
                pixel[3] = 255;
            }
        }
        // Ten bits for each colour, on some screens.
        Format::Xbgr2101010 | Format::Abgr2101010 => {
            for pixel in pixels_of {
                let all = u32::from_le_bytes(*pixel);
                let channel = |start: u32| (all >> (start + 2)) as u8;
                *pixel = [channel(0), channel(10), channel(20), 255];
            }
        }
        _ => return Err(Error::NoSupportedBufferFormat),
    }
    Ok(RgbaImage::from_raw(frame.width, frame.height, pixels).expect("whole rows"))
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
            height: height * points / width,
            is_turned: false,
        }
    }

    #[test]
    fn the_colours_of_a_glass_window_are_given_back_whole() {
        let glass = |pixels: &[[u8; 4]]| {
            let picture = RgbaImage::from_raw(pixels.len() as u32, 1, pixels.concat());
            let whole = unpremultiplied(picture.unwrap());
            whole.pixels().map(|pixel| pixel.0).collect::<Vec<_>>()
        };
        assert_eq!(
            glass(&[
                [10, 20, 30, 255],
                [100, 50, 0, 128],
                [9, 9, 9, 0],
                [90, 0, 0, 80]
            ]),
            [
                [10, 20, 30, 255],
                [199, 100, 0, 128],
                [0, 0, 0, 0],
                [255, 0, 0, 80]
            ]
        );
        // Without any transparency, the byte says nothing.
        assert_eq!(
            glass(&[[10, 20, 30, 0], [1, 2, 3, 0]]),
            [[10, 20, 30, 255], [1, 2, 3, 255]]
        );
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
