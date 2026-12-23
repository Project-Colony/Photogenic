//! The frozen screens, while the user chooses what to keep of them.
//!
//! The window shows one of them. The others can lie under sheets of their own,
//! see `veil.rs`: the pointer goes from one to the next, and a region with it.

use super::desk::Table;
use crate::engine::capture::{Capture, Window};
use crate::engine::choice::{self, CLICK, Choice, Held, REACH, Shape};
use crate::engine::document::Document;
use crate::engine::geometry::{Frame, Pixel};
use crate::engine::last_frame::{Kept, LastFrame};
use crate::engine::render::aim;
use crate::engine::span::{Origin, Span, Taken, spans};
use crate::i18n::t_with;
use crate::layer::{Corners, Light, Marks, Sticker};
use crate::screens::places::Places;
use crate::scrolling::{Monitor, Plan};
use crate::ui::Look;
use iced::advanced::image::Handle;
use iced::keyboard::Modifiers;
use iced::time::Instant;
use iced::{Point, Rectangle, Size, Vector};
use image::RgbaImage;
use std::sync::Arc;

pub struct Choosing {
    capture: Capture,
    spans: Vec<Span>,
    /// The span where the choice is made.
    span: usize,
    choice: Choice,
    /// The screen that the window shows.
    shown: usize,
    /// The screen where the hand was last seen.
    under: usize,
    /// Only to paint this screen.
    document: Document,
    pub table: Table,
    /// The loupe, when the pointer is on the screen of the window.
    loupe: Option<Loupe>,
    /// The size being typed.
    pub field: Option<Field>,
    /// What is chosen will be captured while the user scrolls it.
    pub scrolls: bool,
    /// The hand went on to a screen of another scale.
    is_stopped: bool,
    /// The button was released while a region was drawn, and it is not known
    /// yet by whom: when, and what was lit.
    let_go: Option<(Instant, Frame)>,
}

/// What is typed in the field of the size.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Field {
    pub text: String,
    /// The size that was lit when the field was opened, as long as nobody has
    /// changed it.
    is_untouched: bool,
    /// It was entered, and is not a size that can be used.
    pub is_refused: bool,
}

struct Loupe {
    /// What it was made for.
    aim: Pixel,
    words: Option<String>,
    scale: f32,
    /// The place of the pixel in the window, and the side to put it on.
    at: Point,
    way: choice::Way,
    size: Size,
    handle: Handle,
}

/// From the pointer to the loupe, in points: clear of a large pointer.
const APART: f32 = 20.0;

impl Choosing {
    pub fn new(capture: Capture, window: Size, scale_factor: f32) -> Self {
        let screen = &capture.screens[0];
        let document = Document::new(screen.picture.clone(), screen.scale);
        let spans = spans(&capture);
        let mut choosing = Self {
            table: Table::new(window, scale_factor, document.frame()),
            choice: Choice::new(spans[0].ground()),
            spans,
            span: 0,
            document,
            capture,
            shown: 0,
            under: 0,
            loupe: None,
            field: None,
            scrolls: false,
            is_stopped: false,
            let_go: None,
        };
        choosing.refresh();
        choosing
    }

    pub fn refresh(&mut self) {
        self.table.refresh(&self.document, self.document.frame());
    }

    /// Where the hand is, when that is not on the screen of the window: which
    /// screen, its size in points, its scale, and whether a window has it all.
    pub fn elsewhere(&self) -> Option<(usize, Size, f32, bool)> {
        let screen = &self.capture.screens[self.under];
        let place = (
            self.under,
            screen.place.size(),
            screen.scale,
            screen.is_taken,
        );
        (self.under != self.shown).then_some(place)
    }

