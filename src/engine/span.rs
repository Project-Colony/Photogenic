//! The screens of a capture that can be seen as one picture: those that count
//! the same number of pixels for a point. A region can go across them, one
//! pixel for one. Between two scales it cannot: one side would be blurred.

use super::capture::{Capture, Window};
use super::choice::Ground;
use super::document::Document;
use super::geometry::{Frame, Pixel};
use super::scroll::Missing;
use iced::{Point, Rectangle, Vector};
use image::RgbaImage;
use std::sync::Arc;

/// Two screens of 1.25 can measure 1.2499 and 1.2502: their size in points is
/// rounded.
const SAME_SCALE: f32 = 0.005;

#[derive(Debug, Clone)]
pub struct Span {
    pub scale: f32,
    /// The corner of the whole, on the desktop.
    origin: Point,
    pub limits: Frame,
    pub parts: Vec<Part>,
    /// From the highest to the lowest. One that is on two screens is here once.
    pub windows: Vec<Window>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Part {
    /// Which screen of the capture.
    pub screen: usize,
    pub frame: Frame,
}

/// What was taken out of a capture, ready for the editor.
pub struct Taken {
    pub document: Document,
    pub origin: Origin,
}

/// Where a picture comes from, once the capture is no longer there.
#[derive(Debug, Clone, Default)]
pub struct Origin {
    /// The names of the screens, and where they are in their span. The one in
    /// use is first.
    pub screens: Vec<(String, Frame)>,
    /// Where the corner of the picture is in the span. `None` for a window
    /// alone, which can be taken from under others.
    pub place: Option<Frame>,
    /// The program of the window that was taken.
    pub program: Option<String>,
    /// What a page that was scrolled lacks. `None` for any other picture.
    pub missing: Option<Vec<Missing>>,
}

impl Origin {
    /// The screen that `visible`, a part of the picture, comes from, and where
    /// this part is in the span.
    pub fn screen_of(&self, visible: Frame) -> Option<(&(String, Frame), Frame)> {
        let part = visible.placed_in(self.place.unwrap_or_default());
        let holds = |(_, screen): &&(String, Frame)| screen.holds(part);
        let screen = self.screens.iter().find(holds).or(self.screens.first())?;
        Some((screen, part))
    }
}

/// Every screen of the capture, each in one span. The one in use is in the
/// first span, and first in it.
pub fn spans(capture: &Capture) -> Vec<Span> {
    let mut left: Vec<usize> = (0..capture.screens.len()).collect();
    let mut spans = Vec::new();
    while let Some(first) = left.first() {
        let scale = capture.screens[*first].scale;
        let (together, others) = left
            .into_iter()
            .partition(|screen| (capture.screens[*screen].scale - scale).abs() < SAME_SCALE);
        left = others;
        spans.push(Span::new(capture, together, scale));
    }
    spans
}

impl Span {
    fn new(capture: &Capture, screens: Vec<usize>, scale: f32) -> Self {
        let place = |screen: usize| capture.screens[screen].place;
        let lowest = |along: fn(Rectangle) -> f32| {
            let starts = screens.iter().map(|screen| along(place(*screen)));
            starts.fold(f32::INFINITY, f32::min)
        };
        let origin = Point::new(lowest(|place| place.x), lowest(|place| place.y));
        let parts: Vec<_> = screens
            .iter()
            .map(|&screen| {
                let corner = (place(screen).position() - origin) * scale;
                let picture = &capture.screens[screen].picture;
                Part {
                    screen,
                    frame: Frame::new(
                        corner.x.round() as u32,
                        corner.y.round() as u32,
                        picture.width(),
                        picture.height(),
                    ),
                }
            })
            .collect();
        let limits = parts
            .iter()
            .map(|part| part.frame)
            .reduce(Frame::union)
            .unwrap_or_default();

        let mut windows: Vec<Window> = Vec::new();
        for part in &parts {
            for window in &capture.screens[part.screen].windows {
                let frame = window.frame.placed_in(part.frame);
                let is_known = |other: &&mut Window| {
                    !window.identifier.is_empty() && other.identifier == window.identifier
                };
                match windows.iter_mut().find(is_known) {
                    Some(known) => known.frame = known.frame.union(frame),
                    None => windows.push(Window {
                        frame,
                        ..window.clone()
                    }),
                }
            }
        }
        Self {
            scale,
            origin,
            limits,
            parts,
            windows,
        }
    }

