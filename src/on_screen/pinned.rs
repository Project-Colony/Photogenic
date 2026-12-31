//! A photo on the screen: where it is, how large, and what the hand does to it.
//! No desktop here: places go in, and what has to be done comes out.

use crate::engine::render::card::{MARGIN, Parts};
use crate::layer::{Part, Seen};
use iced::time::{Duration, Instant};
use iced::{Point, Rectangle, Size, Vector};

/// The largest a photo is at first, in points.
const FIRST: Size = Size::new(380.0, 320.0);
/// The width of the picture inside the frame.
const NARROWEST: f32 = 90.0;
/// What a notch of the wheel does to the size.
const NOTCH: f32 = 1.1;
/// A large photo has a frame that is only a little larger than the one of the
/// pile: it is there for what it shows.
const UNIT: f32 = 1.2;
/// What stays in sight of a photo that is pushed out of the screen.
const IN_SIGHT: f32 = 48.0;
/// How soon the second press of a double click comes.
const DOUBLE: Duration = Duration::from_millis(400);
/// How far a hand moves without meaning to.
const TREMOR: f32 = 4.0;
/// The button that takes the photo away, from the corner of the frame.
const CROSS: f32 = 24.0;

/// The name of a screen, and where it is on the desktop.
pub type Screen = (String, Rectangle);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Do {
    Nothing,
    /// The photo goes to [`Pinned::part`].
    Move,
    /// It has another size, or its button comes or goes.
    Paint,
    /// It is on another screen now.
    ChangeScreen,
    OpenInEditor,
    Remove,
}

pub struct Pinned {
    /// Of the whole picture.
    pixels: (u32, u32),
    /// The width of the picture inside the frame, in points.
    width: f32,
    /// From the corner of the screen.
    corner: Point,
    screens: Vec<Screen>,
    screen: usize,
    /// Pixels in a point.
    pub scale: u32,
    /// Where the hand that holds the photo is on the desktop.
    held: Option<Point>,
    /// The pointer, from the corner of the photo.
    pointer: Point,
    /// The pointer is on it.
    pub is_pointed_at: bool,
    last_press: Option<(Instant, Point)>,
    /// Hyprland says that the button is released when the pointer goes to another
    /// screen, and says it again when it is.
    cuts_drags: bool,
}

impl Pinned {
    /// `screens` has at least one, the one in use first. `rank` is how many
    /// photos lie in the corner already: the next one leaves them in sight.
    /// `cuts_drags` on Hyprland.
    pub fn new(
        pixels: (u32, u32),
        screens: Vec<Screen>,
        at: Option<(f32, f32)>,
        rank: usize,
        cuts_drags: bool,
    ) -> Self {
        let (width, height) = (pixels.0.max(1) as f32, pixels.1.max(1) as f32);
        let ratio = (FIRST.width / width).min(FIRST.height / height).min(1.0);
        let mut pinned = Self {
            pixels,
            width: (width * ratio).max(NARROWEST),
            corner: Point::ORIGIN,
            screens,
            screen: 0,
            scale: 1,
            held: None,
            pointer: Point::ORIGIN,
            is_pointed_at: false,
            last_press: None,
            cuts_drags,
        };
        let size = pinned.size();
        let (screen, step) = (pinned.area(), 30.0 * rank as f32);
        pinned.corner = Point::new(
            screen.width - size.width - 40.0 - step,
            screen.height - size.height - 60.0 - step,
        );
        if let Some(at) = at {
            pinned.corner = pinned.around(at);
        }
        pinned.keep_in_sight();
        pinned
    }

    /// Its corner when its middle is there.
    fn around(&self, (x, y): (f32, f32)) -> Point {
        let size = self.size();
        Point::new(x - size.width / 2.0, y - size.height / 2.0)
    }

    /// Taken by a hand in the window, and let go there on the first one of
    /// `screens`. It keeps its size.
    pub fn lay(&mut self, at: (f32, f32), screens: Vec<Screen>) {
        (self.screens, self.screen) = (screens, 0);
        (self.held, self.is_pointed_at) = (None, false);
        self.corner = self.around(at);
        self.keep_in_sight();
    }

    /// Whether a picture of this size is still the one that was laid.
    pub fn is_for(&self, pixels: (u32, u32)) -> bool {
        self.pixels == pixels
    }

    /// The size of the picture inside the frame, `scale` pixels in a point.
    pub fn inside(&self, scale: u32) -> (u32, u32) {
        let width = self.width * scale as f32;
        let height = width * self.pixels.1 as f32 / self.pixels.0.max(1) as f32;
        (
            width.round().max(1.0) as u32,
            height.round().max(1.0) as u32,
        )
    }

