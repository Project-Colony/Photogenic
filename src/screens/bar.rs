//! The floating bar: the tools, the colours, and the button that ends the
//! work.

use super::command;
use super::places::{BAR, FOLDED, Places};
use crate::app::desk::Desk;
use crate::app::{Action, App, Message, Sheet};
use crate::engine::document::object::{Colour, Ink, Thickness};
use crate::engine::editor::Tool;
use crate::i18n::t;
use crate::ui::glass::{self, hint};
use crate::ui::icons::{self, Icon};
use crate::ui::{Look, Press, Status};
use iced::alignment::Vertical;
use iced::widget::canvas::{Frame, Path, Stroke};
use iced::widget::{Stack, canvas, container, mouse_area, pin, row, space, tooltip};
use iced::{
    Color, Element, Length, Padding, Point, Rectangle, Renderer, Theme, Vector, border, mouse,
};

/// The colours of the design: white, red, yellow, green.
const USUAL: [&str; 4] = [
    "colour_white",
    "settings_accent_red",
    "settings_accent_yellow",
    "settings_accent_green",
];

/// The disc of a tool, and the space until the next one.
const DISC: f32 = 44.0;
const GAP: f32 = 4.0;
const START: f32 = 20.0;
/// From one colour to the next.
const DOT: f32 = 26.0;

pub fn view<'a>(app: &App, desk: &Desk, look: &Look, places: &Places) -> Element<'a, Message> {
    let shown = app.motion.bar.value(app.now);
    let faded = look.faded(shown);
    let look = &faded;
    let unit = places.bar_unit;
    let tool = desk.editor.tool();
    let ink = desk.editor.ink();

    let tools = Tool::ALL.into_iter().enumerate().map(|(index, each)| {
        let icon = icon(each, desk.editor.document().next_number());
        let button =
            tool_button(look, icon, each == tool, unit).on_press(Message::Act(Action::Tool(each)));
        let mut key = (index + 1).to_string();
        if each == Tool::Text {
            key = format!("{key}   {}", t("text_ends"));
        }
        hint(look, button, t(name(each)), &key, tooltip::Position::Top)
    });
    let tools = row(tools).spacing(GAP * unit);

    let colours: Element<'a, Message> = if places.folded {
        dot(look, ink.colour, Some(ink.thickness), unit, "colours", true)
    } else {
        let dots = in_bar(ink.colour).map(|(name, colour)| {
            let chosen = (colour == ink.colour).then_some(ink.thickness);
            dot(look, colour, chosen, unit, name, false)
        });
        row(dots).into()
    };
    let colours = mouse_area(colours).on_scroll(|delta| {
        Message::Wheel(match delta {
            mouse::ScrollDelta::Lines { y, .. } | mouse::ScrollDelta::Pixels { y, .. } => y,
        })
    });

    let done = Press::new(space(), {
        let look = *look;
        move |frame: &mut Frame, status: Status| {
            let middle = frame.center();
            let radius = frame.width() / 2.0;
            let size = if status.pressed {
                0.92
            } else {
                1.0 + 0.05 * status.hover
            };
            let inset = if status.focused { 4.0 } else { 0.0 };
            let disc = Path::circle(middle, (radius - inset).min(radius * size));
            frame.fill(&disc, look.glass_ink);
            icons::draw(
                frame,
                &look,
                Icon::Check,
                middle,
                unit * size,
                look.accent_on_white,
            );
            if status.focused {
                glass::ring(frame, look.glass_ink, radius);
            }
        }
    })
    .width(DISC * unit)
    .height(DISC * unit)
    .on_press(Message::Act(Action::Accept))
    .on_more(Message::Sheet(Sheet::Endings));
    let explained = if desk.editor.has_new_crop() {
        "done_keeps_the_crop"
    } else if app.prefs.captures.keep_files {
        "done_copies_and_saves"
    } else {
        "done_copies"
    };
    let done = hint(
        look,
        done,
        t(explained),
        t("key_enter"),
        tooltip::Position::Top,
    );

    let controls = row![
        tools,
        space().width(33.0 * unit),
        colours,
        space().width(17.0 * unit),
        done,
    ]
    .padding(Padding::ZERO.left(START * unit))
    .height(Length::Fill)
    .align_y(Vertical::Center);

    let ground = canvas(Ground {
        look: *look,
        unit,
        disc: app.motion.disc.value(app.now),
    })
    .width(Length::Fill)
    .height(Length::Fill);
    let glass = {
        let look = *look;
        container(space()).style(move |_theme| container::Style {
            background: Some(look.glass.into()),
            border: border::rounded(32.0 * unit)
                .color(look.glass_line)
                .width(if look.strong { 1.5 } else { 0.0 }),
            ..container::Style::default()
        })
    };
    let bar = Stack::new()
        .push(glass.width(Length::Fill).height(Length::Fill))
        .push(ground)
        .push(controls)
        .width(places.bar.width)
        .height(places.bar.height);
    pin(bar).position(places.bar.position()).into()
}

