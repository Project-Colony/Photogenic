//! The picture between its four corners, and what the pointer does to it.
//!
//! It draws the tiles that the engine painted, then only what is not in the
//! finished picture: the shade, the handles, the corners. It decides nothing:
//! every move of the pointer goes to the program as it is.

use super::press::{paint, refresh};
use iced::advanced::image::{FilterMethod, Handle, Image, Renderer as _};
use iced::advanced::layout::{self, Layout};
use iced::advanced::mouse::click;
use iced::advanced::widget::{Tree, tree};
use iced::advanced::{Clipboard, Renderer as _, Shell, Widget, renderer};
use iced::keyboard::{self, Modifiers};
use iced::mouse::{self, Interaction, ScrollDelta};
use iced::widget::canvas::{Frame, LineCap, LineJoin, Path, Stroke};
use iced::{Color, Element, Event, Length, Point, Rectangle, Renderer, Size, Theme, Vector};

/// What the pointer did, in the coordinates of the window.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Pointed {
    Moved(Point, Modifiers),
    Pressed(Point, Modifiers),
    PressedTwice(Point, Modifiers),
    Released,
    /// Pressed with the other button.
    Asked(Point),
    /// Dragged with the middle button.
    Panned(Vector),
    /// The wheel, in lines.
    Scrolled(Point, Vector, Modifiers),
}

/// A place that can be caught.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Knob {
    Round(Point),
    /// In the middle of a side of the crop, with the direction of the side.
    Bar(Point, Vector),
    /// Where a band was cut out, with the way that the two halves come apart.
    Apart(Point, Vector),
}

/// The four corners of the design.
#[derive(Debug, Clone, Copy)]
pub struct Corners {
    pub around: Rectangle,
    pub arm: f32,
    pub width: f32,
    /// Top left, top right, bottom left, bottom right.
    pub inks: [Color; 4],
}

impl Corners {
    /// Not around nothing: a region starts without a size.
    fn is_drawn(&self) -> bool {
        self.around.width >= 2.0 && self.around.height >= 2.0
    }

    /// The three points of each corner, the same order as the inks.
    pub fn lines(&self) -> [[Point; 3]; 4] {
        let Rectangle {
            x,
            y,
            width,
            height,
        } = self.around;
        let arm = self.arm.min(width / 2.5).min(height / 2.5).max(0.0);
        [
            (x, y, 1.0, 1.0),
            (x + width, y, -1.0, 1.0),
            (x, y + height, 1.0, -1.0),
            (x + width, y + height, -1.0, -1.0),
        ]
        .map(|(x, y, right, down)| {
            [
                Point::new(x, y + arm * down),
                Point::new(x, y),
                Point::new(x + arm * right, y),
            ]
        })
    }
}

pub struct Viewfinder<'a, Message> {
    pub tiles: Vec<(Rectangle, Handle)>,
    /// Enlarged pixels stay squares, reduced ones are averaged.
    pub enlarged: bool,
    /// The part of the window where the tiles show.
    pub clip: Rectangle,
    /// Everything outside of it is in the dark.
    pub lit: Option<Rectangle>,
    /// How dark, from 0 to 1.
    pub shade: f32,
    /// A thin line around some parts of the picture.
    pub outlines: Vec<Rectangle>,
    /// Lines at the thirds of the lit part.
    pub thirds: bool,
    pub knobs: Vec<Knob>,
    pub corners: Option<Corners>,
    /// The pointer of the keyboard.
    pub cross: Option<Point>,
    /// The caret of the text being typed.
    pub caret: Option<Rectangle>,
    pub accent: Color,
    /// Whether the moves without a button matter.
    pub follows: bool,
    pub interaction: Box<dyn Fn(Point) -> Interaction + 'a>,
    pub on_pointer: fn(Pointed) -> Message,
}

#[derive(Default)]
struct State {
    modifiers: Modifiers,
    /// Where the pointer was last seen.
    at: Point,
    pressed: bool,
    panning: bool,
    /// The moves that are not told yet: every place of a stroke, or else the last
    /// one, and how far the middle button has dragged.
    path: Vec<Point>,
    panned: Vector,
    last_click: Option<click::Click>,
}

impl State {
    /// A mouse can send a thousand moves a second. They are told together, before the
    /// window is drawn or anything else happens.
    fn tell_moves(&mut self, mut tell: impl FnMut(Pointed)) {
        if self.panned != Vector::ZERO {
            tell(Pointed::Panned(std::mem::take(&mut self.panned)));
        }
        for at in self.path.drain(..) {
            tell(Pointed::Moved(at, self.modifiers));
        }
    }
}

/// What a touchpad sends for one line, in pixels: about what a browser counts.
pub const LINE_OF_PIXELS: f32 = 40.0;

const HALO: Color = Color {
    r: 0.0,
    g: 0.0,
    b: 0.0,
    a: 0.35,
};