    /// Pixels for a point of the frame.
    pub fn unit(&self, scale: u32) -> f32 {
        UNIT * scale as f32
    }

    /// The photo with its frame and its shadow, in points.
    fn size(&self) -> Size {
        let parts = Parts::new(self.inside(1), self.unit(1));
        Size::new(parts.width as f32, parts.height as f32)
    }

    pub fn part(&self) -> Part {
        let size = self.size();
        Part {
            x: self.corner.x.round() as i32,
            y: self.corner.y.round() as i32,
            width: size.width as u32,
            height: size.height as u32,
        }
    }

    pub fn screen(&self) -> &str {
        &self.screens[self.screen].0
    }

    fn area(&self) -> Rectangle {
        self.screens[self.screen].1
    }

    /// The button that takes it away, in points from its corner.
    pub fn cross(&self) -> Rectangle {
        let margin = MARGIN as f32 * UNIT;
        let corner = Point::new(self.size().width - margin - CROSS - 4.0, margin + 4.0);
        Rectangle::new(corner, Size::new(CROSS, CROSS))
    }

    /// The screens are not the same any more. It goes back to its own, or to the
    /// first one.
    pub fn set_screens(&mut self, screens: Vec<Screen>) {
        let name = self.screen().to_string();
        self.screen = screens
            .iter()
            .position(|(other, _)| *other == name)
            .unwrap_or(0);
        self.screens = screens;
        (self.held, self.is_pointed_at) = (None, false);
        self.keep_in_sight();
    }

    pub fn see(&mut self, seen: Seen, now: Instant) -> Do {
        match seen {
            Seen::Moved(_, at) => {
                if self.held.is_some() {
                    // Counted from the photo, which moves: it says nothing.
                    return Do::Nothing;
                }
                self.pointer = at;
                if std::mem::replace(&mut self.is_pointed_at, true) {
                    Do::Nothing
                } else {
                    Do::Paint
                }
            }
            Seen::Shifted(by) => {
                let Some(held) = self.held else {
                    return Do::Nothing;
                };
                let hand = self.within_the_screens(held, held + by);
                if hand == held {
                    return Do::Nothing;
                }
                self.held = Some(hand);
                self.corner += hand - held;
                // The next press is not the second one of a double click.
                self.last_press = None;
                Do::Move
            }
            Seen::Left if self.held.is_none() => {
                self.is_pointed_at = false;
                Do::Paint
            }
            Seen::Pressed => {
                if self.is_pointed_at && self.cross().contains(self.pointer) {
                    return Do::Remove;
                }
                let at = self.pointer;
                let last = self.last_press.replace((now, at));
                let is_second = last.is_some_and(|(then, there)| {
                    now.duration_since(then) < DOUBLE && at.distance(there) < TREMOR
                });
                if is_second {
                    self.last_press = None;
                    return Do::OpenInEditor;
                }
                let corner = self.area().position() + (self.corner - Point::ORIGIN);
                self.held = Some(corner + (at - Point::ORIGIN));
                Do::Nothing
            }
            Seen::Released(_) => {
                let hand = self.held.take();
                hand.map_or(Do::Nothing, |hand| self.settle(hand))
            }
            Seen::PressedMiddle => Do::Remove,
            Seen::Turned(lines) => self.resize(lines),
            _ => Do::Nothing,
        }
    }

    /// Where the pointer stops when it goes from one place of the desktop towards
    /// another: it never leaves the screens.
    fn within_the_screens(&self, from: Point, to: Point) -> Point {
        let mut areas = self.screens.iter().map(|(_, area)| *area);
        if areas.clone().any(|area| area.contains(to)) {
            return to;
        }
        let area = areas.find(|area| area.contains(from));
        let area = area.unwrap_or_else(|| self.area());
        Point::new(
            to.x.clamp(area.x, area.x + area.width - 1.0),
            to.y.clamp(area.y, area.y + area.height - 1.0),
        )
    }

    /// Around the pointer, which keeps showing the same thing.
    fn resize(&mut self, lines: f32) -> Do {
        let before = self.size();
        let widest = (self.area().width * 0.9).max(NARROWEST);
        let width = (self.width * NOTCH.powf(lines)).clamp(NARROWEST, widest);
        if width == self.width {
            return Do::Nothing;
        }
        self.width = width;
        let after = self.size();
        let share = |at: f32, length: f32| (at / length.max(1.0)).clamp(0.0, 1.0);
        self.corner -= Vector::new(
            (after.width - before.width) * share(self.pointer.x, before.width),
            (after.height - before.height) * share(self.pointer.y, before.height),
        );
        self.keep_in_sight();
        Do::Paint
    }

