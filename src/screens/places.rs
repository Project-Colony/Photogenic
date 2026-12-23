//! Where everything stands in a window of any size. The numbers are the ones of
//! the design, which is 1160 points wide and 560 high.

use crate::ui::Look;
use iced::{Point, Rectangle, Size, Vector};

/// From the edge of the window to the corners of the viewfinder.
const INSET: f32 = 34.0;
/// The bar, and what it loses when its colours are folded into one.
pub const BAR: Size = Size::new(560.0, 64.0);
pub const FOLDED: f32 = 60.0;
/// The colours take their room from the picture in a narrower window.
const FOLDS_UNDER: f32 = 900.0;
/// Under the bar.
const BELOW_BAR: f32 = 44.0;
/// The middle of the name and of the size, from the top.
const HEADER: f32 = 50.0;
/// From the side of the window to the name.
const HEADER_SIDE: f32 = 94.0;

/// The two photos of the pile, from the corner of the window, with the space
/// under them.
const PILE: Size = Size::new(258.0, 245.0);
const UNDER_PILE: f32 = 45.0;

#[derive(Debug, Clone, Copy)]
pub struct Places {
    pub window: Size,
    /// Pixels of the window for one point of the design.
    pub unit: f32,
    /// The rectangle of the four corners when the picture fills the window.
    pub inside: Rectangle,
    /// The arms of the corners.
    pub arm: f32,
    pub bar: Rectangle,
    /// The bar is under the name of the program, and what it opens is under it.
    pub bar_on_top: bool,
    /// Pixels of the window for one point of the bar.
    pub bar_unit: f32,
    /// The colours are one dot, which opens the others.
    pub folded: bool,
    pub header: f32,
    /// Where the button around the name ends.
    pub under_header: f32,
    pub header_side: f32,
    /// The width of one, in the name and in the size.
    pub letter: f32,
    pub shows_size: bool,
    pub shows_pile: bool,
    pub pile_unit: f32,
    /// How far the pile is above its place, to leave the bar free.
    pub pile_raised: f32,
}

impl Places {
    pub fn new(window: Size, look: &Look) -> Self {
        let everything = Rectangle::new(Point::ORIGIN, window);
        // A small window keeps the shape of the design, up to a point.
        let unit = (window.width / 700.0)
            .min(window.height / 460.0)
            .clamp(0.45, 1.0)
            * look.zoom;
        let inside = everything.shrink(INSET * unit);

        // The symbols grow with the letters, as far as the window allows.
        let wanted = look.typo.scale.max(0.85);
        let room = window.width - 24.0;
        let folded = window.width < FOLDS_UNDER || BAR.width * wanted.min(1.0) > room;
        let width = BAR.width - if folded { FOLDED } else { 0.0 };
        let bar_unit = wanted
            .min(room / width)
            .min(window.height / 5.5 / BAR.height)
            .max(0.4);
        let size = Size::new(width * bar_unit, BAR.height * bar_unit);
        let below = BELOW_BAR * unit.min(window.height / 560.0);
        let bar = Rectangle::new(
            Point::new(
                ((window.width - size.width) / 2.0).round(),
                (window.height - below - size.height).round(),
            ),
            size,
        );

        let pile_unit = unit;
        let pile_left = window.width - PILE.width * pile_unit;
        let is_under = bar.x + bar.width > pile_left;
        let pile_raised = if is_under {
            (window.height - bar.y + 14.0 - UNDER_PILE * pile_unit).max(0.0)
        } else {
            0.0
        };
        let header_side = HEADER_SIDE * unit;
        let letter = look.sz(15.0) * 0.62;
        let header = HEADER * unit.max(0.7);
        Self {
            window,
            unit,
            inside,
            arm: 40.0 * unit,
            bar,
            bar_on_top: false,
            bar_unit,
            folded,
            header,
            under_header: header + look.sz(17.0) * 0.65 + look.px(5.0),
            header_side,
            letter,
            // "Photogenic" and "1920 x 1080   100 %".
            shows_size: window.width > 2.0 * header_side + 34.0 * letter,
            // Below the name, and with some of the picture left beside it.
            shows_pile: window.height - pile_raised > PILE.height * pile_unit + header * 1.4
                && window.width > 340.0,
            pile_unit,
            pile_raised,
        }
    }

    pub fn with_bar_on_top(mut self) -> Self {
        self.bar.y = (self.under_header + 10.0 * self.unit).round();
        self.bar_on_top = true;
        self
    }