    pub fn ground(&self) -> Ground {
        Ground {
            limits: self.limits,
            screens: self.parts.iter().map(|part| part.frame).collect(),
            windows: self.windows.iter().map(|window| window.frame).collect(),
        }
    }

    pub fn part(&self, screen: usize) -> Option<&Part> {
        self.parts.iter().find(|part| part.screen == screen)
    }

    /// The pixel at a place of the desktop, which can be outside of the span.
    pub fn pixel(&self, at: Point) -> Pixel {
        Pixel::under(Point::ORIGIN + (at - self.origin) * self.scale)
    }

    /// The colour of a pixel. `None` where no screen shows anything.
    pub fn colour_at(&self, capture: &Capture, at: Pixel) -> Option<[u8; 4]> {
        let part = self.parts.iter().find(|part| at.is_in(part.frame))?;
        let picture = &capture.screens[part.screen].picture;
        let (x, y) = (at.x as u32 - part.frame.x, at.y as u32 - part.frame.y);
        picture.get_pixel_checked(x, y).map(|pixel| pixel.0)
    }

    /// The program of the window that `frame` is a part of. `None` for a
    /// region that shows more than one window.
    pub fn program_at(&self, frame: Frame) -> Option<&str> {
        let middle = Pixel::under(frame.to_rectangle().center());
        let window = self
            .windows
            .iter()
            .find(|window| middle.is_in(window.frame))?;
        let is_whole = window.frame.holds(frame) && !window.program.is_empty();
        is_whole.then_some(window.program.as_str())
    }

    /// The picture that `frame` is a part of, with the crop on it: the one of
    /// a screen when that is enough, or the screens side by side.
    pub fn take(&self, capture: &Capture, frame: Frame) -> Taken {
        let around = self.parts.iter().find(|part| part.frame.holds(frame));
        let (picture, place) = match around {
            Some(part) => (capture.screens[part.screen].picture.clone(), part.frame),
            None => (Arc::new(self.side_by_side(capture)), self.limits),
        };
        let screens = self.parts.iter();
        let screens = screens.map(|part| (capture.screens[part.screen].name.clone(), part.frame));
        Taken {
            document: Document::new(picture, self.scale).cropped_to(frame.counted_in(place)),
            origin: Origin {
                screens: screens.collect(),
                place: Some(place),
                program: self.program_at(frame).map(str::to_string),
                missing: None,
            },
        }
    }

    /// Where there is no screen, the picture is transparent.
    fn side_by_side(&self, capture: &Capture) -> RgbaImage {
        let mut whole = RgbaImage::new(self.limits.width, self.limits.height);
        for part in &self.parts {
            let picture = &*capture.screens[part.screen].picture;
            let (x, y) = (i64::from(part.frame.x), i64::from(part.frame.y));
            image::imageops::replace(&mut whole, picture, x, y);
        }
        whole
    }

