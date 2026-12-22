//! The window without a picture: three ways to start, and the lines for the
//! capture keys the first time.

use super::command;
use super::places::Places;
use crate::app::{Action, App, Message, Stage};
use crate::engine::capture::CaptureError;
use crate::i18n::{t, t_with};
use crate::shortcuts::{self, Desktop};
use crate::ui::glass::{self, bold, words};
use crate::ui::icons::{self, Icon};
use crate::ui::look::{DRAWN_FOR, mix};
use crate::ui::pile::CARD;
use crate::ui::{Look, Press, Status};
use iced::alignment::{Horizontal, Vertical};
use iced::widget::canvas::{Frame, Path, Stroke};
use iced::widget::{column, container, row, scrollable, space, text};
use iced::{Color, Element, Length, Padding, Size, border};

/// From the bottom of the window to the middle of the spread photos.
pub const ROW: f32 = 90.0;

pub fn view<'a>(
    app: &App,
    look: &Look,
    places: &Places,
    problem: Option<&str>,
) -> Element<'a, Message> {
    let room = Room::new(look, places);
    let look = &room.look;
    let can_capture = app.cannot_capture.is_none();
    let (is_narrow, side) = (room.is_narrow, room.side);

    let way = |icon: Icon, label: &str, key: String, action: Action| {
        let disc = round(look, look.px(60.0), Some(icon)).on_press(Message::Act(action));
        labelled(look, disc.into(), label, &key, side)
    };
    let shutter = round(look, look.px(96.0), None)
        .on_press_maybe(can_capture.then_some(Message::Act(Action::Capture)));
    let shutter = labelled(look, shutter.into(), t("home_capture"), "R", side);
    let ways = row![
        way(
            Icon::Folder,
            t("home_open"),
            command("key_o"),
            Action::Browse
        ),
        shutter,
        way(
            Icon::Clipboard,
            t("home_paste"),
            command("key_v"),
            Action::Paste
        ),
    ]
    .spacing(look.px(if is_narrow { 4.0 } else { 14.0 }))
    .align_y(Vertical::Bottom);

    // The desktop itself is not a mistake to correct, so not in red.
    let ink = if can_capture {
        look.error
    } else {
        look.heading
    };
    let never = app.cannot_capture.as_ref().map(CaptureError::message);
    let why = never.as_deref().or(problem);
    let mut content = column![].align_x(Horizontal::Center).spacing(look.px(26.0));
    if let Some(why) = why {
        let sentence = text(why.to_string())
            .size(look.sz(14.0))
            .font(look.typo.regular)
            .color(ink)
            .align_x(Horizontal::Center);
        content = content.push(container(sentence).max_width(look.px(620.0).min(room.width)));
    }
    content = content.push(ways);
    if is_welcoming(app) {
        // As long as there is room for the lines.
        content = content.push(if room.height > look.px(400.0) && !is_narrow {
            welcome(app, look, room.width)
        } else {
            quiet(look, t("welcome_link"))
                .on_press(Message::ShowKeys)
                .into()
        });
    }
    let content = container(content)
        .padding(Padding::from([look.px(12.0), 16.0]))
        .center_x(Length::Fill);
    container(scrollable(content).width(Length::Fill))
        .padding(room.around)
        .center_y(Length::Fill)
        .into()
}

/// The first time, on a desktop that can be captured.
fn is_welcoming(app: &App) -> bool {
    let has_problem = matches!(&app.stage, Stage::Home { problem: Some(_) });
    !app.prefs.welcomed && app.cannot_capture.is_none() && !has_problem
}

/// What the photos leave to the rest of this screen: the left side when the
/// window is wide, the top when it is not.
pub struct Room {
    /// Nothing lies over a picture here, so a large window enlarges more.
    look: Look,
    is_narrow: bool,
    /// The width of one of the three ways to start.
    side: f32,
    width: f32,
    height: f32,
    around: Padding,
    pub has_pile: bool,
    pile_unit: f32,
}

impl Room {
    pub fn new(look: &Look, places: &Places) -> Self {
        let window = places.window;
        let wanted = (window.width / DRAWN_FOR.width)
            .min(window.height / DRAWN_FOR.height)
            .clamp(1.0, 1.7);
        let mut look = *look;
        look.typo.scale *= wanted / look.zoom;

        let is_narrow = window.width < look.px(560.0);
        let side = look
            .px(if is_narrow { 104.0 } else { 170.0 })
            .min(window.width / 3.4);
        let needed = 3.0 * side + look.px(60.0);
        let pile = Size::new(258.0, 245.0) * places.pile_unit;
        let (top, bottom) = (places.header * 1.8, places.header);
        let mut around = Padding::ZERO.top(top).bottom(bottom);
        let mut has_pile = true;
        if (window.width - needed) / 2.0 < pile.width {
            if window.width - pile.width >= needed {
                around.right = pile.width;
            } else if window.height - pile.height - top >= look.px(260.0) {
                around.bottom = pile.height;
            } else {
                has_pile = false;
            }
        }
        // The lines of the first start are wider than the three buttons.
        let beside = if has_pile && around.bottom == bottom && around.right == 0.0 {
            2.0 * pile.width
        } else {
            around.right
        };
        Self {
            look,
            is_narrow,
            side,
            width: window.width - beside - 32.0,
            height: window.height - around.top - around.bottom,
            around,
            has_pile,
            pile_unit: places.pile_unit,
        }
    }

