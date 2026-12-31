//! What the window hears, whatever has the pointer or the keyboard.
//!
//! The subscriptions of iced could tell the same, but each has a queue of 100
//! events, and every move of the mouse goes through it. A mouse that sends a
//! thousand a second fills the queue as soon as the window is late by a tenth of a
//! second: what comes next is lost, Escape like the rest, and iced writes a line
//! for each. A widget gets every event.

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Operation, Tree, tree};
use iced::advanced::{Clipboard, Shell, Widget, mouse, overlay, renderer};
use iced::event::Status;
use iced::time::Instant;
use iced::{Element, Event, Length, Rectangle, Renderer, Size, Theme, Vector, window};

/// Around everything that the window shows.
pub struct Ear<'a, Message> {
    pub content: Element<'a, Message>,
    /// The window around it.
    pub id: window::Id,
    /// What an event of the window means, and whether a control has taken it.
    pub hears: fn(&Event, Status, window::Id) -> Option<Message>,
    /// Told before each picture, as long as something moves.
    pub on_frame: Option<fn(window::Id, Instant) -> Message>,
}

#[derive(Default)]
struct State {
    /// The first picture of the window, and the last one that was told. iced asks
    /// for the same one again after each message.
    first: Option<Instant>,
    told: Option<Instant>,
}

impl<Message> Widget<Message, Theme, Renderer> for Ear<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn size_hint(&self) -> Size<Length> {
        self.content.as_widget().size_hint()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let content = self.content.as_widget_mut();
        content.layout(&mut tree.children[0], renderer, limits)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        let content = self.content.as_widget_mut();
        content.operate(&mut tree.children[0], layout, renderer, operation);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        self.content.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
        if let Some(message) = (self.hears)(event, shell.event_status(), self.id) {
            shell.publish(message);
        }
        let Event::Window(window::Event::RedrawRequested(now)) = event else {
            return;
        };
        let state = tree.state.downcast_mut::<State>();
        let first = *state.first.get_or_insert(*now);
        let Some(on_frame) = self.on_frame else {
            return;
        };
        shell.request_redraw();
        // The first picture is only on the screen once the second is asked for, and
        // what lies over the window must not leave before that.
        if first != *now && state.told.replace(*now) != Some(*now) {
            shell.publish(on_frame(self.id, *now));
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        let content = self.content.as_widget();
        content.mouse_interaction(&tree.children[0], layout, cursor, viewport, renderer)
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let content = self.content.as_widget();
        content.draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        self.content.as_widget_mut().overlay(
            &mut tree.children[0],
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}

impl<'a, Message: 'a> From<Ear<'a, Message>> for Element<'a, Message> {
    fn from(ear: Ear<'a, Message>) -> Self {
        Self::new(ear)
    }
}
