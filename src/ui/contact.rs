//! The contact sheet: every photo of an album in rows, by day, slightly turned.
//! It lies in a scrolled area, and only draws what can be seen of it.

use super::look::{Look, mix};
use super::pile::{CARD, name_tag};
use super::press::{paint, refresh};
use super::rows::{Kind, Rows};
use iced::advanced::image::{FilterMethod, Handle, Image, Renderer as _};
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Tree, tree};
use iced::advanced::{Clipboard, Renderer as _, Shell, Widget, mouse, renderer};
use iced::alignment::{Horizontal, Vertical};
use iced::keyboard::{self, Modifiers};
use iced::widget::canvas::{Frame, Path, Stroke, Text};
use iced::{
    Color, Element, Event, Length, Point, Radians, Rectangle, Renderer, Size, Theme, Vector, window,
};
use std::collections::BTreeSet;

/// What to show of a photo.
pub struct Print {
    /// The photo with its frame and `margin` around it.
    pub handle: Handle,
    pub has_dot: bool,
}

/// What a press on a photo is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pick {
    Open,
    /// One more, or one less, among the chosen ones.
    Toggle,
    /// Every photo from the last one that was chosen.
    Until,
    /// With the other button: this one alone, unless it is already chosen.
    Ask,
}

type Named<'a, T> = Box<dyn Fn(usize) -> T + 'a>;

pub struct Contact<'a, Message> {
    pub rows: &'a Rows,
    pub print: Named<'a, Print>,
    /// Around a photo, for its shadow, in points of the design.
    pub margin: f32,
    /// What is said of a photo under the pointer.
    pub name: Named<'a, String>,
    pub month: Named<'a, [String; 2]>,
    pub day: Named<'a, [String; 2]>,
    pub cursor: Option<usize>,
    pub chosen: &'a BTreeSet<usize>,
    /// What a click on a photo does.
    pub open: Named<'a, &'static str>,
    /// It is not one of those that are looked for.
    pub is_left_out: Named<'a, bool>,
    pub on_pick: fn(usize, Pick) -> Message,
    /// A press beside the photos.
    pub on_let_go: Message,
    /// On the ground of the table.
    pub ink: Color,
    pub muted: Color,
    pub look: Look,
}

#[derive(Default)]
struct State {
    modifiers: Modifiers,
    over: Option<usize>,
    /// The pointer is on the round mark that chooses.
    is_on_mark: bool,
    pressed: Option<(usize, Pick)>,
}

/// Turned less than in the pile: these are to be looked at.
const TILTS: [f32; 5] = [1.1, -1.4, 0.8, -0.8, 1.4];
/// The round mark that chooses a photo, from its corner.
const MARK: f32 = 11.0;
const MARK_AT: Vector = Vector::new(20.0, 20.0);
/// How much of a photo shows when others are looked for.
const LEFT_OUT: f32 = 0.22;

impl<Message> Contact<'_, Message> {
    fn mark(&self, photo: usize) -> Point {
        let place = self.rows.place(photo);
        place.position() + MARK_AT * self.rows.unit
    }

    fn over(&self, at: Option<Point>) -> (Option<usize>, bool) {
        let over = at.and_then(|at| self.rows.at(at));
        let is_on_mark = at.zip(over).is_some_and(|(at, photo)| {
            at.distance(self.mark(photo)) <= (MARK + 5.0) * self.rows.unit
        });
        (over, is_on_mark)
    }
}

