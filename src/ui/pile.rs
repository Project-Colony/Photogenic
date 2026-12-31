//! The last captures, lying in the corner of the window like photos. They
//! spread in a row under a pointer that rests on them or under the keyboard,
//! and a click opens one.

use super::focus::Focus;
use super::look::Look;
use super::press::{paint, refresh};
use super::viewfinder::Pointed;
use colony_ui::effects_enabled;
use iced::advanced::image::{FilterMethod, Handle, Image, Renderer as _};
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Operation, Tree, tree};
use iced::advanced::{Clipboard, Renderer as _, Shell, Widget, mouse, renderer};
use iced::animation::Animation;
use iced::keyboard::{self, Key, Modifiers, key::Named};
use iced::time::{Duration, Instant};
use iced::widget::canvas::{Frame, LineDash, Path, Stroke, Text};
use iced::{
    Color, Element, Event, Font, Length, Point, Radians, Rectangle, Renderer, Size, Theme, Vector,
    window,
};
use std::path::PathBuf;

/// The size of a photo in the design, its white border included.
pub const CARD: Size = Size::new(168.0, 128.0);

#[derive(Debug, Clone)]
pub struct Card<Message> {
    /// The whole photo, with its border, its caption, and `margin` around it.
    pub handle: Handle,
    pub margin: f32,
    /// What is written beside it under the pointer, and what a click does.
    pub name: String,
    pub open: String,
    pub on_press: Message,
    /// The key P, or a drag out of the row: it stays on the screen, with its
    /// middle there. `None` for what cannot.
    pub on_keep: Option<fn(PathBuf, Option<Point>) -> Message>,
    pub path: PathBuf,
    /// Work that waits to be finished.
    pub has_dot: bool,
}

pub struct Pile<Message> {
    /// The newest first.
    pub cards: Vec<Card<Message>>,
    /// Pixels of the window for one of the design.
    pub unit: f32,
    /// How far the pile is above its place, when the bar is under it.
    pub raised: f32,
    /// From the bottom of the window to the middle of the row, in the design.
    pub row: f32,
    /// Whether the pointer spreads the photos.
    pub spreads: bool,
    /// What a drag that starts on a photo does: it goes to what is below.
    pub on_drag: Option<fn(Pointed) -> Message>,
    pub opacity: f32,
    /// From 0 to 1: the newest photo is falling on the others.
    pub landing: f32,
    /// What is there without photos.
    pub empty: Option<Outline>,
    /// The keys are for the photos, and not for a text that is typed.
    pub hears_keys: bool,
    pub look: Look,
}

/// The place of the first photo.
#[derive(Debug, Clone, Copy)]
pub struct Outline {
    pub color: Color,
    pub words: &'static str,
    pub font: Font,
}

struct State {
    stops: Vec<Focus>,
    spread: Animation<bool>,
    /// Since when the pointer rests on the photos.
    resting: Option<Instant>,
    /// Which photo, and where.
    pressed: Option<(usize, Point)>,
    /// The press became a drag, which is not for the photos.
    dragging: bool,
    /// The photo that the hand takes out of the row, and where the hand is.
    carried: Option<(usize, Point)>,
    modifiers: Modifiers,
    over: Option<usize>,
    now: Option<Instant>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            stops: Vec::new(),
            spread: Animation::new(false)
                .duration(Duration::from_millis(220))
                .easing(iced::animation::Easing::EaseOutCubic),
            resting: None,
            pressed: None,
            dragging: false,
            carried: None,
            modifiers: Modifiers::default(),
            over: None,
            now: None,
        }
    }
}

/// How long the pointer has to stay: one that only passes, or that comes to
/// draw, does not need the photos.
const REST: Duration = Duration::from_millis(300);
/// How far a press goes before it is a drag.
const DRAG: f32 = 6.0;

impl State {
    /// Spreads the photos or gathers them, from where the pointer is.
    fn follow<Message>(&mut self, is_near: bool, now: Instant, shell: &mut Shell<'_, Message>) {
        let is_free = self.pressed.is_none() && !self.dragging;
        let has_rested = if self.carried.is_some() || self.pressed.is_some() && self.spread.value()
        {
            // The row waits for the hand that has one of its photos.
            true
        } else if is_near && is_free {
            let ready = *self.resting.get_or_insert(now) + REST;
            if now < ready {
                shell.request_redraw_at(ready);
            }
            now >= ready || self.spread.value()
        } else {
            self.resting = None;
            false
        };
        let is_focused = self.stops.iter().any(|stop| stop.shows_ring());
        self.set_spread(is_focused || has_rested, shell);
    }

