//! Choosing what to keep of a frozen screen: a drag keeps a region, a click
//! keeps the window under the pointer or, on the empty desktop, the screen.

use super::geometry::{Frame, between, squared};
use iced::Point;

/// A hand moves a little when it clicks. Under this distance, in pixels of the
/// window, a drag is a click.
pub const CLICK: f32 = 5.0;

#[derive(Debug, Clone)]
pub struct Choice {
    screen: Frame,
    /// From the highest to the lowest.
    windows: Vec<Frame>,
    pressed: Option<Point>,
    pointer: Option<Point>,
    dragging: bool,
    /// Shift is held: the region is a square.
    square: bool,
}

impl Choice {
    pub fn new(screen: Frame, windows: Vec<Frame>) -> Self {
        Self {
            screen,
            windows,
            pressed: None,
            pointer: None,
            dragging: false,
            square: false,
        }
    }

    /// What would be kept if the button was released here. It is lit in the
    /// window, with its size.
    pub fn frame(&self) -> Frame {
        match (self.pressed, self.pointer) {
            (Some(from), Some(to)) if self.dragging => {
                let to = if self.square { squared(from, to) } else { to };
                Frame::covering(between(from, to), self.screen)
            }
            (_, Some(at)) => self.under(at),
            _ => self.screen,
        }
    }

    fn under(&self, at: Point) -> Frame {
        let (x, y) = (at.x.max(0.0) as u32, at.y.max(0.0) as u32);
        self.windows
            .iter()
            .copied()
            .find(|window| window.contains(x, y))
            .unwrap_or(self.screen)
    }

    pub fn is_dragging(&self) -> bool {
        self.dragging
    }

    /// `click` is [`CLICK`] in pixels of the picture.
    pub fn move_to(&mut self, at: Point, square: bool, click: f32) {
        self.pointer = Some(at);
        self.square = square;
        if let Some(from) = self.pressed
            && from.distance(at) >= click
        {
            self.dragging = true;
        }
    }

    pub fn press(&mut self) {
        self.pressed = self.pointer;
        self.dragging = false;
    }

    /// The part to keep. `None` when the button was not pressed here first, or
    /// when the region has no pixel.
    pub fn release(&mut self) -> Option<Frame> {
        let kept = self.pressed.is_some().then(|| self.frame());
        self.cancel();
        kept.filter(|frame| !frame.is_empty())
    }

    /// Lets go of the region being drawn, on Escape.
    pub fn cancel(&mut self) {
        self.pressed = None;
        self.dragging = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Frame = Frame::new(0, 0, 1000, 600);
    const DIALOG: Frame = Frame::new(300, 200, 200, 100);
    const EDITOR: Frame = Frame::new(100, 100, 600, 400);

    fn choice() -> Choice {
        Choice::new(SCREEN, vec![DIALOG, EDITOR])
    }

    fn drag(choice: &mut Choice, from: (f32, f32), to: (f32, f32), square: bool) -> Option<Frame> {
        choice.move_to(Point::new(from.0, from.1), square, CLICK);
        choice.press();
        choice.move_to(Point::new(to.0, to.1), square, CLICK);
        choice.release()
    }

    #[test]
    fn a_click_takes_the_highest_window_or_the_screen() {
        let mut choice = choice();
        assert_eq!(choice.frame(), SCREEN, "before the pointer moves");
        for (at, window) in [
            ((350.0, 250.0), DIALOG),
            ((150.0, 150.0), EDITOR),
            ((900.0, 500.0), SCREEN),
        ] {
            choice.move_to(Point::new(at.0, at.1), false, CLICK);
            assert_eq!(choice.frame(), window, "lit under the pointer");
            assert_eq!(
                drag(&mut choice, at, (at.0 + 2.0, at.1 + 2.0), false),
                Some(window)
            );
        }
    }

    #[test]
    fn a_drag_takes_whole_pixels_in_any_direction() {
        let mut choice = choice();
        let region = Some(Frame::new(20, 30, 81, 51));
        assert_eq!(
            drag(&mut choice, (20.2, 30.9), (100.5, 80.1), false),
            region
        );
        assert_eq!(
            drag(&mut choice, (100.5, 80.1), (20.2, 30.9), false),
            region
        );
        assert_eq!(
            drag(&mut choice, (950.0, 550.0), (2000.0, 2000.0), false),
            Some(Frame::new(950, 550, 50, 50)),
            "past the edge of the screen"
        );
    }

    #[test]
    fn shift_makes_a_square() {
        assert_eq!(
            drag(&mut choice(), (100.0, 100.0), (60.0, 180.0), true),
            Some(Frame::new(20, 100, 80, 80))
        );
    }

    /// Coming back to the start of a drag must not turn it into a click on the
    /// window below.
    #[test]
    fn a_drag_stays_a_drag() {
        let mut choice = choice();
        choice.move_to(Point::new(350.0, 250.0), false, CLICK);
        choice.press();
        choice.move_to(Point::new(400.0, 300.0), false, CLICK);
        choice.move_to(Point::new(352.0, 252.0), false, CLICK);
        assert!(choice.is_dragging());
        assert_eq!(choice.release(), Some(Frame::new(350, 250, 2, 2)));
    }

    #[test]
    fn nothing_is_kept_without_a_press() {
        let mut choice = choice();
        assert_eq!(choice.release(), None);
        choice.press();
        assert_eq!(choice.release(), None, "the pointer never came");
        choice.move_to(Point::new(5.0, 5.0), false, CLICK);
        choice.press();
        choice.cancel();
        assert_eq!(choice.release(), None);
    }
}
