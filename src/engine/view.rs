//! Where the picture is in the window, at any zoom.
//!
//! The window counts in logical pixels, the picture in its own. Between the
//! two there is the zoom and the scale of the screen.

use super::geometry::Frame;
use iced::{Point, Rectangle, Size, Vector};

const SMALLEST: f32 = 0.05;
const LARGEST: f32 = 32.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Zoom {
    /// The whole picture, and never larger than it is.
    Fit,
    /// So many physical pixels for one of the picture. 1 is 100 %.
    Fixed(f32),
}

#[derive(Debug, Clone, PartialEq)]
pub struct View {
    window: Size,
    /// Physical pixels in one logical pixel.
    scale_factor: f32,
    /// The part of the picture to show: the crop, or everything.
    area: Frame,
    zoom: Zoom,
    /// The place of the picture in the middle of the window.
    centre: Point,
    /// What lies over the top and the bottom of the window. A picture small
    /// enough goes between the two, or at least under the first.
    margins: (f32, f32),
    /// The size of what lies in the bottom right corner of the window. A
    /// picture that would be under it goes beside it, if it can.
    corner: Size,
    /// The picture changes its size under the hand, which must not lose its
    /// place: the zoom to go back to.
    held: Option<Zoom>,
}

impl View {
    pub fn new(window: Size, scale_factor: f32, area: Frame) -> Self {
        Self {
            window,
            scale_factor,
            area,
            zoom: Zoom::Fit,
            centre: area.to_rectangle().center(),
            margins: (0.0, 0.0),
            corner: Size::ZERO,
            held: None,
        }
    }

    /// Keeps the top left corner of the picture where it is, whatever becomes of
    /// the rest of it, until [`Self::let_go`].
    pub fn hold(&mut self) {
        if self.held.is_none() {
            self.held = Some(self.zoom);
            self.zoom = Zoom::Fixed(self.zoom());
        }
    }

    pub fn let_go(&mut self) {
        if let Some(zoom) = self.held.take() {
            self.zoom = zoom;
            self.keep_in_sight();
        }
    }

    pub fn set_margins(&mut self, top: f32, bottom: f32, corner: Size) {
        if self.held.is_none() {
            self.margins = (top, bottom);
            self.corner = corner;
        }
    }

    /// Shows a picture much taller than the window from its top, as wide as the
    /// window or at its real size: whole, nothing could be read in it. One that is
    /// much wider starts at its left, in the same way.
    pub fn start_readable(&mut self) {
        let fit = |window: f32, area: u32| window * self.scale_factor / area.max(1) as f32;
        let across = fit(self.window.width, self.area.width);
        let down = fit(self.window.height, self.area.height);
        let zoom = across.max(down).min(1.0);
        if zoom > 2.0 * self.zoom() {
            self.zoom = Zoom::Fixed(zoom);
            self.centre = self.area.to_rectangle().position();
            // Under what lies over the top of the window.
            self.centre.y -= self.window.height * self.scale_factor / zoom;
            self.keep_in_sight();
        }
    }

    /// Whether the window shows less than half of the picture, one way or the
    /// other.
    pub fn is_a_small_part(&self) -> bool {
        let shown = self.shown();
        2 * shown.width < self.area.width || 2 * shown.height < self.area.height
    }

    /// Brings a place of the picture to the middle of the window, or as near as
    /// it can be.
    pub fn look_at(&mut self, place: Point) {
        self.centre = place;
        self.keep_in_sight();
    }

    /// Moves by so many windows, down or to the right of a wide picture.
    pub fn turn_pages(&mut self, pages: f32) {
        // Some of the last page stays, to find one's place again.
        const PAGE: f32 = 0.85;
        let ratio = self.scale_factor / self.zoom();
        let (width, height) = (self.window.width * ratio, self.window.height * ratio);
        if self.area.height as f32 > height {
            self.centre.y += height * PAGE * pages;
        } else {
            self.centre.x += width * PAGE * pages;
        }
        self.keep_in_sight();
    }

    pub fn set_window(&mut self, window: Size, scale_factor: f32) {
        self.window = window;
        self.scale_factor = scale_factor;
        self.keep_in_sight();
    }