    /// `frame` as it is on one screen, in the points of its window. It can be
    /// partly or wholly outside.
    pub fn on_screen(&self, screen: usize, frame: Frame) -> Option<Rectangle> {
        let part = self.part(screen)?;
        let corner = Vector::new(part.frame.x as f32, part.frame.y as f32);
        Some(frame.to_rectangle() - corner)
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::engine::capture::Screen;
    use crate::engine::render::flatten;
    use iced::Size;
    use image::Rgba;

    /// A screen of one colour at a place in points.
    pub fn screen(name: &str, x: f32, y: f32, size: (u32, u32), scale: f32, grey: u8) -> Screen {
        let points = Size::new(size.0 as f32 / scale, size.1 as f32 / scale);
        Screen {
            name: name.to_string(),
            picture: Arc::new(RgbaImage::from_pixel(
                size.0,
                size.1,
                Rgba([grey, grey, grey, 255]),
            )),
            scale,
            place: Rectangle::new(Point::new(x, y), points),
            windows: Vec::new(),
            active: None,
            is_taken: false,
            is_turned: false,
        }
    }

    pub fn capture(screens: Vec<Screen>) -> Capture {
        Capture {
            screens,
            knows_windows: true,
        }
    }

    fn window(frame: Frame, program: &str) -> Window {
        Window {
            frame,
            program: program.to_string(),
            identifier: program.to_string(),
            ..Window::default()
        }
    }

    #[test]
    fn two_screens_of_the_same_scale_are_one_picture_with_a_gap() {
        // The second screen is on the left and lower.
        let capture = capture(vec![
            screen("A", 0.0, 0.0, (100, 60), 1.0, 10),
            screen("B", -80.0, 20.0, (80, 60), 1.0, 20),
        ]);
        let [span] = &spans(&capture)[..] else {
            panic!("one span");
        };
        assert_eq!(span.limits, Frame::new(0, 0, 180, 80));
        assert_eq!(span.part(0).unwrap().frame, Frame::new(80, 0, 100, 60));
        assert_eq!(span.pixel(Point::new(0.0, 0.0)), Pixel::new(80, 0));
        assert_eq!(span.pixel(Point::new(-80.4, 25.0)), Pixel::new(-1, 25));

        let across = Frame::new(70, 10, 20, 70);
        let taken = span.take(&capture, across);
        assert_eq!(taken.document.visible(), across);
        let picture = flatten(&taken.document);
        let pixel = |x: u32, y: u32| picture.get_pixel(x - 70, y - 10).0;
        assert_eq!(pixel(79, 30), [20, 20, 20, 255]);
        assert_eq!(pixel(80, 30), [10, 10, 10, 255]);
        assert_eq!(pixel(70, 19), [0; 4], "above the second screen");
        assert_eq!(pixel(80, 60), [0; 4], "under the first one");
        assert_eq!(span.colour_at(&capture, Pixel::new(70, 19)), None);
        assert_eq!(
            span.colour_at(&capture, Pixel::new(79, 30)),
            Some([20, 20, 20, 255])
        );

        // On one screen, the crop can only go as far as this screen.
        let taken = span.take(&capture, Frame::new(90, 10, 5, 5));
        assert_eq!(taken.document.frame(), Frame::new(0, 0, 100, 60));
        assert_eq!(taken.document.visible(), Frame::new(10, 10, 5, 5));
        assert!(!taken.document.has_unkept_work());
        let (screen, part) = taken.origin.screen_of(taken.document.visible()).unwrap();
        assert_eq!((screen.0.as_str(), part), ("A", Frame::new(90, 10, 5, 5)));
    }

    #[test]
    fn screens_of_two_scales_are_not_mixed() {
        let capture = capture(vec![
            screen("A", 0.0, 0.0, (125, 100), 1.25, 0),
            screen("B", 100.0, 0.0, (100, 100), 1.0, 0),
            screen("C", 0.0, 80.0, (125, 125), 1.2499, 0),
        ]);
        let spans = spans(&capture);
        let screens = |span: &Span| {
            span.parts
                .iter()
                .map(|part| part.screen)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            spans.iter().map(screens).collect::<Vec<_>>(),
            [vec![0, 2], vec![1]]
        );
        assert_eq!(
            spans[0].part(2).unwrap().frame,
            Frame::new(0, 100, 125, 125)
        );
        assert_eq!(spans[1].pixel(Point::new(110.0, 5.0)), Pixel::new(10, 5));
        assert!(spans[1].part(0).is_none());
    }

    #[test]
    fn a_window_on_two_screens_is_whole_and_gives_its_name() {
        let mut capture = capture(vec![
            screen("A", 0.0, 0.0, (100, 60), 1.0, 0),
            screen("B", 100.0, 0.0, (100, 60), 1.0, 0),
        ]);
        capture.screens[0].windows = vec![window(Frame::new(80, 10, 20, 30), "firefox")];
        capture.screens[1].windows = vec![
            window(Frame::new(0, 10, 15, 30), "firefox"),
            window(Frame::new(0, 0, 100, 60), "kitty"),
        ];
        let span = &spans(&capture)[0];
        let frames: Vec<_> = span.windows.iter().map(|window| window.frame).collect();
        assert_eq!(
            frames,
            [Frame::new(80, 10, 35, 30), Frame::new(100, 0, 100, 60)]
        );
        let program = |x, y, width, height| span.program_at(Frame::new(x, y, width, height));
        assert_eq!(program(85, 12, 25, 20), Some("firefox"));
        assert_eq!(program(150, 30, 20, 20), Some("kitty"));
        assert_eq!(program(70, 12, 40, 20), None, "more than the window");
        assert_eq!(program(5, 5, 10, 10), None, "the empty desktop");
    }
}
