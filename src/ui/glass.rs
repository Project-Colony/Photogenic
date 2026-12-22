//! The dark glass that lies over the picture: its panels, their words and
//! their buttons.

use super::icons::{self, Icon};
use super::look::{Look, mix};
use super::press::{Press, Status};
use iced::alignment::Vertical;
use iced::widget::canvas::{Frame, Path, Stroke};
use iced::widget::{Text, container, space, text, tooltip};
use iced::{Color, Element, Length, Padding, Point, Size, border};

pub fn words<'a>(look: &Look, content: impl Into<String>, size: f32, color: Color) -> Text<'a> {
    text(content.into())
        .size(look.sz(size))
        .font(look.typo.regular)
        .color(color)
}

pub fn bold<'a>(look: &Look, content: impl Into<String>, size: f32, color: Color) -> Text<'a> {
    words(look, content, size, color).font(look.typo.bold)
}

/// A sheet of glass around `content`.
pub fn panel<'a, Message: 'a>(
    look: &Look,
    content: impl Into<Element<'a, Message>>,
) -> container::Container<'a, Message> {
    let look = *look;
    container(content).style(move |_theme| container::Style {
        background: Some(look.glass.into()),
        border: border::rounded(look.px(18.0))
            .color(look.glass_line)
            .width(if look.strong { 1.5 } else { 0.0 }),
        ..container::Style::default()
    })
}

/// The name of a control and its key, beside it.
pub fn hint<'a, Message: 'a>(
    look: &Look,
    control: impl Into<Element<'a, Message>>,
    name: &str,
    key: &str,
    position: tooltip::Position,
) -> Element<'a, Message> {
    let line = iced::widget::row![
        words(look, name, 12.0, look.glass_ink),
        words(look, key, 12.0, look.glass_muted),
    ]
    .spacing(look.px(10.0));
    let look = *look;
    let label = container(line)
        .padding(Padding::from([look.px(6.0), look.px(11.0)]))
        .style(move |_theme| container::Style {
            background: Some(look.glass.into()),
            border: border::rounded(look.px(9.0))
                .color(look.glass_line)
                .width(if look.strong { 1.5 } else { 1.0 }),
            ..container::Style::default()
        });
    tooltip(control, label, position)
        .gap(look.px(10.0))
        .delay(std::time::Duration::from_millis(350))
        .into()
}

/// The ring that shows where the keyboard is.
pub fn ring(frame: &mut Frame, color: Color, radius: f32) {
    let size = Size::new(frame.width() - 2.0, frame.height() - 2.0);
    let outline = Path::rounded_rectangle(Point::new(1.0, 1.0), size, border::radius(radius));
    frame.stroke(
        &outline,
        Stroke::default().with_color(color).with_width(2.0),
    );
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Weight {
    /// What Enter does.
    Main,
    Other,
}

/// A button with words, on the glass.
pub fn button<'a, Message: Clone + 'a>(
    look: &Look,
    label: &str,
    weight: Weight,
    message: Message,
) -> Press<'a, Message> {
    let look = *look;
    let (fill, ink) = match weight {
        Weight::Main => (look.accent, look.accent_ink),
        Weight::Other => (look.glass_ink.scale_alpha(0.12), look.glass_ink),
    };
    let label = words(&look, label, 13.0, ink)
        .font(if weight == Weight::Main {
            look.typo.bold
        } else {
            look.typo.regular
        })
        .align_y(Vertical::Center);
    Press::new(label, move |frame: &mut Frame, status: Status| {
        rounded(frame, &status, fill, ink, look.glass_ink);
    })
    .on_press(message)
    .padding(Padding::from([look.px(9.0), look.px(16.0)]))
}

/// A line of a menu: what it does, and its key. Without a message, there is
/// nothing to do now.
pub fn menu_line<'a, Message: Clone + 'a>(
    look: &Look,
    name: &str,
    key: &str,
    message: Option<Message>,
    width: f32,
) -> Press<'a, Message> {
    let look = *look;
    let ink = look
        .glass_ink
        .scale_alpha(if message.is_some() { 1.0 } else { 0.45 });
    let line = iced::widget::row![
        words(&look, name, 13.0, ink),
        space().width(Length::Fill),
        words(&look, key, 12.0, look.glass_muted.scale_alpha(ink.a)),
    ]
    .align_y(Vertical::Center);
    Press::new(line, move |frame: &mut Frame, status: Status| {
        let nothing = look.glass_ink.scale_alpha(0.0);
        rounded(frame, &status, nothing, look.glass_ink, look.glass_ink);
    })
    .width(width)
    .padding(Padding::from([look.px(9.0), look.px(14.0)]))
    .on_press_maybe(message)
}

/// The cross that closes something.
pub fn cross<'a, Message: Clone + 'a>(
    look: &Look,
    ink: Color,
    message: Message,
) -> Press<'a, Message> {
    let look = *look;
    Press::new(space(), move |frame: &mut Frame, status: Status| {
        rounded(frame, &status, ink.scale_alpha(0.0), ink, ink);
        let unit = 0.7 * look.typo.scale;
        icons::draw(frame, &look, Icon::Cross, frame.center(), unit, ink);
    })
    .width(look.px(26.0))
    .height(look.px(26.0))
    .on_press(message)
}

/// The pill under a button. The ring of the keyboard is around it, so the pill
/// gives it some room.
pub fn rounded(frame: &mut Frame, status: &Status, fill: Color, ink: Color, ring_color: Color) {
    let strength = if status.pressed {
        0.28
    } else {
        0.14 * status.hover
    };
    let inset = if status.focused { 4.0 } else { 0.0 };
    let size = Size::new(frame.width() - 2.0 * inset, frame.height() - 2.0 * inset);
    let radius = frame.height() / 2.0;
    let pill = Path::rounded_rectangle(
        Point::new(inset, inset),
        size,
        border::radius(radius - inset),
    );
    frame.fill(&pill, mix(fill, ink, strength));
    if status.focused {
        ring(frame, ring_color, radius);
    }
}