    /// The corner of a panel of this size beside the bar, in the middle of
    /// `tool`, which is a distance from the left. When it would cover one of the
    /// `areas`, it goes along the bar, then to the other side of the window. It
    /// goes by large steps, or its buttons would move under the pointer when a
    /// press makes an object a little larger.
    pub fn beside_bar(&self, size: Size, tool: f32, areas: &[Rectangle]) -> Point {
        const EDGE: f32 = 8.0;
        const STEP: f32 = 48.0;
        let gap = 12.0 * self.unit;
        let below = |bar: Rectangle| bar.y + bar.height + gap;
        let last = (self.window.width - size.width - EDGE).max(EDGE);
        let usual = (tool - size.width / 2.0).clamp(EDGE, last);
        let rows = if self.bar_on_top {
            [below(self.bar), self.window.height - gap - size.height]
        } else {
            let top = self.under_header + 10.0 * self.unit;
            [self.bar.y - gap - size.height, top]
        };
        let is_free = |corner: &Point| {
            let panel = Rectangle::new(*corner, size);
            let hides_the_photos =
                corner.x != usual && self.shows_pile && panel.intersects(&self.pile());
            !hides_the_photos && !areas.iter().any(|area| panel.intersects(area))
        };
        let steps = (self.window.width / STEP) as u16;
        let along = move |step: u16| {
            let by = f32::from(step) * STEP;
            [usual - by, usual + by].map(|x| x.clamp(EDGE, last))
        };
        let mut corners = rows
            .into_iter()
            .flat_map(|y| (0..=steps).flat_map(along).map(move |x| Point::new(x, y)));
        corners.find(is_free).unwrap_or(Point::new(usual, rows[0]))
    }

    /// The bottom of what can lie above the bar, from the end of the window.
    pub fn above_bar(&self, gap: f32) -> f32 {
        let top = if self.bar_on_top {
            self.window.height
        } else {
            self.bar.y
        };
        self.window.height - top + gap * self.unit
    }

    /// The photos when nobody touches them.
    pub fn pile(&self) -> Rectangle {
        let size = PILE * self.pile_unit;
        Rectangle::new(
            Point::new(
                self.window.width - size.width,
                self.window.height - self.pile_raised - size.height,
            ),
            Size::new(size.width, size.height - UNDER_PILE * self.pile_unit),
        )
    }

    /// The small view of a picture of this shape, in the place of the photos: the
    /// paper, and the picture on it. A thin one keeps its shape on a paper that
    /// can still be pressed.
    pub fn small_view(&self, picture: Size) -> (Rectangle, Rectangle) {
        const MOST: Size = Size::new(200.0, 400.0);
        const SIDE: f32 = 7.0;
        const THINNEST: f32 = 26.0;
        // From the corners of the viewfinder.
        const APART: f32 = 14.0;
        let unit = self.pile_unit;
        let bottom = self.window.height - self.pile_raised - (INSET + APART) * unit;
        let room = Size::new(
            (MOST.width * unit).min(self.window.width * 0.3),
            (MOST.height * unit)
                .max(self.window.height * 0.5)
                .min(bottom - self.header * 1.6),
        );
        let side = SIDE * unit;
        let ratio = ((room.width - 2.0 * side) / picture.width.max(1.0))
            .min((room.height - 2.0 * side) / picture.height.max(1.0))
            .max(f32::MIN_POSITIVE);
        let size = picture * ratio;
        let paper = Size::new(
            (size.width + 2.0 * side).max(THINNEST),
            (size.height + 2.0 * side).max(THINNEST),
        );
        let corner = Point::new(
            self.window.width - (INSET + APART) * unit - paper.width,
            bottom - paper.height,
        );
        let paper = Rectangle::new(corner, paper);
        let middle = Vector::new(size.width / 2.0, size.height / 2.0);
        (paper, Rectangle::new(paper.center() - middle, size))
    }

    /// The corners under the name and the size, when they would go through one of
    /// them.
    pub fn clear_of_the_labels(&self, corners: Rectangle) -> Rectangle {
        const APART: f32 = 5.0;
        // "Photogenic", and "1920 x 1080   100 %".
        let (left, right) = (corners.x, corners.x + corners.width);
        let sides = [(left, 10.0, false), (right, 19.0, true)];
        let is_through = sides.into_iter().any(|(side, letters, is_size)| {
            let label = self.label(letters * self.letter, is_size).expand(APART);
            corners.y < label.y + label.height && (label.x..label.x + label.width).contains(&side)
        });
        if !is_through {
            return corners;
        }
        let top = self.under_header + APART * self.unit;
        let lost = (top - corners.y).max(0.0);
        Rectangle::new(
            Point::new(corners.x, corners.y + lost),
            Size::new(corners.width, (corners.height - lost).max(0.0)),
        )
    }

    /// How far from the left a message goes, so that it leaves the small view in
    /// sight, and how wide it can be. It is in the middle of the window when that
    /// leaves it `enough`.
    pub fn beside_the_small_view(&self, paper: Rectangle, enough: f32) -> (f32, f32) {
        const APART: f32 = 12.0;
        let end = paper.x - APART;
        let in_the_middle = 2.0 * end - self.window.width;
        if in_the_middle >= enough {
            (self.window.width, in_the_middle)
        } else {
            (end, end - APART)
        }
    }

