//! The whole of a picture that is much larger than the window, as one small
//! photo in the corner, with the part that the window shows. A press or a drag
//! on it goes there.

use super::look::Look;
use super::viewfinder::{LINE_OF_PIXELS, around};
use iced::advanced::image::{FilterMethod, Handle, Image, Renderer as _};
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Tree, tree};
use iced::advanced::{Clipboard, Renderer as _, Shell, Widget, mouse, renderer};
use iced::mouse::ScrollDelta;
use iced::{Color, Element, Event, Length, Point, Rectangle, Renderer, Size, Theme, Vector};
use iced::{Shadow, border};

pub struct Overview<Message> {
    pub tiles: Vec<(Rectangle, Handle)>,
    /// The white paper, and the picture on it.
    pub paper: Rectangle,
    pub picture: Rectangle,
    /// The part of the picture that the window shows.
    pub shown: Rectangle,
    pub opacity: f32,
    /// With a place of the picture, from 0 to 1 both ways.
    pub on_look: fn(Point) -> Message,
    /// The wheel turns by so many lines.
    pub on_scroll: fn(Vector) -> Message,
    pub look: Look,
}

/// The hand holds the small photo.
#[derive(Default)]
struct State(bool);

/// The least that the frame around the shown part measures.
const THINNEST: f32 = 6.0;

impl<Message> Overview<Message> {
    fn place(&self, at: Point) -> Point {
        let along = |at: f32, start: f32, length: f32| ((at - start) / length).clamp(0.0, 1.0);
        Point::new(
            along(at.x, self.picture.x, self.picture.width),
            along(at.y, self.picture.y, self.picture.height),
        )
    }
}

impl<Message> Widget<Message, Theme, Renderer> for Overview<Message> {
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
        _layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _viewport: &Rectangle,
    ) {
        let State(is_held) = tree.state.downcast_mut::<State>();
        let over = cursor.position_over(self.paper);
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if let Some(at) = over {
                    *is_held = true;
                    shell.publish((self.on_look)(self.place(at)));
                    shell.capture_event();
                }
            }
            Event::Mouse(mouse::Event::CursorMoved { position }) if *is_held => {
                shell.publish((self.on_look)(self.place(*position)));
                shell.capture_event();
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if *is_held => {
                *is_held = false;
                shell.capture_event();
            }
            Event::Mouse(mouse::Event::WheelScrolled { delta }) if over.is_some() => {
                shell.publish((self.on_scroll)(match *delta {
                    ScrollDelta::Lines { x, y } => Vector::new(x, y),
                    ScrollDelta::Pixels { x, y } => Vector::new(x, y) * (1.0 / LINE_OF_PIXELS),
                }));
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
        let quad = |bounds| renderer::Quad {
            bounds,
            ..renderer::Quad::default()
        };
        renderer.with_layer(bounds, |renderer| {
            renderer.fill_quad(
                renderer::Quad {
                    border: border::rounded(3),
                    shadow: Shadow {
                        color: Color::BLACK.scale_alpha(0.35 * self.opacity),
                        offset: Vector::new(0.0, 3.0),
                        blur_radius: 12.0,
                    },
                    ..quad(self.paper)
                },
                Color::WHITE.scale_alpha(self.opacity),
            );
        });
        renderer.with_layer(self.picture, |renderer| {
            for (place, handle) in &self.tiles {
                let image = Image::new(handle.clone())
                    .filter_method(FilterMethod::Linear)
                    .opacity(self.opacity);
                renderer.draw_image(image, *place, self.picture);
            }
        });
        let grown = |start: f32, length: f32, from: f32, all: f32| {
            let more = (THINNEST - length).max(0.0);
            let start = (start - more / 2.0).clamp(from, from + (all - length - more).max(0.0));
            (start, length + more)
        };
        let (shown, picture) = (self.shown, self.picture);
        let (x, width) = grown(shown.x, shown.width, picture.x, picture.width);
        let (y, height) = grown(shown.y, shown.height, picture.y, picture.height);
        let shown = Rectangle::new(Point::new(x, y), Size::new(width, height));
        renderer.with_layer(bounds, |renderer| {
            let dark = Color::BLACK.scale_alpha(0.42 * self.opacity);
            for area in around(shown, picture) {
                renderer.fill_quad(quad(area), dark);
            }
            for (more, width, colour) in [(3.0, 1.5, Color::WHITE), (2.0, 2.0, self.look.accent)] {
                renderer.fill_quad(
                    renderer::Quad {
                        border: border::rounded(2)
                            .color(colour.scale_alpha(self.opacity))
                            .width(width),
                        ..quad(shown.expand(more))
                    },
                    Color::TRANSPARENT,
                );
            }
        });
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        _layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &Renderer,
    ) -> mouse::Interaction {
        let State(is_held) = tree.state.downcast_ref::<State>();
        if *is_held {
            mouse::Interaction::Grabbing
        } else if cursor.is_over(self.paper) {
            mouse::Interaction::Grab
        } else {
            mouse::Interaction::None
        }
    }
}

impl<'a, Message: 'a> From<Overview<Message>> for Element<'a, Message> {
    fn from(overview: Overview<Message>) -> Self {
        Self::new(overview)
    }
}