impl<Message: Clone> Widget<Message, Theme, Renderer> for Contact<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Shrink)
    }

    fn layout(
        &mut self,
        _tree: &mut Tree,
        _renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        layout::Node::new(Size::new(limits.max().width, self.rows.height))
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
        let at = cursor.position_in(layout.bounds());
        match event {
            Event::Keyboard(keyboard::Event::ModifiersChanged(modifiers)) => {
                state.modifiers = *modifiers;
            }
            // Also after the wheel, which moves the photos under the pointer.
            Event::Mouse(mouse::Event::CursorMoved { .. })
            | Event::Window(window::Event::RedrawRequested(_)) => {
                let over = self.over(at);
                if (state.over, state.is_on_mark) != over {
                    (state.over, state.is_on_mark) = over;
                    shell.request_redraw();
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(button)) if at.is_some() => {
                let (over, is_on_mark) = self.over(at);
                let pick = match button {
                    mouse::Button::Left if is_on_mark || state.modifiers.command() => Pick::Toggle,
                    mouse::Button::Left if state.modifiers.shift() => Pick::Until,
                    mouse::Button::Left => Pick::Open,
                    mouse::Button::Right => Pick::Ask,
                    _ => return,
                };
                match over {
                    Some(photo) if pick == Pick::Ask => shell.publish((self.on_pick)(photo, pick)),
                    Some(photo) => state.pressed = Some((photo, pick)),
                    None => shell.publish(self.on_let_go.clone()),
                }
                shell.request_redraw();
                shell.capture_event();
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                if let Some((photo, pick)) = state.pressed.take() {
                    if self.over(at).0 == Some(photo) {
                        shell.publish((self.on_pick)(photo, pick));
                    }
                    shell.request_redraw();
                    shell.capture_event();
                }
            }
            _ => {}
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        _theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_ref::<State>();
        let bounds = layout.bounds();
        let Some(seen) = bounds.intersection(viewport) else {
            return;
        };
        let origin = bounds.position() - Point::ORIGIN;
        // From a place of the sheet to one of the part that is drawn.
        let into = origin - (seen.position() - Point::ORIGIN);
        let (top, bottom) = (seen.y - bounds.y, seen.y - bounds.y + seen.height);
        let unit = self.rows.unit;

        paint(renderer, seen, |frame| {
            frame.translate(into);
            for row in self.rows.between(top, bottom) {
                match row.kind {
                    Kind::Month(month) => self.draw_month(frame, month, row.top),
                    Kind::Photos { day: Some(day), .. } => self.draw_day(frame, day, row.top),
                    Kind::Photos { day: None, .. } => {}
                }
            }
        });
        let photos = self.rows.photos_between(top, bottom);
        renderer.with_layer(seen, |renderer| {
            for photo in photos.clone() {
                let is_over = state.over == Some(photo);
                let is_pressed = state.pressed.is_some_and(|(pressed, _)| pressed == photo);
                let grown = match (is_pressed, is_over) {
                    (true, _) => 0.98,
                    (false, true) => 1.04,
                    _ => 1.0,
                };
                let place = self.rows.place(photo);
                let area = place.expand(self.margin * unit);
                let area = Rectangle::new(
                    area.center() + origin
                        - Vector::new(area.width * grown / 2.0, area.height * grown / 2.0),
                    area.size() * grown,
                );
                let print = (self.print)(photo);
                let opacity = if (self.is_left_out)(photo) {
                    LEFT_OUT
                } else {
                    1.0
                };
                renderer.draw_image(
                    Image::new(print.handle)
                        .filter_method(FilterMethod::Linear)
                        .opacity(opacity)
                        .rotation(Radians(tilt(photo))),
                    area,
                    seen,
                );
            }
        });
        renderer.with_layer(seen, |renderer| {
            paint(renderer, seen, |frame| {
                frame.translate(into);
                // The software renderer forgets the turn of the photos.
                let visible = Rectangle::new(Point::new(0.0, top), seen.size());
                refresh(frame, visible);
                for photo in photos {
                    self.draw_marks(frame, state, photo);
                }
            });
        });
        if let Some(photo) = state.over.filter(|_| state.pressed.is_none()) {
            renderer.with_layer(seen, |renderer| {
                paint(renderer, seen, |frame| {
                    let place = self.rows.place(photo);
                    let above = Point::new(place.center_x(), place.y - 4.0 * unit) + into;
                    let name = (self.name)(photo);
                    name_tag(frame, &self.look, &name, (self.open)(photo), above);
                });
            });
        }
    }

    fn mouse_interaction(
        &self,
        _tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &Renderer,
    ) -> mouse::Interaction {
        match self.over(cursor.position_in(layout.bounds())).0 {
            Some(_) => mouse::Interaction::Pointer,
            None => mouse::Interaction::None,
        }
    }
}

fn tilt(photo: usize) -> f32 {
    TILTS[photo % TILTS.len()].to_radians()
}

impl<Message> Contact<'_, Message> {
    fn draw_month(&self, frame: &mut Frame, month: usize, top: f32) {
        let look = &self.look;
        let [name, detail] = (self.month)(month);
        let line = top + 26.0 * self.rows.unit;
        let size = look.sz(19.0);
        // As wide as a letter of any of the fonts.
        let width = name.chars().count() as f32 * size * 0.62;
        for (content, x, size, font, color) in [
            (name, 0.0, size, look.typo.bold, self.ink),
            (
                detail,
                width + look.px(18.0),
                look.sz(13.0),
                look.typo.regular,
                self.muted,
            ),
        ] {
            frame.fill_text(Text {
                content,
                position: Point::new(x, line),
                color,
                size: size.into(),
                font,
                align_y: Vertical::Center,
                ..Text::default()
            });
        }
    }

    /// The number of the day, and its name under it, beside its first photos.
    fn draw_day(&self, frame: &mut Frame, day: usize, top: f32) {
        let look = &self.look;
        let [number, name] = (self.day)(day);
        let right = self.rows.dates - look.px(16.0);
        let middle = top + CARD.height * self.rows.unit / 2.0;
        for (content, y, size, font, color) in [
            (number, -9.0, 24.0, look.typo.bold, self.ink),
            (name, 14.0, 12.0, look.typo.regular, self.muted),
        ] {
            frame.fill_text(Text {
                content,
                position: Point::new(right, middle + look.px(y)),
                color,
                size: look.sz(size).into(),
                font,
                align_x: Horizontal::Right.into(),
                align_y: Vertical::Center,
                ..Text::default()
            });
        }
    }

    /// The ring of a photo, its round mark, and the dot of unfinished work.
    fn draw_marks(&self, frame: &mut Frame, state: &State, photo: usize) {
        let (look, unit) = (&self.look, self.rows.unit);
        let is_chosen = self.chosen.contains(&photo);
        let is_over = state.over == Some(photo);
        let place = self.rows.place(photo);
        if is_chosen || self.cursor == Some(photo) {
            let color = if is_chosen { look.accent } else { self.ink };
            frame.with_save(|frame| {
                frame.translate(place.center() - Point::ORIGIN);
                frame.rotate(tilt(photo));
                let size = place.size() + Size::new(8.0, 8.0);
                let corner = Point::new(-size.width / 2.0, -size.height / 2.0);
                let ring = Path::rounded_rectangle(corner, size, 6.0.into());
                frame.stroke(&ring, Stroke::default().with_color(color).with_width(3.0));
            });
        }
        if (self.print)(photo).has_dot {
            let corner = place.position() + Vector::new(place.width, 0.0);
            let middle = corner + Vector::new(-3.0, 3.0) * unit;
            frame.fill(&Path::circle(middle, 9.0 * unit), Color::WHITE);
            frame.fill(&Path::circle(middle, 6.5 * unit), look.accent);
        }
        if !(is_over || is_chosen) {
            return;
        }
        let (middle, radius) = (self.mark(photo), MARK * unit);
        let is_on_it = is_over && state.is_on_mark;
        let fill = match (is_chosen, is_on_it) {
            (true, _) => look.accent,
            (false, true) => mix(look.glass, look.accent, 0.5),
            (false, false) => look.glass.scale_alpha(0.75),
        };
        let disc = Path::circle(middle, radius);
        frame.fill(&disc, fill);
        let line = |color| Stroke::default().with_color(color).with_width(2.0 * unit);
        frame.stroke(&disc, line(Color::WHITE));
        if is_chosen || is_on_it {
            let check = Path::new(|path| {
                let at = |x: f32, y: f32| middle + Vector::new(x, y) * unit;
                path.move_to(at(-5.0, 0.0));
                path.line_to(at(-1.5, 4.0));
                path.line_to(at(5.0, -4.0));
            });
            let ink = if is_chosen {
                look.accent_ink
            } else {
                Color::WHITE
            };
            frame.stroke(&check, line(ink));
        }
    }
}

impl<'a, Message: Clone + 'a> From<Contact<'a, Message>> for Element<'a, Message> {
    fn from(contact: Contact<'a, Message>) -> Self {
        Self::new(contact)
    }
}
