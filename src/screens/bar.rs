//! The floating bar: the tools, the colours, and the button that ends the
//! work.

use super::places::{BAR, FOLDED, Places};
use super::{command, shifted};
use crate::app::desk::Desk;
use crate::app::{Action, After, App, Message, Sheet};
use crate::engine::document::area::Kind;
use crate::engine::document::arrow::Heads;
use crate::engine::document::badge::Count;
use crate::engine::document::object::{Colour, Cover, Dress, Ink, Thickness};
use crate::engine::document::variants::{Trim, Variant};
use crate::engine::editor::{Amount, Editor, Tool};
use crate::i18n::{t, t_with};
use crate::ui::glass::{self, hint};
use crate::ui::icons::{self, Icon};
use crate::ui::motion::Between;
use crate::ui::viewfinder::LINE_OF_PIXELS;
use crate::ui::{Look, Press, Status};
use iced::alignment::Vertical;
use iced::widget::canvas::{Frame, Path, Stroke};
use iced::widget::{Stack, canvas, container, mouse_area, pin, row, space, tooltip};
use iced::{
    Color, Element, Length, Padding, Point, Rectangle, Renderer, Size, Theme, Vector, border, mouse,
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
        let has_more = each == tool && !each.variants().is_empty();
        let button = tool_button(look, icon(each, &desk.editor), each == tool, has_more, unit)
            .on_press(Message::Tool(each));
        let mut key = (index + 1).to_string();
        if has_more {
            key = format!("{key}   {}", t("tool_more"));
        }
        // Named after what it draws now.
        let name = match desk.editor.variant(each) {
            Some(variant) if each != Tool::Number => name_of(variant, ink.colour),
            _ => name(each),
        };
        hint(look, button, t(name), &key, beside(places))
    });
    let tools = row(tools).spacing(GAP * unit);

    let colours: Element<'a, Message> = if places.folded {
        dot(
            look,
            ink.colour,
            Some(ink.thickness),
            places,
            "colours",
            true,
        )
    } else {
        let dots = in_bar(ink.colour).map(|(name, colour)| {
            let chosen = (colour == ink.colour).then_some(ink.thickness);
            dot(look, colour, chosen, places, name, false)
        });
        row(dots).into()
    };
    let colours = mouse_area(colours).on_scroll(|delta| {
        Message::Wheel(match delta {
            mouse::ScrollDelta::Lines { y, .. } => y,
            mouse::ScrollDelta::Pixels { y, .. } => y / LINE_OF_PIXELS,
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
    let goes_back = matches!(app.way_out(), After::Table);
    let explained = match (app.prefs.captures.keep_files, goes_back) {
        _ if desk.editor.has_new_crop() => "done_keeps_the_crop",
        (true, false) => "done_copies_and_saves",
        (false, false) => "done_copies",
        (true, true) => "done_copies_and_saves_back",
        (false, true) => "done_copies_back",
    };
    let done = hint(look, done, t(explained), t("key_enter"), beside(places));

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
    // On its way from one side of the window to the other.
    let bottom = Places::new(places.window, &Look::current(places.window));
    let ends = (bottom.bar.y, bottom.with_bar_on_top().bar.y);
    let y = f32::between(ends.0, ends.1, app.motion.bar_place.value(app.now));
    pin(bar).position(Point::new(places.bar.x, y)).into()
}

/// The names go to the side of the bar where the window has room.
fn beside(places: &Places) -> tooltip::Position {
    if places.bar_on_top {
        tooltip::Position::Bottom
    } else {
        tooltip::Position::Top
    }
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
        let x = centre_of(self.disc) * unit;
        let disc = Path::circle(Point::new(x, middle), DISC / 2.0 * unit);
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

fn icon(tool: Tool, editor: &Editor) -> Icon {
    match (tool, editor.variant(tool)) {
        (Tool::Number, _) => {
            let (count, number) = editor.next_number();
            Icon::Number(count, number)
        }
        // The usual text has the letter of the design.
        (Tool::Text, Some(Variant::Text(Dress::Outline))) => {
            Icon::Drawn(Variant::Text(Dress::Plain))
        }
        (_, Some(variant)) => Icon::Drawn(variant),
        (_, None) => Icon::Move,
    }
}

/// The key of the name of a variant, drawn with `colour`.
fn name_of(variant: Variant, colour: Colour) -> &'static str {
    match variant {
        Variant::Arrow(Heads::End | Heads::Start) => "tool_arrow",
        Variant::Arrow(Heads::Both) => "arrow_both",
        Variant::Arrow(Heads::None) => "arrow_line",
        Variant::Area(Kind::Outline) => "tool_rectangle",
        Variant::Area(Kind::Full) => "area_full",
        Variant::Area(Kind::Ellipse) => "area_ellipse",
        Variant::Area(Kind::Highlight) if colour == Colour::WHITE => "area_highlight_white",
        Variant::Area(Kind::Highlight) => "area_highlight",
        Variant::Area(Kind::Spotlight) => "area_spotlight",
        Variant::Area(Kind::CallOut) => "area_call_out",
        Variant::Text(Dress::Outline) => "text_outline",
        Variant::Text(Dress::Plain) => "text_plain",
        Variant::Text(Dress::Pill) => "text_pill",
        Variant::Number(Count::Digits) => "count_digits",
        Variant::Number(Count::Small) => "count_small",
        Variant::Number(Count::Capital) => "count_capital",
        Variant::Number(Count::Fixed) => "count_fixed",
        Variant::Mask(Cover::Squares) => "mask_squares",
        Variant::Mask(Cover::Block) => "mask_block",
        Variant::Crop(Trim::Frame) => "tool_crop",
        Variant::Crop(Trim::Band) => "crop_band",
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

/// `has_more` shows that a second press opens something.
fn tool_button<'a>(
    look: &Look,
    icon: Icon,
    chosen: bool,
    has_more: bool,
    unit: f32,
) -> Press<'a, Message> {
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
        if has_more {
            for x in [-4.4, 0.0, 4.4] {
                let at = middle + Vector::new(x, 16.6) * unit;
                frame.fill(&Path::circle(at, 1.2 * unit), ink.scale_alpha(0.75));
            }
        }
        if status.focused {
            glass::ring(frame, look.glass_ink, radius);
        }
    })
    .width(DISC * unit)
    .height(DISC * unit)
}

/// The variants of the tool in use, in a small bar beside its icon, then the
/// number of the selected badge or the size of the selected copy, or whether a
/// tear shows where a band was.
pub fn variants<'a>(desk: &Desk, look: &Look, places: &Places) -> Element<'a, Message> {
    const SIDE: f32 = 10.0;
    const STEP: f32 = 30.0;
    const VALUE: f32 = 40.0;
    let unit = places.bar_unit;
    let editor = &desk.editor;
    let tool = editor.tool();
    let now = editor.variant_in_use();
    let colour = editor.ink().colour;
    let all = tool.variants();
    let buttons = all.iter().map(|variant| {
        let is_chosen = Some(*variant) == now;
        let icon = Icon::Drawn(*variant);
        let ground = *look;
        let button = Press::new(space(), move |frame: &mut Frame, status: Status| {
            let (middle, radius) = (frame.center(), frame.width() / 2.0 - 1.0);
            let ink = if is_chosen {
                frame.fill(&Path::circle(middle, radius), ground.accent);
                ground.accent_ink
            } else {
                let strength = 0.16 * status.hover + if status.pressed { 0.12 } else { 0.0 };
                let light = ground.glass_ink.scale_alpha(strength);
                frame.fill(&Path::circle(middle, radius), light);
                ground.glass_ink
            };
            icons::draw(frame, &ground, icon, middle, unit * 0.92, ink);
            if status.focused {
                glass::ring(frame, ground.glass_ink, radius);
            }
        })
        .width(DISC * unit)
        .height(DISC * unit)
        .on_press(Message::Variant(*variant));
        let name = t(name_of(*variant, colour));
        hint(look, button, name, "", beside(places))
    });
    let mut width = all.len() as f32 * (DISC + GAP) - GAP + 2.0 * SIDE;
    let mut content = row(buttons).spacing(GAP * unit).align_y(Vertical::Center);

    if let Some(amount) = editor.amount() {
        let (value, less, more) = match amount {
            Amount::Number(number) => (number, "number_less", "number_more"),
            Amount::Times(times) => {
                let times = t_with("times", &[("times", &times.to_string())]);
                (times, "copy_smaller", "copy_larger")
            }
        };
        let step = |icon, name, key, is_more| {
            let ground = *look;
            let button = Press::new(space(), move |frame: &mut Frame, status: Status| {
                let nothing = ground.glass_ink.scale_alpha(0.0);
                let ink = ground.glass_ink;
                glass::rounded(frame, &status, nothing, ink, ink);
                icons::draw(frame, &ground, icon, frame.center(), unit * 0.8, ink);
            })
            .width(STEP * unit)
            .height(STEP * unit)
            .on_press(Message::Amount(is_more));
            hint(look, button, t(name), t(key), beside(places))
        };
        let value = glass::bold(look, value, 14.0, look.glass_ink);
        content = content
            .push(space().width(SIDE * unit))
            .push(step(Icon::Less, less, "key_down", false))
            .push(container(value).center_x(VALUE * unit))
            .push(step(Icon::More, more, "key_up", true));
        width += SIDE + 2.0 * STEP + VALUE + 4.0 * GAP;
    }

    if editor.is_cutting() {
        let has_tears = editor.document().has_tears();
        let ground = *look;
        let button = Press::new(space(), move |frame: &mut Frame, status: Status| {
            let fill = if has_tears {
                ground.glass_ink.scale_alpha(0.22)
            } else {
                Color::TRANSPARENT
            };
            let ink = ground.glass_ink;
            glass::rounded(frame, &status, fill, ink, ink);
            let ink = ink.scale_alpha(if has_tears { 1.0 } else { 0.6 });
            icons::draw(frame, &ground, Icon::Tear, frame.center(), unit * 0.92, ink);
        })
        .width(DISC * unit)
        .height(STEP * unit)
        .on_press(Message::Tears(!has_tears));
        let name = if has_tears {
            "tear_shown"
        } else {
            "tear_hidden"
        };
        content = content.push(space().width(SIDE * unit)).push(hint(
            look,
            button,
            t(name),
            "",
            beside(places),
        ));
        width += SIDE + DISC + 2.0 * GAP;
    }

    let size = Size::new(width, DISC + 2.0 * SIDE * 0.7) * unit;
    let rank = Tool::ALL.iter().position(|each| *each == tool);
    let tool = places.bar.x + centre_of(rank.unwrap_or(0) as f32) * unit;
    let place = places.beside_bar(size, tool, &desk.selected_areas());
    let panel = glass::panel(look, content)
        .center_x(size.width)
        .center_y(size.height);
    pin(iced::widget::opaque(panel)).position(place).into()
}

/// The middle of a tool in the bar, from its rank.
fn centre_of(rank: f32) -> f32 {
    START + DISC / 2.0 + rank * (DISC + GAP)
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
    places: &Places,
    name: &str,
    opens: bool,
) -> Element<'a, Message> {
    let unit = places.bar_unit;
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
    hint(look, button, t(name), more, beside(places))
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
                let (radius, ring, width) = RINGS[thickness as usize];
                let [radius, ring, width] = [radius, ring, width].map(|size| size * unit);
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
                        &Path::circle(middle, ring - width / 2.0 - 0.5 * unit),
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

/// The dot of the colour in use, the ring around it and the width of this ring,
/// for each thickness.
const RINGS: [(f32, f32, f32); 3] = [(5.0, 11.0, 2.0), (9.6, 11.0, 3.0), (8.0, 10.4, 5.0)];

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
        hint(look, button, t(name), "", beside(places))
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
        hint(&look, button, t(name), "", beside(places))
    });
    let (dots, thicknesses) = (row(dots), row(thicknesses).spacing(2.0 * unit));
    let content: Element<'a, Message> = if places.folded {
        iced::widget::column![dots, thicknesses]
            .spacing(4.0 * unit)
            .into()
    } else {
        row![dots, thicknesses].spacing(18.0 * unit).into()
    };
    beside_bar(
        glass::panel(look, content).padding(Padding::from([8.0 * unit, 16.0 * unit])),
        places,
    )
}