/// What lies under the symbols: the disc of the tool in use, which slides from
/// one to the next, and the line before the colours.
struct Ground {
    look: Look,
    unit: f32,
    disc: f32,
}

impl canvas::Program<Message> for Ground {
    type State = ();

    fn draw(
        &self,
        _state: &(),
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let unit = self.unit;
        let middle = frame.height() / 2.0;
        let x = START + DISC / 2.0 + self.disc * (DISC + GAP);
        let disc = Path::circle(Point::new(x * unit, middle), DISC / 2.0 * unit);
        frame.fill(&disc, self.look.accent);
        let line = Path::line(
            Point::new(376.0 * unit, middle - 16.0 * unit),
            Point::new(376.0 * unit, middle + 16.0 * unit),
        );
        frame.stroke(
            &line,
            Stroke::default()
                .with_color(self.look.glass_line)
                .with_width(1.0),
        );
        vec![frame.into_geometry()]
    }
}

fn icon(tool: Tool, next: usize) -> Icon {
    match tool {
        Tool::Move => Icon::Move,
        Tool::Arrow => Icon::Arrow,
        Tool::Rectangle => Icon::Rectangle,
        Tool::Text => Icon::Text,
        Tool::Number => Icon::Number(next),
        Tool::Mask => Icon::Mask,
        Tool::Crop => Icon::Crop,
    }
}

/// The key of the name of a tool.
pub fn name(tool: Tool) -> &'static str {
    match tool {
        Tool::Move => "tool_move",
        Tool::Arrow => "tool_arrow",
        Tool::Rectangle => "tool_rectangle",
        Tool::Text => "tool_text",
        Tool::Number => "tool_number",
        Tool::Mask => "tool_mask",
        Tool::Crop => "tool_crop",
    }
}

fn tool_button<'a>(look: &Look, icon: Icon, chosen: bool, unit: f32) -> Press<'a, Message> {
    let look = *look;
    Press::new(space(), move |frame: &mut Frame, status: Status| {
        let middle = frame.center();
        let radius = frame.width() / 2.0;
        let (ink, strength) = if chosen {
            (look.accent_ink, 0.0)
        } else {
            (look.glass_ink, 0.16 * status.hover)
        };
        let strength = strength + if status.pressed { 0.12 } else { 0.0 };
        if strength > 0.0 {
            frame.fill(&Path::circle(middle, radius), ink.scale_alpha(strength));
        }
        icons::draw(frame, &look, icon, middle, unit, ink);
        if status.focused {
            glass::ring(frame, look.glass_ink, radius);
        }
    })
    .width(DISC * unit)
    .height(DISC * unit)
}

/// The four colours of the bar. One chosen among the others takes the last
/// place, so that the colour in use always shows.
fn in_bar(chosen: Colour) -> impl Iterator<Item = (&'static str, Colour)> {
    let is_usual =
        Colour::choices().any(|(name, colour)| colour == chosen && USUAL.contains(&name));
    let usual = USUAL
        .iter()
        .filter_map(|usual| Colour::choices().find(|(name, _)| name == usual));
    let other = Colour::choices().find(|(_, colour)| !is_usual && *colour == chosen);
    let kept = USUAL.len() - usize::from(other.is_some());
    usual.take(kept).chain(other)
}

