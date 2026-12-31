//! The wait before a capture: the four corners of the viewfinder close step by
//! step over the desktop, which stays usable. A menu can be opened under them.

use crate::capture_lock;
use crate::engine::geometry::Frame;
use crate::engine::render::aim::{self, Glass};
use crate::i18n::t;
use crate::layer::{Corners, Layers, Marks, Place, Seen, Spec, Sticker, Touch};
use crate::screens::places::Places;
use crate::ui::Look;
use iced::Size;
use std::sync::Arc;
use std::sync::mpsc;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Countdown {
    Over,
    /// By Escape, by a click on the words, or by the same command again.
    Stopped,
}

/// The part of the screen that the corners leave aside at the end, on each
/// side.
const CLOSED: f32 = 0.3;
/// How often the stop of another Photogenic is looked for.
const GLANCE: Duration = Duration::from_millis(50);

/// Waits for `delay`. Nothing of it is on the screen any more once it returns.
pub fn wait(delay: Duration) -> Countdown {
    // One that came too late for the last countdown.
    capture_lock::is_asked_to_stop();
    let (sender, seen) = mpsc::channel();
    let spec = Spec {
        screen: None,
        place: Place::Screen,
        ground: None,
        marks: Marks::default(),
        // Known with the size of the screen.
        touch: Touch::Only(Frame::default()),
        takes_keys: true,
    };
    let layers = Layers::open(vec![spec], move |seen| {
        let _ = sender.send(seen);
    });
    let ended = count(delay, layers.as_ref(), &seen);
    if let Some(layers) = layers {
        layers.leave();
    }
    ended
}

fn count(delay: Duration, layers: Option<&Layers>, seen: &mpsc::Receiver<Seen>) -> Countdown {
    let start = Instant::now();
    let mut shown = None;
    let mut screen = None;
    loop {
        let left = delay.saturating_sub(start.elapsed());
        if left.is_zero() {
            return Countdown::Over;
        }
        let step = (seconds(left), screen);
        if let (Some(layers), Some((size, scale))) = (layers, screen)
            && shown != Some(step)
        {
            shown = Some(step);
            let (marks, words) = marks(seconds(left), seconds(delay), size, scale);
            layers.touch(0, Touch::Only(words));
            layers.show(0, marks);
        }
        match seen.recv_timeout(GLANCE.min(left)) {
            Ok(Seen::Sized(_, size, scale)) => screen = Some((size, scale)),
            // Only the words can be pressed.
            Ok(Seen::Pressed | Seen::Asked | Seen::Escape) => return Countdown::Stopped,
            Ok(_) | Err(mpsc::RecvTimeoutError::Timeout) => {}
            // Without anything on the screen, only time is left.
            Err(mpsc::RecvTimeoutError::Disconnected) => std::thread::sleep(GLANCE.min(left)),
        }
        if capture_lock::is_asked_to_stop() {
            return Countdown::Stopped;
        }
    }
}

/// The number to show: 3, 2 and 1 for three seconds.
fn seconds(left: Duration) -> u32 {
    left.as_secs_f32().ceil() as u32
}

/// What is on a screen of `size` points `left` seconds before the end, and
/// where the words are, in points.
pub fn marks(left: u32, whole: u32, size: (u32, u32), scale: u32) -> (Marks, Frame) {
    let window = Size::new(size.0 as f32, size.1 as f32);
    let look = Look::current(window);
    let places = Places::new(window, &look);
    let share = 1.0 - left as f32 / whole.max(1) as f32;
    let (across, down) = (
        window.width * CLOSED * share,
        window.height * CLOSED * share,
    );
    let mut around = places.inside;
    around.x += across;
    around.y += down;
    around.width -= 2.0 * across;
    around.height -= 2.0 * down;

    let pixels = scale as f32;
    let glass: Glass = look.in_pixels(pixels);
    let number = left.to_string();
    let words = aim::label(
        &[(&number, true), (t("countdown_stop"), false)],
        None,
        &glass,
    );
    let (width, height) = words.dimensions();
    let x = (size.0 * scale).saturating_sub(width) / 2;
    // Where the bar is in the editor.
    let middle = (places.bar.y + places.bar.height / 2.0) * pixels;
    let y = (middle - height as f32 / 2.0).max(0.0) as u32;
    let marks = Marks {
        corners: Some(Corners {
            around: around * pixels,
            arm: places.arm * pixels,
            width: 3.0 * places.unit.max(0.7) * pixels,
        }),
        stickers: vec![Sticker {
            x: x as i32,
            y: y as i32,
            picture: Arc::new(words),
        }],
        ..Marks::default()
    };
    let touch = Frame::new(
        x / scale,
        y / scale,
        width.div_ceil(scale),
        height.div_ceil(scale),
    );
    (marks, touch)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::tests::with_globals;

    #[test]
    fn the_corners_close_with_each_second() {
        with_globals(|| {
            let size = (1920, 1080);
            let widths: Vec<_> = (1..=3)
                .rev()
                .map(|left| {
                    let (marks, words) = marks(left, 3, size, 2);
                    assert_eq!(marks.stickers.len(), 1);
                    assert!(Frame::new(0, 0, size.0, size.1).holds(words));
                    assert!(words.y > size.1 * 3 / 4, "away from the middle");
                    marks.corners.unwrap().around.width
                })
                .collect();
            assert!(widths[0] > widths[1] && widths[1] > widths[2]);
            assert!(widths[2] > size.0 as f32 * 2.0 * 0.4);
            assert_eq!(seconds(Duration::from_millis(2001)), 3);
            assert_eq!(seconds(Duration::from_millis(1)), 1);
        });
    }

    /// Without a desktop there is nothing to show, and the time still passes.
    #[test]
    fn the_wait_ends_without_a_desktop() {
        let (sender, seen) = mpsc::channel();
        drop(sender);
        let start = Instant::now();
        let delay = Duration::from_millis(120);
        assert_eq!(count(delay, None, &seen), Countdown::Over);
        assert!(start.elapsed() >= delay);

        let (sender, seen) = mpsc::channel();
        sender.send(Seen::Escape).unwrap();
        let ended = count(Duration::from_secs(60), None, &seen);
        assert_eq!(ended, Countdown::Stopped);
    }
}