impl<Message> Widget<Message, Theme, Renderer> for Viewfinder<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(
        &mut self,
        _tree: &mut Tree,
        _renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        layout::atomic(limits, Length::Fill, Length::Fill)
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<State>();
        let is_move = matches!(event, Event::Mouse(mouse::Event::CursorMoved { .. }));
        let mut tell = |pointed| shell.publish((self.on_pointer)(pointed));
        if !is_move {
            state.tell_moves(&mut tell);
        }
        match event {
            // Shift pressed during a drag changes what it draws.
            Event::Keyboard(keyboard::Event::ModifiersChanged(modifiers)) => {
                state.modifiers = *modifiers;
                if state.pressed {
                    tell(Pointed::Moved(state.at, state.modifiers));
                }
            }
            // From the event and not from the cursor: a drag goes on over the
            // bar.
            Event::Mouse(mouse::Event::CursorMoved { position }) => {
                let from = std::mem::replace(&mut state.at, *position);
                if state.panning {
                    state.panned = state.panned + (*position - from);
                } else if state.pressed || (self.follows && cursor.is_over(layout.bounds())) {
                    if !state.pressed {
                        state.path.clear();
                    }
                    state.path.push(*position);
                } else {
                    return;
                }
                shell.request_redraw();
            }
            Event::Mouse(mouse::Event::ButtonPressed(button)) => {
                let Some(at) = cursor.position_over(layout.bounds()) else {
                    return;
                };
                state.at = at;
                match button {
                    mouse::Button::Left => {
                        let click =
                            click::Click::new(at, mouse::Button::Left, state.last_click.take());
                        state.pressed = true;
                        tell(if click.kind() == click::Kind::Double {
                            Pointed::PressedTwice(at, state.modifiers)
                        } else {
                            Pointed::Pressed(at, state.modifiers)
                        });
                        state.last_click = Some(click);
                    }
                    mouse::Button::Middle => state.panning = true,
                    mouse::Button::Right => tell(Pointed::Asked(at)),
                    _ => return,
                }
                shell.capture_event();
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if state.pressed => {
                state.pressed = false;
                tell(Pointed::Released);
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Middle)) => {
                state.panning = false;
            }
            Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                let Some(at) = cursor.position_over(layout.bounds()) else {
                    return;
                };
                let lines = match *delta {
                    ScrollDelta::Lines { x, y } => Vector::new(x, y),
                    ScrollDelta::Pixels { x, y } => Vector::new(x, y) * (1.0 / LINE_OF_PIXELS),
                };
                tell(Pointed::Scrolled(at, lines, state.modifiers));
                shell.capture_event();
            }
            _ => {}
        }
    }

    fn draw(
        &self,
        _tree: &Tree,
        renderer: &mut Renderer,
        _theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        if let Some(clip) = self.clip.intersection(&bounds) {
            renderer.with_layer(clip, |renderer| {
                for (place, handle) in &self.tiles {
                    let image = Image::new(handle.clone())
                        .filter_method(if self.enlarged {
                            FilterMethod::Nearest
                        } else {
                            FilterMethod::Linear
                        })
                        .snap(true);
                    renderer.draw_image(image, *place, clip);
                }
            });
        }
        // A layer of its own: in the same one, images hide everything else.
        renderer.with_layer(bounds, |renderer| {
            if let Some(lit) = self.lit {
                let dark = Color::BLACK.scale_alpha(self.shade);
                for area in around(lit, bounds) {
                    renderer.fill_quad(
                        renderer::Quad {
                            bounds: area,
                            ..renderer::Quad::default()
                        },
                        dark,
                    );
                }
            }
            paint(renderer, bounds, |frame| self.draw_marks(frame));
        });
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &Renderer,
    ) -> Interaction {
        let state = tree.state.downcast_ref::<State>();
        match cursor.position_over(layout.bounds()) {
            Some(_) if state.panning => Interaction::Grabbing,
            Some(at) => (self.interaction)(at),
            None => Interaction::None,
        }
    }
}