    /// Where the name of the program is written, or the size at the other side.
    pub fn label(&self, width: f32, at_the_right: bool) -> Rectangle {
        let height = 26.0 * self.unit;
        let x = if at_the_right {
            self.window.width - self.header_side - width
        } else {
            self.header_side
        };
        Rectangle::new(
            Point::new(x, self.header - height / 2.0),
            Size::new(width, height),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::tests::with_globals;
    use crate::ui::look::DRAWN_FOR;
    use colony_ui::TextSize;

    #[test]
    fn the_window_of_the_design_has_its_places() {
        with_globals(|| {
            let places = Places::new(DRAWN_FOR, &Look::current(DRAWN_FOR));
            let bar = Rectangle::new(Point::new(300.0, 452.0), BAR);
            assert_eq!(places.bar, bar);
            assert_eq!(places.pile_raised, 0.0);
            assert!(!places.folded && places.shows_size && places.shows_pile);
        });
    }

    #[test]
    fn a_panel_beside_the_bar_leaves_what_it_changes_in_sight() {
        with_globals(|| {
            let places = Places::new(DRAWN_FOR, &Look::current(DRAWN_FOR));
            let size = Size::new(160.0, 58.0);
            let at = |areas: &[Rectangle]| places.beside_bar(size, 486.0, areas);
            let over_the_bar = 452.0 - 12.0 - 58.0;
            assert_eq!(at(&[]), Point::new(406.0, over_the_bar));

            let area =
                |x, y, width, height| Rectangle::new(Point::new(x, y), Size::new(width, height));
            let text = area(395.0, 376.0, 260.0, 48.0);
            assert_eq!(at(&[text]), Point::new(406.0 - 4.0 * 48.0, over_the_bar));
            // The same place while a letter or two are typed.
            let longer = area(395.0, 376.0, 280.0, 48.0);
            assert_eq!(at(&[longer]), at(&[text]));
            // The right end is for the photos: next is the other side.
            let wide = area(100.0, 376.0, 700.0, 48.0);
            let moved = at(&[wide]);
            assert!(moved.y < 150.0 && moved.x == 406.0, "{moved:?}");
            // Everywhere: its usual place.
            assert_eq!(at(&[area(0.0, 0.0, 1160.0, 560.0)]), at(&[]));

            let on_top = places.with_bar_on_top();
            let title = area(400.0, 130.0, 200.0, 60.0);
            let moved = on_top.beside_bar(size, 486.0, &[title]);
            assert!(!Rectangle::new(moved, size).intersects(&title));
        });
    }

    #[test]
    fn a_small_view_is_whole_whatever_the_shape_of_the_picture() {
        with_globals(|| {
            for (width, height) in [(420.0, 700.0), (1160.0, 560.0), (2560.0, 1440.0)] {
                let window = Size::new(width, height);
                let places = Places::new(window, &Look::current(window));
                for picture in [(800, 40_000), (40_000, 300), (2560, 9000), (1, 40_000)] {
                    let picture = Size::new(picture.0 as f32, picture.1 as f32);
                    let (paper, small) = places.small_view(picture);
                    let all = Rectangle::with_size(window);
                    assert!(paper.is_within(&all), "{window:?} {picture:?}");
                    assert!(small.is_within(&paper), "{window:?} {picture:?}");
                    assert!(paper.intersection(&places.bar).is_none(), "{window:?}");
                    assert!(paper.width >= 20.0 && paper.height >= 20.0);
                    let shape = small.width / small.height / (picture.width / picture.height);
                    assert!((shape - 1.0).abs() < 0.01, "{shape}");
                }
            }
        });
    }

    #[test]
    fn the_bar_is_whole_in_every_window_and_nothing_covers_it() {
        with_globals(|| {
            for text in TextSize::ALL {
                colony_ui::set_text_size(text);
                for (width, height) in [
                    (320.0, 240.0),
                    (420.0, 300.0),
                    (420.0, 900.0),
                    (800.0, 600.0),
                    (1160.0, 560.0),
                    (1920.0, 1080.0),
                    (5120.0, 1440.0),
                ] {
                    let window = Size::new(width, height);
                    let places = Places::new(window, &Look::current(window));
                    let all = Rectangle::new(Point::ORIGIN, window);
                    assert!(places.bar.is_within(&all), "{window:?} {:?}", places.bar);
                    if places.shows_pile {
                        let pile = places.pile();
                        assert!(places.bar.intersection(&pile).is_none(), "{window:?}");
                        assert!(pile.y >= 0.0, "{window:?}");
                    }
                }
            }
        });
    }
}