    /// Shows another part of the picture, after a crop or its undo.
    pub fn set_area(&mut self, area: Frame) {
        if self.area == area {
            return;
        }
        if self.held.is_some() {
            let origin = self.origin();
            self.area = area;
            self.centre =
                Point::ORIGIN + (self.middle() - origin) * (self.scale_factor / self.zoom());
        } else {
            self.area = area;
            self.centre = area.to_rectangle().center();
            self.keep_in_sight();
        }
    }

    pub fn scale_factor(&self) -> f32 {
        self.scale_factor
    }

    pub fn is_fitted(&self) -> bool {
        self.zoom == Zoom::Fit
    }

    /// Physical pixels for one of the picture.
    pub fn zoom(&self) -> f32 {
        match self.zoom {
            Zoom::Fixed(zoom) => zoom,
            Zoom::Fit => {
                let fit = |window: f32, area: u32| window * self.scale_factor / area.max(1) as f32;
                let zoom = fit(self.window.width, self.area.width)
                    .min(fit(self.window.height, self.area.height));
                // A capture of the screen in a window of its size has to be at
                // 1 exactly. A hair less would blur every letter.
                if zoom > 0.999 {
                    1.0
                } else {
                    zoom.max(f32::MIN_POSITIVE)
                }
            }
        }
    }

    /// Goes back to the whole picture, or to one of the fixed sizes.
    pub fn set_zoom(&mut self, zoom: Zoom) {
        self.zoom = zoom;
        self.keep_in_sight();
    }

    /// Zooms by `factor` around `at`, a place of the window that keeps showing
    /// the same place of the picture.
    pub fn zoom_by(&mut self, factor: f32, at: Point) {
        let held = self.to_picture(at);
        let old = self.zoom();
        let mut zoom = (old * factor).clamp(SMALLEST.min(old), LARGEST);
        // Stops at 100 % on the way, where the picture is at its sharpest.
        if (old < 1.0 && zoom > 1.0) || (old > 1.0 && zoom < 1.0) {
            zoom = 1.0;
        }
        self.zoom = Zoom::Fixed(zoom);
        let from_middle = at - self.middle();
        self.centre = held - from_middle * (self.scale_factor / zoom);
        self.keep_in_sight();
    }

    /// Moves the picture by a distance in the window.
    pub fn pan(&mut self, by: Vector) {
        self.centre -= by * (self.scale_factor / self.zoom());
        self.keep_in_sight();
    }

    pub fn to_picture(&self, point: Point) -> Point {
        let origin = self.origin();
        let ratio = self.scale_factor / self.zoom();
        Point::ORIGIN + (point - origin) * ratio
    }

    pub fn to_window(&self, point: Point) -> Point {
        self.origin() + (point - Point::ORIGIN) * (self.zoom() / self.scale_factor)
    }

    pub fn frame_to_window(&self, frame: Frame) -> Rectangle {
        let area = frame.to_rectangle();
        Rectangle::new(
            self.to_window(area.position()),
            area.size() * (self.zoom() / self.scale_factor),
        )
    }

    /// The same on whole physical pixels, for a tile: two that touch in the
    /// picture leave no line between them at any zoom.
    pub fn tile_to_window(&self, frame: Frame) -> Rectangle {
        let place = self.frame_to_window(frame);
        let edge = |value: f32| (value * self.scale_factor).round();
        let (left, top) = (edge(place.x), edge(place.y));
        let right = edge(place.x + place.width);
        let bottom = edge(place.y + place.height);
        // The software renderer of iced cuts a place down to a whole number: a
        // hair more keeps the one that is meant.
        const HAIR: f32 = 0.01;
        Rectangle::new(
            Point::ORIGIN + Vector::new(left + HAIR, top + HAIR) * (1.0 / self.scale_factor),
            Size::new(right - left, bottom - top) * (1.0 / self.scale_factor),
        )
    }

    /// A distance in the window, as pixels of the picture.
    pub fn distance_in_picture(&self, distance: f32) -> f32 {
        distance * self.scale_factor / self.zoom()
    }