impl<Message> Viewfinder<'_, Message> {
    fn draw_marks(&self, frame: &mut Frame) {
        if let Some(area) = self.lit.filter(|_| self.thirds) {
            refresh(frame, area);
            let line = Path::new(|path| {
                for third in [1.0 / 3.0, 2.0 / 3.0] {
                    let (x, y) = (area.x + area.width * third, area.y + area.height * third);
                    path.move_to(Point::new(x, area.y));
                    path.line_to(Point::new(x, area.y + area.height));
                    path.move_to(Point::new(area.x, y));
                    path.line_to(Point::new(area.x + area.width, y));
                }
            });
            frame.stroke(&line, stroke(Color::WHITE.scale_alpha(0.35), 1.0));
        }
        for area in &self.outlines {
            refresh(frame, area.expand(3.0));
            let line = Path::rectangle(area.position(), area.size());
            frame.stroke(&line, stroke(HALO, 3.5));
            frame.stroke(&line, stroke(self.accent, 1.5));
        }
        for knob in &self.knobs {
            match *knob {
                Knob::Round(at) => {
                    frame.fill(&Path::circle(at, 8.5), HALO);
                    frame.fill(&Path::circle(at, 7.5), Color::WHITE);
                    frame.fill(&Path::circle(at, 5.0), self.accent);
                }
                Knob::Bar(at, along) => {
                    refresh(frame, square(at, 18.0));
                    let line = Path::line(at - along * 12.0, at + along * 12.0);
                    frame.stroke(&line, stroke(HALO, 7.0));
                    frame.stroke(&line, stroke(Color::WHITE, 5.0));
                }
                Knob::Apart(at, way) => {
                    frame.fill(&Path::circle(at, 13.0), HALO);
                    frame.fill(&Path::circle(at, 12.0), Color::WHITE);
                    let beside = Vector::new(way.y, way.x);
                    let arrows = Path::new(|path| {
                        for way in [way, way * -1.0] {
                            path.move_to(at + way * 4.2 + beside * 3.6);
                            path.line_to(at + way * 7.6);
                            path.line_to(at + way * 4.2 - beside * 3.6);
                        }
                    });
                    frame.stroke(&arrows, stroke(self.accent, 2.2));
                    let line = Path::line(at - beside * 6.0, at + beside * 6.0);
                    frame.stroke(&line, stroke(self.accent, 1.6));
                }
            }
        }
        if let Some(corners) = self.corners.as_ref().filter(|corners| corners.is_drawn()) {
            for (points, ink) in corners.lines().iter().zip(corners.inks) {
                let middle = Point::new(
                    (points[0].x + points[2].x) / 2.0,
                    (points[0].y + points[2].y) / 2.0,
                );
                refresh(frame, square(middle, corners.arm / 2.0 + 6.0));
                let line = Path::new(|path| {
                    path.move_to(points[0]);
                    path.line_to(points[1]);
                    path.line_to(points[2]);
                });
                // Only seen where the picture has the colour of the corner.
                let halo = if ink.r > 0.5 {
                    Color::BLACK
                } else {
                    Color::WHITE
                };
                let halo = halo.scale_alpha(0.22 * ink.a);
                frame.stroke(&line, sharp(halo, corners.width + 2.0));
                frame.stroke(&line, sharp(ink, corners.width));
            }
        }
        if let Some(at) = self.cross {
            let arms = Path::new(|path| {
                for along in [Vector::new(1.0, 0.0), Vector::new(0.0, 1.0)] {
                    for side in [-1.0, 1.0] {
                        path.move_to(at + along * (4.0 * side));
                        path.line_to(at + along * (18.0 * side));
                    }
                }
            });
            refresh(frame, square(at, 24.0));
            frame.stroke(&arms, stroke(HALO, 5.0));
            frame.stroke(&arms, stroke(Color::WHITE, 2.0));
        }
        if let Some(caret) = self.caret {
            let halo = caret.expand(1.0);
            frame.fill_rectangle(halo.position(), halo.size(), HALO);
            frame.fill_rectangle(caret.position(), caret.size(), Color::WHITE);
        }
    }
}

fn square(middle: Point, half: f32) -> Rectangle {
    Rectangle::new(
        middle - Vector::new(half, half),
        Size::new(half * 2.0, half * 2.0),
    )
}

fn stroke<'a>(color: Color, width: f32) -> Stroke<'a> {
    Stroke::default()
        .with_color(color)
        .with_width(width)
        .with_line_cap(LineCap::Round)
}

fn sharp<'a>(color: Color, width: f32) -> Stroke<'a> {
    Stroke::default()
        .with_color(color)
        .with_width(width)
        .with_line_join(LineJoin::Miter)
}

/// The four areas of `all` around `hole`.
pub(super) fn around(hole: Rectangle, all: Rectangle) -> impl Iterator<Item = Rectangle> {
    let hole = hole.intersection(&all).unwrap_or_default();
    let (right, bottom) = (hole.x + hole.width, hole.y + hole.height);
    [
        (all.x, all.y, all.width, hole.y - all.y),
        (all.x, bottom, all.width, all.y + all.height - bottom),
        (all.x, hole.y, hole.x - all.x, hole.height),
        (right, hole.y, all.x + all.width - right, hole.height),
    ]
    .into_iter()
    .map(|(x, y, width, height)| Rectangle {
        x,
        y,
        width,
        height,
    })
    .filter(|area| area.width > 0.0 && area.height > 0.0)
}

impl<'a, Message: 'a> From<Viewfinder<'a, Message>> for Element<'a, Message> {
    fn from(viewfinder: Viewfinder<'a, Message>) -> Self {
        Self::new(viewfinder)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shade_covers_everything_but_the_hole_once() {
        let all = Rectangle::new(Point::ORIGIN, Size::new(100.0, 50.0));
        let hole = Rectangle::new(Point::new(20.0, 10.0), Size::new(30.0, 15.0));
        let area: f32 = around(hole, all).map(|part| part.area()).sum();
        assert_eq!(area, all.area() - hole.area());
        assert!(around(hole, all).all(|part| part.intersection(&hole).is_none()));
        assert_eq!(around(all, all).count(), 0);
        let away = Rectangle::new(Point::new(500.0, 0.0), Size::new(5.0, 5.0));
        assert_eq!(
            around(away, all).map(|part| part.area()).sum::<f32>(),
            5000.0
        );
    }
}