/// A colour. The one in use has a ring, and its dot shows the thickness. A
/// press on it opens the others.
fn dot<'a>(
    look: &Look,
    colour: Colour,
    chosen: Option<Thickness>,
    unit: f32,
    name: &str,
    opens: bool,
) -> Element<'a, Message> {
    let message = if chosen.is_some() || opens {
        Message::Sheet(Sheet::Colours)
    } else {
        Message::Colour(colour)
    };
    let side = if opens { DISC } else { DOT };
    let button = Press::new(space(), draw_dot(look, colour, chosen, unit, true))
        .width(side * unit)
        .height(DISC * unit)
        .on_press(message)
        .on_more(Message::Sheet(Sheet::Colours));
    let more = if chosen.is_some() {
        t("colours_more")
    } else {
        ""
    };
    hint(look, button, t(name), more, tooltip::Position::Top)
}

fn draw_dot(
    look: &Look,
    colour: Colour,
    chosen: Option<Thickness>,
    unit: f32,
    has_more: bool,
) -> impl Fn(&mut Frame, Status) + 'static {
    let look = *look;
    let alpha = look.glass_ink.a;
    move |frame, status| {
        let middle = frame.center();
        let fill = to_color(colour).scale_alpha(alpha);
        let grown = 1.0 + 0.14 * status.hover - if status.pressed { 0.1 } else { 0.0 };
        match chosen {
            Some(thickness) => {
                let radius = [5.0, 9.6, 9.6][thickness as usize] * unit;
                let ring = [11.0, 11.0, 12.5][thickness as usize] * unit;
                let width = [2.0, 3.0, 5.0][thickness as usize] * unit;
                frame.fill(&Path::circle(middle, radius), fill);
                frame.stroke(
                    &Path::circle(middle, ring),
                    Stroke::default()
                        .with_color(look.accent_on_glass)
                        .with_width(width),
                );
                if colour_is(look.accent_on_glass, fill) {
                    // The ring would be lost against a dot of its own colour.
                    frame.stroke(
                        &Path::circle(middle, 9.0 * unit),
                        Stroke::default()
                            .with_color(look.glass)
                            .with_width(1.5 * unit),
                    );
                }
                if has_more {
                    // Three sizes: they are behind this dot.
                    for (x, radius) in [(-5.0, 0.9), (-0.5, 1.5), (5.0, 2.2)] {
                        let at = middle + Vector::new(x, 18.6) * unit;
                        frame.fill(&Path::circle(at, radius * unit), look.glass_muted);
                    }
                }
            }
            None => frame.fill(&Path::circle(middle, 9.0 * grown * unit), fill),
        }
        if status.focused {
            let ring = Path::circle(middle, 12.6 * unit);
            let line = Stroke::default().with_color(look.glass_ink).with_width(2.0);
            frame.stroke(&ring, line);
        }
    }
}

/// Whether two colours look the same.
fn colour_is(a: Color, b: Color) -> bool {
    (a.r - b.r).abs() + (a.g - b.g).abs() + (a.b - b.b).abs() < 0.25
}

fn to_color(Colour([red, green, blue]): Colour) -> Color {
    Color::from_rgb8(red, green, blue)
}