    fn spread_now(&self) -> f32 {
        match self.now {
            Some(now) if effects_enabled() => self.spread.interpolate(0.0, 1.0, now),
            _ => f32::from(u8::from(self.spread.value())),
        }
    }

    fn set_spread<Message>(&mut self, spread: bool, shell: &mut Shell<'_, Message>) {
        if self.spread.value() != spread {
            self.spread.go_mut(spread, Instant::now());
            shell.request_redraw();
        }
    }
}

/// Where the middle of a photo is, and how it is turned.
#[derive(Debug, Clone, Copy)]
struct Placed {
    middle: Point,
    turned: f32,
}

impl Placed {
    fn holds(&self, point: Point, unit: f32) -> bool {
        let away = point - self.middle;
        let (sin, cos) = (-self.turned).sin_cos();
        let x = away.x * cos - away.y * sin;
        let y = away.x * sin + away.y * cos;
        x.abs() <= CARD.width * unit / 2.0 && y.abs() <= CARD.height * unit / 2.0
    }
}

/// The two photos of the design, from the corner of the window. Those under
/// them wait behind the second one.
const LYING: [(f32, f32, f32); 2] = [(-135.2, -131.6, 6.0), (-160.7, -173.6, -5.0)];

impl<Message> Pile<Message> {
    fn place(&self, index: usize, spread: f32, window: Rectangle) -> Placed {
        let (x, y, turned) = LYING[index.min(LYING.len() - 1)];
        let unit = self.unit;
        // In a row above the bar, the newest at the right.
        let last = self.cards.len().saturating_sub(1).max(1) as f32;
        let room = window.width / unit - CARD.width - 60.0;
        let step = (room / last).min(CARD.width + 6.0);
        let row_x = -CARD.width / 2.0 - 30.0 - step * index as f32;
        let row_turned = [2.0, -2.5, 1.5, -1.5, 2.5][index % 5];
        let mix = |a: f32, b: f32| a + (b - a) * spread;
        let landing = if index == 0 { 1.0 - self.landing } else { 0.0 };
        Placed {
            middle: Point::new(
                window.x + window.width + mix(x, row_x) * unit,
                window.y + window.height + mix(y, -self.row) * unit
                    - self.raised * (1.0 - spread)
                    - landing * 90.0 * unit,
            ),
            turned: (mix(turned, row_turned) - landing * 14.0).to_radians(),
        }
    }

    fn at(&self, point: Point, spread: f32, window: Rectangle) -> Option<usize> {
        let reachable = if spread > 0.5 {
            self.cards.len()
        } else {
            self.cards.len().min(LYING.len())
        };
        (0..reachable).find(|index| self.place(*index, spread, window).holds(point, self.unit))
    }

    /// Keeps the photos spread between two of them, and on the way from the
    /// corner to the row.
    fn is_near(&self, point: Point, spread: f32, window: Rectangle) -> bool {
        if self.at(point, spread, window).is_some() {
            return true;
        }
        if spread < 0.5 || self.cards.is_empty() {
            return false;
        }
        let first = self.place(0, 1.0, window).middle;
        let last = self.place(self.cards.len() - 1, 1.0, window).middle;
        let half = CARD * self.unit * 0.5;
        let left = last.x - half.width - 6.0;
        let top = first.y - half.height - 6.0;
        let in_row = point.x >= left && point.y >= top && point.y <= first.y + half.height + 6.0;
        // Where the photos lay before they spread, and the way from there.
        let lying = self.place(LYING.len() - 1, 0.0, window).middle;
        let lying = lying - half_of(CARD * self.unit * 1.1);
        in_row || (point.x >= lying.x && point.y >= top.min(lying.y))
    }
}

