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
    /// The photo is elsewhere on its screen.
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
    /// The place of the photo that the hand holds.
    held: Option<Point>,
    pointer: Point,
    /// The pointer is on it.
    pub is_pointed_at: bool,
    /// It was moved, and the desktop has not drawn it there yet: the places of
    /// the pointer are still counted from where it was.
    is_moving: bool,
    last_press: Option<(Instant, Point)>,
}

impl Pinned {
    /// `screens` has at least one, the one in use first. `rank` is how many
    /// photos are there already: the next one leaves them in sight.
    pub fn new(
        pixels: (u32, u32),
        screens: Vec<Screen>,
        at: Option<(f32, f32)>,
        rank: usize,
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
            is_moving: false,
            last_press: None,
        };
        let size = pinned.size();
        let (screen, step) = (pinned.area(), 30.0 * (rank % 8) as f32);
        pinned.corner = match at {
            Some((x, y)) => Point::new(x - size.width / 2.0, y - size.height / 2.0),
            None => Point::new(
                screen.width - size.width - 40.0 - step,
                screen.height - size.height - 60.0 - step,
            ),
        };
        pinned.keep_in_sight();
        pinned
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
        (self.held, self.is_moving, self.is_pointed_at) = (None, false, false);
        self.keep_in_sight();
    }

    pub fn see(&mut self, seen: Seen, now: Instant) -> Do {
        match seen {
            Seen::Moved(_, at) => {
                self.pointer = at;
                if let Some(held) = self.held {
                    if self.is_moving || at == held {
                        return Do::Nothing;
                    }
                    self.corner += at - held;
                    self.is_moving = true;
                    // The next press is not the second one of a double click.
                    self.last_press = None;
                    return Do::Move;
                }
                if std::mem::replace(&mut self.is_pointed_at, true) {
                    Do::Nothing
                } else {
                    Do::Paint
                }
            }
            Seen::Drawn => {
                self.is_moving = false;
                Do::Nothing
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
                self.held = Some(at);
                Do::Nothing
            }
            Seen::Released(_) => {
                if self.held.take().is_none() {
                    return Do::Nothing;
                }
                self.is_moving = false;
                self.settle()
            }
            Seen::PressedMiddle => Do::Remove,
            Seen::Turned(lines) => self.resize(lines),
            _ => Do::Nothing,
        }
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

    /// The hand has let go. A photo can go on over the next screen only once it
    /// is there: a surface belongs to one screen.
    fn settle(&mut self) -> Do {
        let before = self.corner;
        let size = self.size();
        let own = self.area();
        let middle = own.position()
            + Vector::new(
                self.corner.x + size.width / 2.0,
                self.corner.y + size.height / 2.0,
            );
        let other = self
            .screens
            .iter()
            .position(|(_, area)| area.contains(middle));
        if let Some(other) = other.filter(|other| *other != self.screen) {
            let next = self.screens[other].1;
            self.corner += own.position() - next.position();
            self.screen = other;
            self.keep_in_sight();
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
        Pinned::new((1600, 900), screens(), Some((500.0, 400.0)), 0)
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
            let photo = Pinned::new(pixels, screens(), None, 0);
            assert_eq!(photo.inside(1), inside);
            let part = photo.part();
            assert!(part.width > inside.0 && part.height > inside.1);
        }
        // The next ones do not hide it.
        let corners: Vec<_> = (0..3)
            .map(|rank| Pinned::new((1600, 900), screens(), None, rank).part())
            .collect();
        assert!(corners[0].x > corners[1].x && corners[1].y > corners[2].y);
        assert!(corners[0].x + corners[0].width as i32 <= 1920);
    }

    /// The places of the pointer are counted from the photo, which moves under
    /// it.
    #[test]
    fn the_photo_follows_the_hand_without_going_past_it() {
        let mut photo = pinned();
        let start = photo.part();
        let now = Instant::now();
        assert_eq!(photo.see(at(100.0, 80.0), now), Do::Paint, "the button");
        photo.see(Seen::Pressed, now);
        assert_eq!(photo.see(at(130.0, 90.0), now), Do::Move);
        // Sent before the desktop has moved it: counted from the old place.
        assert_eq!(photo.see(at(140.0, 95.0), now), Do::Nothing);
        photo.see(Seen::Drawn, now);
        assert_eq!(photo.see(at(110.0, 85.0), now), Do::Move);
        photo.see(Seen::Drawn, now);
        assert_eq!(photo.see(at(100.0, 80.0), now), Do::Nothing, "it is there");
        assert_eq!(photo.see(Seen::Released(now), now), Do::Nothing);
        let end = photo.part();
        assert_eq!((end.x - start.x, end.y - start.y), (40, 15));
        assert_eq!(
            photo.see(at(50.0, 50.0), now),
            Do::Nothing,
            "nobody holds it"
        );
    }

    #[test]
    fn a_photo_goes_to_the_next_screen_and_never_out_of_all_of_them() {
        let now = Instant::now();
        let push = |photo: &mut Pinned, x: f32, y: f32| {
            photo.see(at(100.0, 80.0), now);
            photo.see(Seen::Pressed, now);
            photo.see(at(100.0 + x, 80.0 + y), now);
            photo.see(Seen::Drawn, now);
            photo.see(Seen::Released(now), now)
        };
        let mut photo = pinned();
        let start = photo.part();
        assert_eq!(push(&mut photo, 1700.0, 0.0), Do::ChangeScreen);
        assert_eq!(photo.screen(), "DP-2");
        assert_eq!(photo.part().x, start.x + 1700 - 1920);
        assert_eq!(push(&mut photo, 9000.0, 9000.0), Do::Move);
        let part = photo.part();
        assert_eq!((part.x, part.y), (2560 - 48, 1440 - 48));

        // The screen is gone.
        photo.set_screens(screens()[..1].to_vec());
        assert_eq!(photo.screen(), "DP-1");
        assert_eq!((photo.part().x, photo.part().y), (1920 - 48, 1080 - 48));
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