/// Every colour and the three thicknesses, above the bar.
pub fn colours<'a>(ink: Ink, look: &Look, places: &Places) -> Element<'a, Message> {
    let unit = places.bar_unit * if places.folded { 0.9 } else { 1.0 };
    let dots = Colour::choices().map(|(name, colour)| {
        let chosen = (colour == ink.colour).then_some(Thickness::Medium);
        let button = Press::new(space(), draw_dot(look, colour, chosen, unit * 1.15, false))
            .width(34.0 * unit)
            .height(40.0 * unit)
            .on_press(Message::Colour(colour));
        hint(look, button, t(name), "", tooltip::Position::Top)
    });
    let thicknesses = Thickness::ALL.into_iter().zip([
        ("thickness_fine", 4.0),
        ("thickness_medium", 7.0),
        ("thickness_thick", 11.0),
    ]);
    let thicknesses = thicknesses.map(|(thickness, (name, radius))| {
        let is_chosen = thickness == ink.thickness;
        let look = *look;
        let button = Press::new(space(), move |frame: &mut Frame, status: Status| {
            let middle = frame.center();
            let around = frame.width().min(frame.height()) / 2.0 - 1.0;
            let ground = if is_chosen {
                look.accent
            } else {
                look.glass_ink
                    .scale_alpha(0.16 * status.hover + if status.pressed { 0.12 } else { 0.0 })
            };
            frame.fill(&Path::circle(middle, around), ground);
            let dot = if is_chosen {
                look.accent_ink
            } else {
                look.glass_ink
            };
            frame.fill(&Path::circle(middle, radius * unit), dot);
            if status.focused {
                glass::ring(frame, look.glass_ink, frame.height() / 2.0);
            }
        })
        .width(40.0 * unit)
        .height(40.0 * unit)
        .on_press(Message::Thickness(thickness));
        hint(&look, button, t(name), "", tooltip::Position::Top)
    });
    let (dots, thicknesses) = (row(dots), row(thicknesses).spacing(2.0 * unit));
    let content: Element<'a, Message> = if places.folded {
        iced::widget::column![dots, thicknesses]
            .spacing(4.0 * unit)
            .into()
    } else {
        row![dots, thicknesses].spacing(18.0 * unit).into()
    };
    above_bar(
        glass::panel(look, content).padding(Padding::from([8.0 * unit, 16.0 * unit])),
        places,
    )
}

/// The other ways to end the work, above the button that ends it.
pub fn endings<'a>(look: &Look, places: &Places) -> Element<'a, Message> {
    let lines = [
        ("ending_copy", command("key_c"), Action::Copy),
        ("ending_save", command("key_s"), Action::Save),
        (
            "ending_save_as",
            format!("{}+{}", command("key_shift"), t("key_s")),
            Action::SaveAs,
        ),
    ]
    .map(|(name, key, action)| {
        let width = look.px(290.0).min(places.window.width - 40.0);
        glass::menu_line(look, t(name), &key, Some(Message::Act(action)), width).into()
    });
    above_bar(
        glass::panel(look, iced::widget::column(lines)).padding(look.px(8.0)),
        places,
    )
}

/// Aligned with the right side of the bar, which is under what it explains.
fn above_bar<'a>(
    panel: container::Container<'a, Message>,
    places: &Places,
) -> Element<'a, Message> {
    let right = places.window.width - places.bar.x - places.bar.width;
    let bottom = places.window.height - places.bar.y + 12.0 * places.unit;
    container(panel)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_right(Length::Fill)
        .align_bottom(Length::Fill)
        .padding(Padding::ZERO.right(right).bottom(bottom))
        .into()
}

/// The parts of the bar add up to its size.
const _: () = {
    let tools = START + 7.0 * DISC + 6.0 * GAP;
    let rest = 33.0 + 4.0 * DOT + 17.0 + DISC + 10.0;
    assert!(tools + rest == BAR.width);
    // Folded, one disc stands for the four colours.
    assert!(4.0 * DOT - DISC == FOLDED);
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_colour_from_an_edited_file_leaves_no_hole_in_the_bar() {
        assert_eq!(in_bar(Colour([1, 2, 3])).count(), 4);
    }

    #[test]
    fn the_colour_in_use_is_always_in_the_bar() {
        for (_, chosen) in Colour::choices() {
            let shown: Vec<_> = in_bar(chosen).collect();
            assert_eq!(shown.len(), 4);
            assert_eq!(shown[0].0, "colour_white");
            assert_eq!(
                shown.iter().filter(|(_, colour)| *colour == chosen).count(),
                1
            );
        }
    }
}