    /// The button is released. A photo can go on over the next screen only now: a
    /// surface belongs to one screen.
    fn settle(&mut self, hand: Point) -> Do {
        let before = self.corner;
        let own = self.area();
        let mut areas = self.screens.iter().map(|(_, area)| *area);
        let under_the_hand = areas.position(|area| area.contains(hand));
        let other = under_the_hand.filter(|other| *other != self.screen);
        if let Some(other) = other {
            self.corner += own.position() - self.screens[other].1.position();
            self.screen = other;
            self.keep_in_sight();
            self.is_pointed_at = false;
            // The hand still has it.
            self.held = self.cuts_drags.then_some(hand);
            return Do::ChangeScreen;
        }
        self.keep_in_sight();
        if self.corner == before {
            Do::Nothing
        } else {
            Do::Move
        }
    }

    fn keep_in_sight(&mut self) {
        let (screen, size) = (self.area(), self.size());
        let along = |value: f32, length: f32, end: f32| {
            value.clamp(IN_SIGHT - length, (end - IN_SIGHT).max(IN_SIGHT - length))
        };
        self.corner = Point::new(
            along(self.corner.x, size.width, screen.width),
            along(self.corner.y, size.height, screen.height),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screens() -> Vec<Screen> {
        let screen = |name: &str, x: f32, width: f32, height: f32| {
            let area = Rectangle::new(Point::new(x, 0.0), Size::new(width, height));
            (name.to_string(), area)
        };
        vec![
            screen("DP-1", 0.0, 1920.0, 1080.0),
            screen("DP-2", 1920.0, 2560.0, 1440.0),
        ]
    }

    fn pinned() -> Pinned {
        Pinned::new((1600, 900), screens(), Some((500.0, 400.0)), 0, false)
    }

    fn at(x: f32, y: f32) -> Seen {
        Seen::Moved(0, Point::new(x, y))
    }

    #[test]
    fn a_photo_is_whole_at_first_and_never_larger_than_it_is() {
        for (pixels, inside) in [
            ((1600, 900), (380, 214)),
            ((200, 100), (200, 100)),
            ((300, 3000), (90, 900)),
            ((8, 8), (90, 90)),
        ] {
            let photo = Pinned::new(pixels, screens(), None, 0, false);
            assert_eq!(photo.inside(1), inside);
            let part = photo.part();
            assert!(part.width > inside.0 && part.height > inside.1);
        }
        // The next ones do not hide it.
        let corners: Vec<_> = (0..3)
            .map(|rank| Pinned::new((1600, 900), screens(), None, rank, false).part())
            .collect();
        assert!(corners[0].x > corners[1].x && corners[1].y > corners[2].y);
        assert!(corners[0].x + corners[0].width as i32 <= 1920);
    }

    #[test]
    fn a_photo_that_is_laid_elsewhere_keeps_its_size() {
        let mut photo = pinned();
        photo.see(at(100.0, 80.0), Instant::now());
        photo.see(Seen::Turned(2.0), Instant::now());
        let before = photo.part();
        let mut screens = screens();
        screens.reverse();
        photo.lay((1000.0, 700.0), screens);
        let after = photo.part();
        assert_eq!(photo.screen(), "DP-2");
        assert_eq!((before.width, before.height), (after.width, after.height));
        let middle = (
            after.x + after.width as i32 / 2,
            after.y + after.height as i32 / 2,
        );
        assert_eq!(middle, (1000, 700));
    }

    #[test]
    fn the_photo_follows_the_hand() {
        let mut photo = pinned();
        let start = photo.part();
        let now = Instant::now();
        let by = |x, y| Seen::Shifted(Vector::new(x, y));
        assert_eq!(photo.see(at(100.0, 80.0), now), Do::Paint, "the button");
        assert_eq!(photo.see(by(5.0, 5.0), now), Do::Nothing, "nobody holds it");
        photo.see(Seen::Pressed, now);
        assert_eq!(photo.see(by(30.0, 10.0), now), Do::Move);
        // The photo moves under the pointer: its place on it is no news.
        assert_eq!(photo.see(at(130.0, 90.0), now), Do::Nothing);
        assert_eq!(photo.see(by(0.5, 5.0), now), Do::Move);
        assert_eq!(photo.see(by(9.5, 0.0), now), Do::Move);
        assert_eq!(photo.see(Seen::Released(now), now), Do::Nothing);
        let end = photo.part();
        assert_eq!((end.x - start.x, end.y - start.y), (40, 15));

        // The pointer stops at the edge of the screen while the hand goes on: on
        // the way back, the photo leaves the edge with the pointer.
        photo.see(at(100.0, 80.0), now);
        photo.see(Seen::Pressed, now);
        photo.see(by(0.0, -9000.0), now);
        photo.see(by(0.0, 200.0), now);
        assert_eq!(photo.part().y, 200 - 80);
    }

    #[test]
    fn a_photo_goes_to_the_next_screen_and_never_out_of_all_of_them() {
        let now = Instant::now();
        let push = |photo: &mut Pinned, x: f32, y: f32| {
            photo.see(at(100.0, 80.0), now);
            photo.see(Seen::Pressed, now);
            photo.see(Seen::Shifted(Vector::new(x, y)), now);
            photo.see(Seen::Released(now), now)
        };
        let mut photo = pinned();
        let start = photo.part();
        assert_eq!(push(&mut photo, 1700.0, 0.0), Do::ChangeScreen);
        assert_eq!(photo.screen(), "DP-2");
        assert_eq!(photo.part().x, start.x + 1700 - 1920);
        // As far as the pointer goes, which stays on the last pixel.
        assert_eq!(push(&mut photo, 9000.0, 9000.0), Do::Nothing);
        let part = photo.part();
        assert_eq!((part.x, part.y), (2559 - 100, 1439 - 80));

        // The screen is gone.
        photo.set_screens(screens()[..1].to_vec());
        assert_eq!(photo.screen(), "DP-1");
        assert_eq!((photo.part().x, photo.part().y), (1920 - 48, 1080 - 48));
    }

    #[test]
    fn hyprland_cuts_a_drag_between_two_screens_and_the_photo_goes_on() {
        let now = Instant::now();
        let mut photo = Pinned {
            cuts_drags: true,
            ..pinned()
        };
        let start = photo.part();
        let by = |x| Seen::Shifted(Vector::new(x, 0.0));
        photo.see(at(100.0, 80.0), now);
        photo.see(Seen::Pressed, now);
        photo.see(by(1700.0), now);
        assert_eq!(photo.see(Seen::Released(now), now), Do::ChangeScreen);
        assert_eq!(photo.see(at(100.0, 80.0), now), Do::Nothing);
        assert_eq!(photo.see(by(300.0), now), Do::Move);
        assert_eq!(photo.see(Seen::Released(now), now), Do::Nothing);
        assert_eq!(photo.part().x, start.x + 2000 - 1920);
        assert_eq!(photo.see(by(300.0), now), Do::Nothing, "nobody holds it");
    }

    #[test]
    fn the_wheel_changes_the_size_around_the_pointer() {
        let mut photo = pinned();
        let now = Instant::now();
        let before = photo.part();
        // On the right edge, which stays where it is.
        photo.see(at(before.width as f32, 0.0), now);
        assert_eq!(photo.see(Seen::Turned(1.0), now), Do::Paint);
        let after = photo.part();
        assert_eq!(photo.inside(1).0, 418);
        let right = |part: Part| part.x + part.width as i32;
        assert!((right(before) - right(after)).abs() <= 1);
        assert_eq!(before.y, after.y);
        for _ in 0..60 {
            photo.see(Seen::Turned(-1.0), now);
        }
        assert_eq!(photo.inside(1).0, 90);
        assert_eq!(photo.see(Seen::Turned(-1.0), now), Do::Nothing);
        for _ in 0..90 {
            photo.see(Seen::Turned(1.0), now);
        }
        assert_eq!(photo.inside(1).0, 1728, "not wider than the screen");
    }

    #[test]
    fn a_double_click_opens_and_the_button_or_the_middle_one_removes() {
        let mut photo = pinned();
        let now = Instant::now();
        let later = |ms| now + Duration::from_millis(ms);
        photo.see(at(100.0, 80.0), now);
        assert_eq!(photo.see(Seen::Pressed, now), Do::Nothing);
        photo.see(Seen::Released(now), now);
        assert_eq!(photo.see(Seen::Pressed, later(200)), Do::OpenInEditor);
        photo.see(Seen::Released(now), now);
        assert_eq!(photo.see(Seen::Pressed, later(300)), Do::Nothing);
        photo.see(Seen::Released(now), now);
        assert_eq!(
            photo.see(Seen::Pressed, later(900)),
            Do::Nothing,
            "too late"
        );
        photo.see(Seen::Released(now), now);

        assert_eq!(photo.see(Seen::PressedMiddle, now), Do::Remove);
        let cross = photo.cross().center();
        photo.see(at(cross.x, cross.y), now);
        assert_eq!(photo.see(Seen::Pressed, now), Do::Remove);
        // The button is not there while nobody points at the photo.
        assert_eq!(photo.see(Seen::Left, now), Do::Paint);
        assert!(!photo.is_pointed_at);
    }
}