    /// The part of the picture that the window shows, for `Canvas::update`.
    pub fn shown(&self) -> Frame {
        // The corner of the window, wherever the middle was put.
        let window = Rectangle::new(
            self.to_picture(Point::ORIGIN),
            self.window * (self.scale_factor / self.zoom()),
        );
        Frame::covering(window, self.area)
    }

    fn middle(&self) -> Point {
        let (top, bottom) = self.margins;
        let ratio = self.zoom() / self.scale_factor;
        let width = self.area.width as f32 * ratio;
        let height = self.area.height as f32 * ratio;
        let y = if height <= self.window.height - top - bottom {
            (self.window.height + top - bottom) / 2.0
        } else if height <= self.window.height - top {
            top + height / 2.0
        } else {
            self.window.height / 2.0
        };
        let beside = self.window.width - self.corner.width;
        let is_under = (self.window.width + width) / 2.0 > beside
            && y + height / 2.0 > self.window.height - self.corner.height;
        let x = if is_under && width <= beside {
            beside - width / 2.0
        } else {
            self.window.width / 2.0
        };
        Point::new(x, y)
    }

    /// Where the corner of the whole picture is in the window. On a whole
    /// physical pixel, so that a picture at 100 % is drawn pixel for pixel.
    fn origin(&self) -> Point {
        let ratio = self.zoom() / self.scale_factor;
        let origin = self.middle() - (self.centre - Point::ORIGIN) * ratio;
        let snap = |value: f32| (value * self.scale_factor).round() / self.scale_factor;
        Point::new(snap(origin.x), snap(origin.y))
    }