    /// Whether the photos can spread at the bottom of the window without
    /// covering the three buttons, or what is said with them.
    pub fn has_free_row(&self, app: &App) -> bool {
        let says_more = is_welcoming(app)
            || app.cannot_capture.is_some()
            || matches!(&app.stage, Stage::Home { problem: Some(_) });
        // The largest button, its name and its key, around the middle.
        let half = self.look.px(166.0) / 2.0;
        let end = self.around.top + self.height / 2.0 + half;
        let row = (ROW + CARD.height / 2.0 + 14.0) * self.pile_unit;
        !says_more && end < self.around.top + self.height + self.around.bottom - row
    }
}

fn labelled<'a>(
    look: &Look,
    disc: Element<'a, Message>,
    label: &str,
    key: &str,
    width: f32,
) -> Element<'a, Message> {
    column![
        disc,
        space().height(look.px(4.0)),
        bold(look, label, 14.0, look.heading).align_x(Horizontal::Center),
        words(look, key, 12.0, look.muted).align_x(Horizontal::Center),
    ]
    .spacing(look.px(4.0))
    .align_x(Horizontal::Center)
    .width(width)
    .into()
}

/// A round button: the shutter of a camera, or a symbol in a disc.
fn round<'a>(look: &Look, size: f32, icon: Option<Icon>) -> Press<'a, Message> {
    let look = *look;
    Press::new(space(), move |frame: &mut Frame, status: Status| {
        let middle = frame.center();
        let radius = frame.width() / 2.0;
        let pushed = if status.pressed {
            0.93
        } else {
            1.0 + 0.05 * status.hover
        };
        match icon {
            None => {
                let (ring, fill) = if status.disabled {
                    (look.line, look.line)
                } else {
                    (look.heading, look.accent)
                };
                let line = Stroke::default().with_color(ring).with_width(radius * 0.09);
                frame.stroke(&Path::circle(middle, radius * 0.88), line);
                frame.fill(&Path::circle(middle, radius * 0.7 * pushed), fill);
            }
            Some(icon) => {
                let fill = mix(look.ground, look.accent, 0.14 + 0.12 * status.hover);
                frame.fill(&Path::circle(middle, radius * 0.92 * pushed), fill);
                let unit = radius / 26.0;
                icons::draw(frame, &look, icon, middle, unit, look.heading);
            }
        }
        if status.focused {
            glass::ring(frame, look.heading, radius);
        }
    })
    .width(size)
    .height(size)
}

/// The lines that put Photogenic on the Print key.
fn welcome<'a>(app: &App, look: &Look, width: f32) -> Element<'a, Message> {
    let first = shortcuts::first(&app.shortcuts());
    let (copy, close) = if app.has_copied_lines {
        ("shortcuts_copied", "welcome_done")
    } else {
        ("shortcuts_copy", "welcome_close")
    };
    let lines = container(
        text(first.clone())
            .size(look.sz(11.0))
            .font(look.typo.regular)
            .color(look.glass_ink),
    )
    .padding(look.px(12.0))
    .width(Length::Fill)
    .style({
        let look = *look;
        move |_theme| container::Style {
            background: Some(look.glass_ink.scale_alpha(0.08).into()),
            border: border::rounded(look.px(8.0)),
            ..container::Style::default()
        }
    });
    let content = column![
        bold(look, t("welcome_title"), 14.0, look.glass_ink),
        words(look, where_to_paste(app.desktop), 12.0, look.glass_muted),
        lines,
        row![
            glass::button(
                look,
                t(copy),
                glass::Weight::Main,
                Message::CopyShortcuts(first)
            ),
            glass::button(
                look,
                t("welcome_others"),
                glass::Weight::Other,
                Message::ShowKeys
            ),
            glass::button(look, t(close), glass::Weight::Other, Message::Welcomed),
        ]
        .spacing(look.px(8.0))
        .wrap()
        .vertical_spacing(look.px(8.0)),
    ]
    .spacing(look.px(9.0));
    glass::panel(look, content)
        .padding(look.px(18.0))
        .width(look.px(640.0).min(width))
        .into()
}

/// Where the lines go, and what to do after that.
pub fn where_to_paste(desktop: Desktop) -> String {
    let Some(path) = desktop.configuration() else {
        return t("welcome_detail_other").to_string();
    };
    let key = match desktop {
        Desktop::Sway => "welcome_detail_sway",
        Desktop::Niri => "welcome_detail_niri",
        _ => "welcome_detail",
    };
    t_with(key, &[("path", path)])
}

/// A few words that can be pressed.
pub fn quiet<'a>(look: &Look, label: &str) -> Press<'a, Message> {
    let look = *look;
    Press::new(
        words(&look, label, 13.0, look.heading),
        move |frame: &mut Frame, status: Status| {
            let nothing = Color {
                a: 0.0,
                ..look.accent
            };
            let resting = mix(nothing, look.accent, 0.14);
            glass::rounded(frame, &status, resting, look.accent, look.heading);
        },
    )
    .padding(Padding::from([look.px(9.0), look.px(16.0)]))
}