impl<Message: Clone> Widget<Message, Theme, Renderer> for Pile<Message> {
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

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        _renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        let state = tree.state.downcast_mut::<State>();
        state.stops.resize(self.cards.len(), Focus::default());
        for stop in &mut state.stops {
            operation.focusable(None, layout.bounds(), stop);
        }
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
        let bounds = layout.bounds();
        let spread = f32::from(u8::from(state.spread.value()));
        let at = cursor.position_over(bounds);
        let over = at.and_then(|at| self.at(at, spread, bounds));
        let is_near = self.spreads && at.is_some_and(|at| self.is_near(at, spread, bounds));
        let focused = state.stops.iter().position(|stop| stop.shows_ring());
        match event {
            Event::Window(window::Event::RedrawRequested(now)) => {
                state.now = Some(*now);
                state.follow(is_near, *now, shell);
                if effects_enabled() && state.spread.is_animating(*now) {
                    shell.request_redraw();
                }
            }
            Event::Keyboard(keyboard::Event::ModifiersChanged(modifiers)) => {
                state.modifiers = *modifiers;
            }
            Event::Mouse(mouse::Event::CursorMoved { position }) => {
                let far = |(_, from): &mut (usize, Point)| from.distance(*position) > DRAG;
                if spread > 0.5
                    && let Some((photo, _)) = state.pressed.take_if(far)
                {
                    let can = self
                        .cards
                        .get(photo)
                        .is_some_and(|card| card.on_keep.is_some());
                    state.carried = can.then_some((photo, *position));
                }
                if let Some((_, place)) = &mut state.carried {
                    *place = *position;
                    shell.request_redraw();
                } else if let Some(on_drag) = self.on_drag {
                    if let Some((_, from)) = state.pressed.take_if(far) {
                        state.dragging = true;
                        shell.publish(on_drag(Pointed::Pressed(from, state.modifiers)));
                    }
                    if state.dragging {
                        shell.publish(on_drag(Pointed::Moved(*position, state.modifiers)));
                    }
                }
                state.follow(is_near, Instant::now(), shell);
                if state.over != over {
                    state.over = over;
                    shell.request_redraw();
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                state.stops.fill(Focus::default());
                state.pressed = over.zip(at);
                if over.is_some() {
                    shell.capture_event();
                    shell.request_redraw();
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                if let Some((photo, _)) = state.carried.take() {
                    // Back in the row, it is where it was.
                    let position = cursor.position();
                    let is_out = !position.is_some_and(|at| self.is_near(at, spread, bounds));
                    if let Some(card) = self.cards.get(photo).filter(|_| is_out)
                        && let Some(on_keep) = card.on_keep
                    {
                        shell.publish(on_keep(card.path.clone(), position));
                    }
                    shell.request_redraw();
                    shell.capture_event();
                }
                if std::mem::take(&mut state.dragging) {
                    if let Some(on_drag) = self.on_drag {
                        shell.publish(on_drag(Pointed::Released));
                    }
                    shell.capture_event();
                }
                if let Some((pressed, _)) = state.pressed.take() {
                    if over == Some(pressed) {
                        shell.publish(self.cards[pressed].on_press.clone());
                    }
                    shell.capture_event();
                    shell.request_redraw();
                }
            }
            Event::Keyboard(keyboard::Event::KeyPressed {
                key: Key::Named(Named::Enter | Named::Space),
                repeat: false,
                ..
            }) => {
                if let Some(card) = focused.and_then(|index| self.cards.get(index)) {
                    shell.publish(card.on_press.clone());
                    shell.capture_event();
                }
            }
            Event::Keyboard(keyboard::Event::KeyPressed {
                key: Key::Character(letter),
                modifiers,
                repeat: false,
                ..
            }) if self.hears_keys && modifiers.is_empty() && letter.eq_ignore_ascii_case("p") => {
                let photo = focused.or(state.over.filter(|_| at.is_some()));
                if let Some(card) = photo.and_then(|index| self.cards.get(index))
                    && let Some(on_keep) = card.on_keep
                {
                    shell.publish(on_keep(card.path.clone(), None));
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
        _viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_ref::<State>();
        let bounds = layout.bounds();
        let spread = state.spread_now();
        let unit = self.unit;

        if let (Some(outline), true) = (self.empty, self.cards.is_empty()) {
            let placed = self.place(0, 0.0, bounds);
            paint(renderer, bounds, |frame| {
                frame.translate(placed.middle - bounds.position());
                frame.rotate(placed.turned);
                let half = CARD * unit * 0.5;
                let corner = Point::new(-half.width, -half.height);
                let line = Stroke {
                    line_dash: LineDash {
                        segments: &[7.0, 6.0],
                        offset: 0,
                    },
                    ..Stroke::default().with_color(outline.color).with_width(1.5)
                };
                let edge = Path::rounded_rectangle(corner, CARD * unit, (3.0 * unit).into());
                frame.stroke(&edge, line);
                let inside = Path::rectangle(
                    corner + Vector::new(9.0, 9.0) * unit,
                    Size::new(150.0, 90.0) * unit,
                );
                frame.stroke(&inside, line);
                frame.fill_text(Text {
                    content: outline.words.to_string(),
                    position: Point::new(0.0, -10.0 * unit),
                    max_width: 136.0 * unit,
                    color: outline.color,
                    size: (12.0 * unit).into(),
                    font: outline.font,
                    align_x: iced::alignment::Horizontal::Center.into(),
                    align_y: iced::alignment::Vertical::Center,
                    ..Text::default()
                });
            });
            return;
        }

        let focused = state.stops.iter().position(|stop| stop.shows_ring());
        // The newest one last, above the others, but for the one that is carried.
        let mut order: Vec<_> = (0..self.cards.len()).rev().collect();
        order.sort_by_key(|index| state.carried.is_some_and(|(photo, _)| photo == *index));
        for index in order {
            let card = &self.cards[index];
            let shown = if index < LYING.len() { 1.0 } else { spread };
            if shown <= 0.0 {
                continue;
            }
            let carried = state.carried.filter(|(photo, _)| *photo == index);
            let placed = match carried {
                Some((_, at)) => Placed {
                    middle: at,
                    turned: 0.0,
                },
                None => self.place(index, spread, bounds),
            };
            let is_over = state.over == Some(index) || focused == Some(index);
            let is_pressed = state.pressed.is_some_and(|(pressed, _)| pressed == index);
            let grown = match (is_pressed, is_over) {
                (true, _) => 0.98,
                (false, true) => 1.05,
                _ => 1.0,
            };
            let size = Size::new(
                CARD.width + 2.0 * card.margin,
                CARD.height + 2.0 * card.margin,
            ) * (unit * grown);
            let area = Rectangle::new(
                placed.middle - Vector::new(size.width / 2.0, size.height / 2.0),
                size,
            );
            let opacity = self.opacity * shown * if index == 0 { self.landing } else { 1.0 };
            // Each photo has its layer, or the ring would be over the photos
            // that hide it.
            renderer.with_layer(bounds, |renderer| {
                paint(renderer, bounds, |frame| {
                    let corner = area.position() - (bounds.position() - Point::ORIGIN);
                    refresh(
                        frame,
                        Rectangle::new(corner, area.size()).expand(18.0 * unit),
                    );
                });
                renderer.draw_image(
                    Image::new(card.handle.clone())
                        .filter_method(FilterMethod::Linear)
                        .rotation(Radians(placed.turned))
                        .opacity(opacity),
                    area,
                    bounds,
                );
            });
            if card.has_dot {
                renderer.with_layer(bounds, |renderer| {
                    paint(renderer, bounds, |frame| {
                        frame.translate(placed.middle - bounds.position());
                        frame.rotate(placed.turned);
                        let corner = Point::new(
                            CARD.width * unit * grown / 2.0 - 4.0 * unit,
                            -CARD.height * unit * grown / 2.0 + 4.0 * unit,
                        );
                        let white = Color::WHITE.scale_alpha(opacity);
                        frame.fill(&Path::circle(corner, 9.0 * unit), white);
                        let ink = self.look.accent.scale_alpha(opacity);
                        frame.fill(&Path::circle(corner, 6.5 * unit), ink);
                    });
                });
            }
            if focused == Some(index) {
                renderer.with_layer(bounds, |renderer| {
                    paint(renderer, bounds, |frame| {
                        frame.translate(placed.middle - bounds.position());
                        frame.rotate(placed.turned);
                        let size = CARD * (unit * grown);
                        let ring = Path::rounded_rectangle(
                            Point::new(-size.width / 2.0 - 4.0, -size.height / 2.0 - 4.0),
                            Size::new(size.width + 8.0, size.height + 8.0),
                            6.0.into(),
                        );
                        let line = Stroke::default()
                            .with_color(self.look.accent)
                            .with_width(3.0);
                        frame.stroke(&ring, line);
                    });
                });
            }
        }
        let named = focused.or(state.over);
        if let Some(card) = named.and_then(|index| self.cards.get(index))
            && (spread >= 1.0 || !self.spreads)
            && !state.dragging
            && state.carried.is_none()
        {
            let place = self.place(named.unwrap_or(0), spread, bounds).middle;
            renderer.with_layer(bounds, |renderer| {
                paint(renderer, bounds, |frame| {
                    let above = place - Vector::new(0.0, CARD.height * unit * 0.58);
                    name_tag(frame, &self.look, &card.name, &card.open, above);
                });
            });
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &Renderer,
    ) -> mouse::Interaction {
        let state = tree.state.downcast_ref::<State>();
        if state.carried.is_some() {
            return mouse::Interaction::Grabbing;
        }
        let spread = f32::from(u8::from(state.spread.value()));
        let over = cursor
            .position_over(layout.bounds())
            .and_then(|at| self.at(at, spread, layout.bounds()));
        match over {
            Some(_) => mouse::Interaction::Pointer,
            None => mouse::Interaction::None,
        }
    }
}

/// The name of a photo and what a click does, on glass that ends at `above`.
pub fn name_tag(frame: &mut Frame, look: &Look, name: &str, open: &str, above: Point) {
    const LONGEST: usize = 36;
    let mut name = name.to_string();
    if name.chars().count() > LONGEST {
        name = name.chars().take(LONGEST - 1).chain(['…']).collect();
    }
    let size = look.sz(12.0);
    // A little wider than a letter of any of the fonts.
    let width_of = |words: &str| words.chars().count() as f32 * size * 0.64;
    let gap = look.px(10.0);
    let (first, second) = (width_of(&name), width_of(open));
    let whole = Size::new(first + second + 3.0 * gap, size + look.px(12.0));
    let edge = 8.0;
    let left = (above.x - whole.width / 2.0)
        .min(frame.width() - whole.width - edge)
        .max(edge);
    let corner = Point::new(left, (above.y - whole.height).max(edge));
    let pill = Path::rounded_rectangle(corner, whole, (whole.height / 2.0).into());
    frame.fill(&pill, look.glass);
    for (words, x, color) in [
        (name, gap, look.glass_ink),
        (open.to_string(), 2.0 * gap + first, look.glass_muted),
    ] {
        frame.fill_text(Text {
            content: words,
            position: corner + Vector::new(x, whole.height / 2.0),
            color,
            size: size.into(),
            font: look.typo.regular,
            align_y: iced::alignment::Vertical::Center,
            ..Text::default()
        });
    }
}

fn half_of(size: Size) -> Vector {
    Vector::new(size.width / 2.0, size.height / 2.0)
}

impl<'a, Message: Clone + 'a> From<Pile<Message>> for Element<'a, Message> {
    fn from(pile: Pile<Message>) -> Self {
        Self::new(pile)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pile(count: usize) -> Pile<usize> {
        Pile {
            cards: (0..count)
                .map(|index| Card {
                    handle: Handle::from_rgba(1, 1, vec![0; 4]),
                    margin: 0.0,
                    name: String::new(),
                    open: String::new(),
                    on_press: index,
                    on_keep: None,
                    path: PathBuf::new(),
                    has_dot: false,
                })
                .collect(),
            unit: 1.0,
            raised: 0.0,
            row: 204.0,
            spreads: true,
            on_drag: None,
            opacity: 1.0,
            landing: 1.0,
            empty: None,
            hears_keys: true,
            look: Look::current(Size::new(1160.0, 560.0)),
        }
    }

    fn window(width: f32) -> Rectangle {
        Rectangle::new(Point::ORIGIN, Size::new(width, 560.0))
    }

    #[test]
    fn the_newest_photo_is_above_and_the_hidden_ones_wait() {
        let pile = pile(5);
        // A point that both photos of the design cover.
        assert_eq!(
            pile.at(Point::new(1000.0, 400.0), 0.0, window(1160.0)),
            Some(0)
        );
        // The corner of the older one alone.
        assert_eq!(
            pile.at(Point::new(930.0, 345.0), 0.0, window(1160.0)),
            Some(1)
        );
        assert_eq!(pile.at(Point::new(500.0, 200.0), 0.0, window(1160.0)), None);
    }

    #[test]
    fn once_spread_every_photo_can_be_reached_in_any_window() {
        for width in [420.0, 800.0, 1160.0, 2560.0] {
            let pile = pile(5);
            for index in 0..5 {
                let placed = pile.place(index, 1.0, window(width));
                assert!(placed.middle.x > 0.0, "{index} in {width}");
                // Its left side is never under a newer one.
                let edge = placed.middle - Vector::new(CARD.width / 2.0 - 6.0, 0.0);
                assert_eq!(pile.at(edge, 1.0, window(width)), Some(index), "{width}");
                assert!(pile.is_near(edge, 1.0, window(width)));
            }
        }
    }

    /// Or they would gather, be under the pointer again, and spread for ever.
    #[test]
    fn the_place_where_the_photos_lay_keeps_them_spread() {
        for row in [204.0, 90.0] {
            let pile = Pile { row, ..pile(5) };
            for (x, y) in (0..1160).step_by(10).zip((0..560).step_by(10).cycle()) {
                let point = Point::new(x as f32, y as f32);
                if pile.at(point, 0.0, window(1160.0)).is_some() {
                    assert!(pile.is_near(point, 1.0, window(1160.0)), "{point:?}");
                }
            }
        }
    }
}