    /// Leaves no empty space on one side while the other side is cut, and
    /// centres what fits.
    fn keep_in_sight(&mut self) {
        if self.held.is_some() {
            return;
        }
        let ratio = self.scale_factor / self.zoom();
        let along = |centre: f32, window: f32, start: u32, length: u32, margins: (f32, f32)| {
            let half = window * ratio / 2.0;
            let (start, end) = (start as f32, (start + length) as f32);
            if half * 2.0 >= length as f32 {
                (start + end) / 2.0
            } else {
                centre.clamp(
                    start + half - margins.0 * ratio,
                    end - half + margins.1 * ratio,
                )
            }
        };
        self.centre = Point::new(
            along(
                self.centre.x,
                self.window.width,
                self.area.x,
                self.area.width,
                (0.0, 0.0),
            ),
            along(
                self.centre.y,
                self.window.height,
                self.area.y,
                self.area.height,
                // Both ends can come out from under what lies there.
                self.margins,
            ),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: Point, b: Point) -> bool {
        a.distance(b) < 0.02
    }

    /// The usual case: the capture of a screen, in a window that covers it.
    #[test]
    fn a_capture_of_the_screen_is_drawn_pixel_for_pixel() {
        for (scale, logical) in [
            (1.0, Size::new(2560.0, 1440.0)),
            (1.25, Size::new(2048.0, 1152.0)),
            // The compositor rounds: 2560 / 1.6666 is not whole.
            (1.666_666_6, Size::new(1536.0, 864.0)),
        ] {
            let view = View::new(logical, scale, Frame::new(0, 0, 2560, 1440));
            assert_eq!(view.zoom(), 1.0, "at {scale}");
            assert_eq!(view.to_window(Point::ORIGIN), Point::ORIGIN);
            assert_eq!(view.shown(), Frame::new(0, 0, 2560, 1440));
        }
    }

    #[test]
    fn a_small_picture_is_in_the_middle_and_not_enlarged() {
        let view = View::new(Size::new(1000.0, 800.0), 2.0, Frame::new(0, 0, 301, 200));
        assert_eq!(view.zoom(), 1.0);
        let corner = view.to_window(Point::ORIGIN);
        assert!(close(corner, Point::new(425.0, 350.0)), "{corner:?}");
        assert_eq!(corner.x * 2.0 % 1.0, 0.0, "on a physical pixel");
    }

    #[test]
    fn a_large_picture_fits_whole() {
        let view = View::new(Size::new(1000.0, 500.0), 1.0, Frame::new(0, 0, 4000, 4000));
        assert_eq!(view.zoom(), 0.125);
        assert_eq!(
            view.frame_to_window(Frame::new(0, 0, 4000, 4000)),
            Rectangle::new(Point::new(250.0, 0.0), Size::new(500.0, 500.0))
        );
    }

    #[test]
    fn both_ways_agree_at_any_zoom_scale_and_crop() {
        for scale in [1.0, 1.25, 1.5, 2.0] {
            for area in [Frame::new(0, 0, 3000, 2000), Frame::new(333, 517, 801, 640)] {
                let mut view = View::new(Size::new(1300.0, 700.0), scale, area);
                for (factor, at) in [
                    (1.0, (650.0, 350.0)),
                    (1.7, (900.0, 200.0)),
                    (5.0, (3.0, 3.0)),
                ] {
                    view.zoom_by(factor, Point::new(at.0, at.1));
                    let point = Point::new(612.0, 345.0);
                    assert!(close(view.to_picture(view.to_window(point)), point));
                }
            }
        }
    }

    #[test]
    fn zooming_holds_the_place_under_the_pointer() {
        let mut view = View::new(Size::new(1000.0, 1000.0), 1.0, Frame::new(0, 0, 1000, 1000));
        let pointer = Point::new(700.0, 200.0);
        let held = view.to_picture(pointer);
        for _ in 0..10 {
            view.zoom_by(1.2, pointer);
            // Half a pixel of the window at most, from the snapping.
            assert!(view.to_picture(pointer).distance(held) <= 0.75);
        }
        assert!(!view.is_fitted());
        view.set_zoom(Zoom::Fit);
        assert_eq!(view.zoom(), 1.0);
    }

    #[test]
    fn zooming_stops_at_100_percent_on_the_way_and_has_limits() {
        let mut view = View::new(Size::new(500.0, 500.0), 1.0, Frame::new(0, 0, 1000, 1000));
        let middle = Point::new(250.0, 250.0);
        view.zoom_by(3.0, middle);
        assert_eq!(view.zoom(), 1.0);
        view.zoom_by(3.0, middle);
        view.zoom_by(0.1, middle);
        assert_eq!(view.zoom(), 1.0);
        view.zoom_by(1e6, middle);
        view.zoom_by(1e6, middle);
        assert_eq!(view.zoom(), LARGEST);
    }

    #[test]
    fn the_picture_never_leaves_the_window() {
        let mut view = View::new(Size::new(500.0, 500.0), 1.0, Frame::new(0, 0, 1000, 300));
        view.set_zoom(Zoom::Fixed(1.0));
        view.pan(Vector::new(9999.0, 9999.0));
        assert_eq!(view.to_window(Point::ORIGIN), Point::new(0.0, 100.0));
        view.pan(Vector::new(-9999.0, 0.0));
        assert_eq!(view.to_window(Point::new(1000.0, 0.0)).x, 500.0);
        assert_eq!(view.shown(), Frame::new(500, 0, 500, 300));
    }

    #[test]
    fn tiles_that_touch_leave_no_space() {
        let mut view = View::new(Size::new(1300.0, 700.0), 1.5, Frame::new(0, 0, 3000, 2000));
        for _ in 0..12 {
            view.zoom_by(1.13, Point::new(700.0, 200.0));
            let left = view.tile_to_window(Frame::new(256, 0, 256, 256));
            let right = view.tile_to_window(Frame::new(512, 0, 256, 256));
            assert!((left.x + left.width - right.x).abs() < 1e-3);
        }
    }

    #[test]
    fn a_small_picture_goes_between_the_margins_and_a_large_one_ignores_them() {
        let window = Size::new(1000.0, 600.0);
        let mut view = View::new(window, 1.0, Frame::new(0, 0, 400, 300));
        view.set_margins(100.0, 150.0, Size::ZERO);
        assert_eq!(view.to_window(Point::ORIGIN), Point::new(300.0, 125.0));
        assert_eq!(view.shown(), Frame::new(0, 0, 400, 300));

        // No room above the lower margin, but the upper one stays free.
        let mut view = View::new(window, 1.0, Frame::new(0, 0, 400, 480));
        view.set_margins(100.0, 150.0, Size::ZERO);
        assert_eq!(view.to_window(Point::ORIGIN), Point::new(300.0, 100.0));

        let mut view = View::new(window, 1.0, Frame::new(0, 0, 1000, 600));
        view.set_margins(100.0, 150.0, Size::ZERO);
        assert_eq!(view.to_window(Point::ORIGIN), Point::ORIGIN);
    }

    #[test]
    fn a_picture_goes_beside_the_corner_only_when_it_has_to_and_can() {
        let window = Size::new(1000.0, 600.0);
        let left = |width, height| {
            let mut view = View::new(window, 1.0, Frame::new(0, 0, width, height));
            view.set_margins(0.0, 0.0, Size::new(250.0, 200.0));
            view.to_window(Point::ORIGIN).x
        };
        assert_eq!(left(400, 300), 300.0, "it is not under the corner");
        assert_eq!(left(600, 100), 200.0, "it is above the corner");
        assert_eq!(left(600, 500), 150.0);
        assert_eq!(left(900, 500), 50.0, "there is no room beside");
    }

    #[test]
    fn a_tall_picture_starts_at_its_top_and_can_be_read() {
        let window = Size::new(1000.0, 500.0);
        let mut view = View::new(window, 1.0, Frame::new(0, 0, 800, 9000));
        view.set_margins(60.0, 90.0, Size::ZERO);
        view.start_readable();
        assert_eq!(view.zoom(), 1.0);
        assert_eq!(view.to_window(Point::ORIGIN), Point::new(100.0, 60.0));
        assert!(view.is_a_small_part());
        // To the last row, which stops above the bar.
        view.turn_pages(1.0);
        assert_eq!(view.to_window(Point::ORIGIN).y, 60.0 - 425.0);
        view.turn_pages(100.0);
        assert_eq!(view.to_window(Point::new(0.0, 9000.0)).y, 410.0);
        view.look_at(Point::new(0.0, 4500.0));
        assert_eq!(view.to_window(Point::new(0.0, 4500.0)).y, 250.0);

        // A wide one is as high as the window, from its left.
        let mut view = View::new(window, 1.0, Frame::new(0, 0, 9000, 1000));
        view.start_readable();
        assert_eq!(view.zoom(), 0.5);
        assert_eq!(view.to_window(Point::ORIGIN), Point::ORIGIN);
        view.turn_pages(1.0);
        assert_eq!(view.to_window(Point::ORIGIN).x, -850.0);

        let mut view = View::new(window, 1.0, Frame::new(0, 0, 1200, 900));
        view.start_readable();
        assert!(!view.is_a_small_part());
        assert!(view.is_fitted(), "it can be read whole");
    }

    /// A band closes under the hand: what is before it stays in its place, and
    /// the zoom comes back after it.
    #[test]
    fn a_held_picture_keeps_its_corner_while_its_size_changes() {
        for zoom in [Zoom::Fit, Zoom::Fixed(0.8)] {
            let window = Size::new(1000.0, 600.0);
            let mut view = View::new(window, 1.25, Frame::new(0, 0, 1700, 1500));
            view.set_margins(60.0, 100.0, Size::new(200.0, 200.0));
            view.set_zoom(zoom);
            let place = Point::new(300.0, 420.0);
            let before = (view.to_window(place), view.zoom());
            view.hold();
            for height in [1400, 900, 300, 1100] {
                view.set_area(Frame::new(0, 0, 1700, height));
                view.set_margins(0.0, 0.0, Size::ZERO);
                assert!(close(view.to_window(place), before.0), "{height}");
                assert_eq!(view.zoom(), before.1);
            }
            view.let_go();
            view.set_area(Frame::new(0, 0, 1700, 1500));
            assert_eq!(view.zoom(), before.1);
        }
    }

    #[test]
    fn a_window_without_a_size_is_not_an_error() {
        let mut view = View::new(Size::ZERO, 1.0, Frame::new(0, 0, 100, 100));
        view.zoom_by(2.0, Point::ORIGIN);
        view.pan(Vector::new(5.0, 5.0));
        view.set_window(Size::new(100.0, 100.0), 1.0);
        view.set_zoom(Zoom::Fit);
        assert_eq!(view.zoom(), 1.0);
    }
}