    /// What to follow while the user scrolls it, or the key of the sentence that
    /// says why it cannot be.
    pub fn plan(&self, taken: &Taken) -> Result<Plan, &'static str> {
        /// Less than this, in pixels, has nothing to compare.
        const SMALLEST: u32 = 60;
        let part = taken.document.visible();
        let part = part.placed_in(taken.origin.place.unwrap_or_default());
        let mut parts = self.span().parts.iter();
        let first = parts
            .find(|screen| screen.frame.holds(part))
            .ok_or("scroll_one_screen")?;
        if part.width.min(part.height) < SMALLEST {
            return Err("scroll_too_small");
        }
        if self.capture.screens[first.screen].is_turned {
            return Err("scroll_turned");
        }
        let others = (0..self.screens()).filter(|screen| *screen != first.screen);
        let monitors = [first.screen].into_iter().chain(others).map(|screen| {
            let screen = &self.capture.screens[screen];
            Monitor {
                name: screen.name.clone(),
                size: screen.place.size(),
                scale: screen.scale,
            }
        });
        Ok(Plan {
            region: part.counted_in(first.frame),
            monitors: monitors.collect(),
        })
    }

    pub fn screens(&self) -> usize {
        self.capture.screens.len()
    }

    /// Whether a click can choose a window here.
    pub fn knows_windows(&self) -> bool {
        self.capture.knows_windows
    }

    fn span(&self) -> &Span {
        &self.spans[self.span]
    }

    /// What is lit: its size is the one of the picture to come.
    pub fn frame(&self) -> Frame {
        self.choice.frame()
    }

    /// The same in the window. Outside of it when it is on another screen.
    pub fn lit(&self) -> Rectangle {
        let nowhere = Rectangle::new(Point::new(-1.0, -1.0), Size::ZERO);
        self.on_screen(self.shown).map_or(nowhere, |area| {
            let view = &self.table.view;
            let ratio = 1.0 / view.distance_in_picture(1.0);
            Rectangle::new(view.to_window(area.position()), area.size() * ratio)
        })
    }

    /// The same in the pixels of a screen.
    fn on_screen(&self, screen: usize) -> Option<Rectangle> {
        let area = self.span().on_screen(screen, self.frame())?;
        let part = self.span().part(screen)?;
        let whole = Rectangle::with_size(part.frame.to_rectangle().size());
        area.intersects(&whole).then_some(area)
    }

    pub fn is_drawing(&self) -> bool {
        self.choice.is_drawing()
    }

    pub fn is_held(&self) -> bool {
        self.choice.is_held()
    }

    /// The pointer of the keyboard, in the window.
    pub fn cross(&self) -> Option<Point> {
        self.in_window(self.choice.cross()?)
    }

    /// The middle of a pixel. `None` when the window does not show it.
    fn in_window(&self, pixel: Pixel) -> Option<Point> {
        let part = self.span().part(self.shown)?;
        if !pixel.is_in(part.frame) {
            return None;
        }
        Some(self.table.view.to_window(Point::new(
            pixel.x as f32 - part.frame.x as f32 + 0.5,
            pixel.y as f32 - part.frame.y as f32 + 0.5,
        )))
    }

    /// What the hand or the keys point at, in the window.
    pub fn pointer(&self) -> Option<Point> {
        self.in_window(self.choice.aim()?)
    }

    /// The colour under the pointer.
    pub fn colour(&self) -> Option<[u8; 4]> {
        self.span().colour_at(&self.capture, self.choice.aim()?)
    }

    /// The hand is at a place of the window.
    pub fn move_in_window(&mut self, at: Point, modifiers: Modifiers) {
        let screen = &self.capture.screens[self.shown];
        let view = &self.table.view;
        let place = view.to_picture(at) - Point::ORIGIN;
        let place = screen.place.position() + place * (1.0 / screen.scale);
        self.move_to(place, modifiers, view.distance_in_picture(1.0));
    }

    /// The hand is at a place of a screen, in points.
    pub fn move_on_screen(&mut self, screen: usize, at: Point, modifiers: Modifiers) {
        let Some(screen) = self.capture.screens.get(screen) else {
            return;
        };
        let place = screen.place.position() + (at - Point::ORIGIN);
        self.move_to(place, modifiers, screen.scale);
    }

    /// The hand is at a place of the desktop, in points. One point where the
    /// hand is has `unit` pixels.
    fn move_to(&mut self, at: Point, modifiers: Modifiers, unit: f32) {
        let mut screens = self.capture.screens.iter();
        let under = screens.position(|screen| screen.place.contains(at));
        let span = under.and_then(|screen| {
            let mut spans = self.spans.iter();
            spans.position(|span| span.part(screen).is_some())
        });
        self.under = under.unwrap_or(self.under);
        if let Some(span) = span.filter(|span| *span != self.span) {
            if self.choice.is_drawing() || self.choice.is_held() {
                self.is_stopped = true;
            } else {
                self.go_to(span);
            }
        }
        let held = Held {
            square: modifiers.shift(),
            loose: modifiers.alt(),
            click: CLICK * unit,
            reach: REACH * unit,
        };
        self.choice.move_to(self.span().pixel(at), held);
    }

    fn go_to(&mut self, span: usize) {
        self.span = span;
        let shape = self.choice.shape();
        self.choice = Choice::new(self.span().ground());
        if self.fits(shape) {
            self.choice.set_shape(shape);
        }
    }

    /// True once after the hand has tried to draw over a screen of another
    /// scale.
    pub fn has_stopped(&mut self) -> bool {
        std::mem::take(&mut self.is_stopped)
    }

    pub fn press(&mut self) {
        // A button that goes down again was up.
        self.let_go = None;
        self.choice.press();
    }

    pub fn is_stroke(&self) -> bool {
        self.choice.is_stroke()
    }

    /// The desktop has taken the button out of the hand.
    pub fn go_on_alone(&mut self) {
        self.let_go = None;
        self.choice.go_on_alone();
    }

    /// The button was released, by the hand or by the desktop: what is lit now
    /// counts if it was the hand.
    pub fn let_go(&mut self, at: Instant) {
        self.let_go = Some((at, self.frame()));
    }

    /// Whether the release at `at` still waits for its answer.
    pub fn has_let_go(&self, at: Instant) -> bool {
        self.let_go.is_some_and(|(since, _)| since == at)
    }

    pub fn release(&mut self) -> Option<Taken> {
        let before = self.let_go.take();
        let frame = self.choice.release()?;
        Some(self.take(before.map_or(frame, |(_, frame)| frame)))
    }

    fn take(&self, frame: Frame) -> Taken {
        self.span().take(&self.capture, frame)
    }

    pub fn step(&mut self, by: Vector) {
        self.choice.step(by.x as i32, by.y as i32);
    }

    pub fn enter(&mut self) -> Option<Taken> {
        let frame = self.choice.enter()?;
        Some(self.take(frame))
    }

    pub fn space(&mut self) -> Option<Taken> {
        let frame = self.choice.space()?;
        Some(self.take(frame))
    }

    /// Space is released.
    pub fn put_down(&mut self) {
        self.choice.put_down();
    }

    /// Tab: lights the next window.
    pub fn next_window(&mut self, forward: bool) {
        self.choice.next_window(forward);
    }

    /// Lights the next screen. The window shows it when nothing else does.
    pub fn next_screen(&mut self, has_sheets: bool, window: Size, scale_factor: f32) {
        let holds = |part: &&crate::engine::span::Part| part.frame.holds(self.frame());
        let lit = self.span().parts.iter().find(holds);
        let lit = lit.map_or(self.shown, |part| part.screen);
        let Some(next) = choice::next(Some(lit), self.screens(), true) else {
            return;
        };
        let mut spans = self.spans.iter().enumerate();
        let found = spans.find_map(|(index, span)| {
            let mut parts = span.parts.iter();
            Some((index, parts.position(|part| part.screen == next)?))
        });
        let Some((span, part)) = found else {
            return;
        };
        if span != self.span {
            self.go_to(span);
        }
        self.choice.light_screen(part);
        if !has_sheets && next != self.shown {
            self.shown = next;
            let screen = &self.capture.screens[next];
            self.document = Document::new(screen.picture.clone(), screen.scale);
            self.table = Table::new(window, scale_factor, self.document.frame());
            self.loupe = None;
            self.refresh();
        }
    }

    /// The window that is lit, and where it is, for a picture of it alone.
    pub fn window(&self) -> Option<(Window, Origin, f32)> {
        let window = &self.span().windows[self.choice.window()?];
        let taken = self.take(window.frame);
        let origin = Origin {
            place: None,
            program: Some(window.program.clone()),
            ..taken.origin
        };
        Some((window.clone(), origin, self.span().scale))
    }

    /// The place of the last capture. `None` when its screen is gone or has
    /// changed.
    pub fn again(&self, last: &LastFrame) -> Option<Taken> {
        let Kept { span, frame } = last.find(&self.capture, &self.spans)?;
        Some(self.spans[span].take(&self.capture, frame))
    }

    /// Escape: lets go of the region being drawn, then of the size that was
    /// typed. False when there was neither.
    pub fn cancel(&mut self) -> bool {
        self.let_go = None;
        if self.choice.cancel() {
            return true;
        }
        let had_shape = self.choice.shape() != Shape::Free;
        self.choice.set_shape(Shape::Free);
        had_shape
    }

    fn fits(&self, shape: Shape) -> bool {
        let limits = self.span().limits;
        match shape {
            Shape::Size(width, height) => width <= limits.width && height <= limits.height,
            _ => true,
        }
    }

    /// Opens the field with what was typed before, or with the size of what is
    /// lit, to correct one number of it. A whole screen is not a choice yet:
    /// the field is empty then, and shows an example.
    pub fn open_field(&mut self) {
        let frame = self.frame();
        let is_chosen = self.is_drawing() || self.choice.window().is_some();
        let text = match self.choice.shape() {
            Shape::Free if is_chosen => Shape::Size(frame.width, frame.height).written(),
            shape => shape.written(),
        };
        self.field = Some(Field {
            text,
            is_untouched: true,
            is_refused: false,
        });
    }

    pub fn type_size(&mut self, text: &str) {
        self.field = Some(Field {
            text: choice::typed(text),
            is_untouched: false,
            is_refused: false,
        });
    }

    /// The hand goes back to the picture: what was typed counts, as with Enter.
    /// False when it cannot be used, and the field stays open to say so.
    pub fn leave_field(&mut self) -> bool {
        if self.field.as_ref().is_some_and(|field| field.is_untouched) {
            self.field = None;
        }
        self.accept_field();
        self.field.is_none()
    }

    /// Uses what was typed, and closes the field unless it means nothing.
    pub fn accept_field(&mut self) {
        let Some(field) = &mut self.field else {
            return;
        };
        match Shape::read(&field.text) {
            Ok(shape) if self.fits(shape) => {
                self.choice.set_shape(shape);
                self.field = None;
            }
            _ => {
                if let Some(field) = &mut self.field {
                    field.is_refused = true;
                }
            }
        }
    }

    pub fn has_shape(&self) -> bool {
        self.choice.shape() != Shape::Free
    }

    /// The largest size that can be typed.
    pub fn limits(&self) -> Frame {
        self.span().limits
    }

    /// The size of the region, once there is one: the loupe says it.
    fn words(&self) -> Option<String> {
        let frame = self.frame();
        let numbers = [frame.width.to_string(), frame.height.to_string()];
        let [width, height] = &numbers;
        let words = || t_with("size", &[("width", width), ("height", height)]);
        self.is_drawing().then(words)
    }

    /// Brings the loupe up to date with the pointer.
    pub fn refresh_loupe(&mut self, look: &Look, scale_factor: f32) {
        let aim = self.choice.aim().filter(|_| self.field.is_none());
        let Some((aim, at)) = aim.and_then(|aim| Some((aim, self.in_window(aim)?))) else {
            self.loupe = None;
            return;
        };
        let (words, way) = (self.words(), self.choice.way());
        // The letters follow the size of the window too.
        let scale = look.in_pixels(scale_factor).scale;
        if let Some(loupe) = &mut self.loupe
            && loupe.aim == aim
            && loupe.words == words
            && loupe.scale == scale
        {
            (loupe.at, loupe.way) = (at, way);
            return;
        }
        let picture = self.loupe_at(aim, look, scale_factor);
        let (width, height) = picture.dimensions();
        self.loupe = Some(Loupe {
            aim,
            words,
            scale,
            at,
            way,
            size: Size::new(width as f32, height as f32) * (1.0 / scale_factor),
            handle: Handle::from_rgba(width, height, picture.into_raw()),
        });
    }

    fn loupe_at(&self, aim: Pixel, look: &Look, scale: f32) -> RgbaImage {
        let seen = |pixel| self.span().colour_at(&self.capture, pixel);
        aim::loupe(seen, aim, self.words().as_deref(), &look.in_pixels(scale))
    }

    /// The loupe, and where it is in a window of this size.
    pub fn loupe(&self, window: Size) -> Option<(Rectangle, Handle)> {
        let loupe = self.loupe.as_ref()?;
        let place = beside(loupe.at, loupe.way, loupe.size, window);
        Some((place, loupe.handle.clone()))
    }

    /// What a sheet over `screen` shows.
    pub fn marks(&self, screen: usize) -> Marks {
        let shown = &self.capture.screens[screen];
        let (scale, points) = (shown.scale, shown.place.size());
        let (width, height) = shown.picture.dimensions();
        let whole = Frame::new(0, 0, width, height);
        let look = Look::current(points);
        let places = Places::new(points, &look);
        let lit = self.on_screen(screen);
        let around = lit.map(|area| Frame::covering(area, whole));
        let is_everything = around == Some(whole);

        let light = if is_everything {
            Light::Everywhere
        } else {
            Light::Only {
                frame: around.unwrap_or_default(),
                shade: shade(&look),
            }
        };
        let corners = lit.map(|area| Corners {
            around: if is_everything {
                places.inside * scale
            } else {
                area
            },
            arm: places.arm * scale,
            width: 3.0 * places.unit.max(0.7) * scale,
        });
        let aim = self.choice.aim().and_then(|aim| {
            let part = self.span().part(screen)?;
            aim.is_in(part.frame).then_some((aim, part.frame))
        });
        let loupe = aim.map(|(aim, part)| {
            let picture = self.loupe_at(aim, &look, scale);
            let at = Point::new(aim.x as f32 - part.x as f32, aim.y as f32 - part.y as f32);
            let size = Size::new(picture.width() as f32, picture.height() as f32);
            let place = beside(
                Point::new(at.x / scale, at.y / scale),
                self.choice.way(),
                size * (1.0 / scale),
                points,
            );
            Sticker {
                x: (place.x * scale) as i32,
                y: (place.y * scale) as i32,
                picture: Arc::new(picture),
            }
        });
        Marks {
            light,
            corners,
            stickers: loupe.into_iter().collect(),
        }
    }
}