/// The other ways to end the work, above the button that ends it.
pub fn endings<'a>(look: &Look, places: &Places) -> Element<'a, Message> {
    let lines = [
        ("ending_copy", command("key_c"), Action::Copy),
        ("ending_copy_file", shifted("key_c"), Action::CopyFile),
        ("ending_save", command("key_s"), Action::Save),
        ("ending_save_as", shifted("key_s"), Action::SaveAs),
        (
            "ending_photo",
            t("key_alt_enter").to_string(),
            Action::AsPhoto,
        ),
    ]
    .map(|(name, key, action)| {
        let width = look.px(330.0).min(places.window.width - 40.0);
        glass::menu_line(look, t(name), &key, Some(Message::Act(action)), width).into()
    });
    beside_bar(
        glass::panel(look, iced::widget::column(lines)).padding(look.px(8.0)),
        places,
    )
}

/// Aligned with the right side of the bar, on the side where the window has
/// room.
fn beside_bar<'a>(
    panel: container::Container<'a, Message>,
    places: &Places,
) -> Element<'a, Message> {
    let right = places.window.width - places.bar.x - places.bar.width;
    let around = container(panel).align_right(Length::Fill);
    if places.bar_on_top {
        let top = places.bar.y + places.bar.height + 12.0 * places.unit;
        around
            .align_top(Length::Fill)
            .padding(Padding::ZERO.right(right).top(top))
            .into()
    } else {
        around
            .align_bottom(Length::Fill)
            .padding(Padding::ZERO.right(right).bottom(places.above_bar(12.0)))
            .into()
    }
}

/// The parts of the bar add up to its size.
const _: () = {
    let tools = START + 7.0 * DISC + 6.0 * GAP;
    let rest = 33.0 + 4.0 * DOT + 17.0 + DISC + 10.0;
    assert!(tools + rest == BAR.width);
    // A ring is whole in the room of its colour, with a smooth edge.
    let (_, ring, width) = RINGS[2];
    assert!(ring + width / 2.0 < DOT / 2.0);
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