/// How dark what is not chosen is.
pub fn shade(look: &Look) -> f32 {
    if look.strong { 0.72 } else { 0.55 }
}

/// Beside `at`, on the side of `way`, or on the other one where the window
/// ends.
fn beside(at: Point, way: choice::Way, size: Size, window: Size) -> Rectangle {
    let along = |at: f32, way: i32, length: f32, window: f32| {
        let (before, after) = (at - APART - length, at + APART);
        let place = match way {
            1 if after + length <= window => after,
            1 => before,
            _ if before >= 0.0 => before,
            _ => after,
        };
        place.clamp(0.0, (window - length).max(0.0))
    };
    let (x, y) = way;
    let corner = Point::new(
        along(at.x, x, size.width, window.width).round(),
        along(at.y, y, size.height, window.height).round(),
    );
    Rectangle::new(corner, size)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_loupe_never_covers_the_pointer_nor_leaves_the_window() {
        let window = Size::new(1160.0, 560.0);
        let size = Size::new(145.0, 174.0);
        for way in [(1, 1), (-1, 1), (1, -1), (-1, -1)] {
            for x in [0.0, 100.0, 580.0, 1100.0, 1159.0] {
                for y in [0.0, 150.0, 280.0, 500.0, 559.0] {
                    let at = Point::new(x, y);
                    let loupe = beside(at, way, size, window);
                    assert!(loupe.is_within(&Rectangle::with_size(window)), "{at:?}");
                    assert!(!loupe.expand(8.0).contains(at), "{at:?} {way:?}");
                }
            }
        }
        let loupe = beside(Point::new(500.0, 200.0), (1, 1), size, window);
        assert!(loupe.x > 500.0 && loupe.y > 200.0, "where nothing is drawn");
    }
}
