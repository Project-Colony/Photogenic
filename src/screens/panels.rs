//! What comes over the picture for a moment: help, a question, a message, and
//! the two labels of the choice of a region.

use super::places::Places;
use super::{bar, command};
use crate::app::choosing::Choosing;
use crate::app::{After, App, Message, Notice, Sheet, Way};
use crate::i18n::{t, t_with};
use crate::ui::glass::{Weight, bold, button, panel, words};
use crate::ui::icons::{self, Icon};
use crate::ui::{Look, Press, Status, glass};
use iced::alignment::{Horizontal, Vertical};
use iced::widget::canvas::Frame;
use iced::widget::{Column, column, container, mouse_area, pin, row, scrollable, space, text};
use iced::{Element, Length, Padding, Point};

pub fn sheet<'a>(
    app: &'a App,
    sheet: &Sheet,
    look: &Look,
    places: &Places,
) -> Element<'a, Message> {
    match (sheet, app.desk()) {
        (Sheet::Colours, Some(desk)) => bar::colours(desk.editor.ink(), look, places),
        (Sheet::Endings, Some(_)) => bar::endings(look, places),
        (Sheet::Question(after), _) => question(app, after, look, places),
        (Sheet::Help, _) => help(look, places),
        _ => space().into(),
    }
}

/// The window behind takes nothing while an answer is awaited.
fn over_everything<'a>(content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    let layer = container(content)
        .center(Length::Fill)
        .padding(16)
        .style(|_theme| container::background(iced::Color::BLACK.scale_alpha(0.45)));
    mouse_area(layer)
        .interaction(iced::mouse::Interaction::Idle)
        .on_press(Message::CloseSheet)
        .into()
}

fn question<'a>(app: &App, after: &After, look: &Look, places: &Places) -> Element<'a, Message> {
    let (title, leave) = match after {
        After::Close | After::Stay => ("question_close", "question_close_anyway"),
        After::Open(_) | After::Show(_) => ("question_replace", "question_replace_anyway"),
    };
    let done = if app.prefs.captures.keep_files {
        "question_copy_and_save"
    } else {
        "question_copy"
    };
    let answers = row![
        button(
            look,
            t(done),
            Weight::Main,
            Message::Finish(Way::Done, after.clone()),
        ),
        button(
            look,
            t(leave),
            Weight::Other,
            Message::Discard(after.clone())
        ),
        button(look, t("question_back"), Weight::Other, Message::CloseSheet),
    ]
    .spacing(look.px(8.0))
    .wrap()
    .vertical_spacing(look.px(8.0));
    let content = column![
        bold(look, t(title), 16.0, look.glass_ink),
        words(look, t("question_detail"), 13.0, look.glass_muted),
        space().height(look.px(8.0)),
        answers,
    ]
    .spacing(look.px(8.0));
    // The panel keeps the clicks on it: only one beside it closes it.
    over_everything(kept(
        panel(look, content)
            .padding(look.px(24.0))
            .max_width(look.px(560.0).min(places.window.width - 32.0)),
    ))
}

fn kept<'a>(content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    iced::widget::opaque(content)
}

/// The keys of the editor, as pairs of string keys: what to press, what
/// happens.
pub fn keys() -> Vec<(String, &'static str)> {
    let shifted = |key| format!("{}+{}", command("key_shift"), t(key));
    vec![
        ("1 - 7".to_string(), "help_tools"),
        (t("key_enter").to_string(), "help_done"),
        (command("key_c"), "help_copy"),
        (command("key_s"), "help_save"),
        (shifted("key_s"), "help_save_as"),
        (command("key_z"), "help_undo"),
        (shifted("key_z"), "help_redo"),
        (t("key_arrows").to_string(), "help_arrows"),
        (t("key_space").to_string(), "help_space"),
        (t("key_delete").to_string(), "help_delete"),
        (t("key_shift").to_string(), "help_shift"),
        (t("key_thickness").to_string(), "help_thickness"),
        (command("key_wheel"), "help_zoom"),
        (
            format!("{}, {}", command("key_zero"), command("key_one")),
            "help_fit",
        ),
        (t("key_middle").to_string(), "help_pan"),
        ("H".to_string(), "help_hide"),
        (
            format!("{}, {}", command("key_o"), command("key_v")),
            "help_open",
        ),
        (t("key_tab").to_string(), "help_tab"),
        (t("key_escape").to_string(), "help_escape"),
        ("F11".to_string(), "help_full"),
    ]
}

fn help<'a>(look: &Look, places: &Places) -> Element<'a, Message> {
    let line = |(key, does): &(String, &'static str)| -> Element<'a, Message> {
        row![
            words(look, key.clone(), 12.0, look.glass_ink)
                .font(look.typo.bold)
                .width(look.px(130.0)),
            words(look, t(does), 12.0, look.glass_muted).width(Length::Fill),
        ]
        .spacing(look.px(10.0))
        .into()
    };
    let keys = keys();
    let wide = places.window.width > look.px(900.0);
    let lists: Element<'a, Message> = if wide {
        let (left, right) = keys.split_at(keys.len().div_ceil(2));
        let column = |keys: &[(String, &'static str)]| {
            Column::with_children(keys.iter().map(line)).spacing(look.px(8.0))
        };
        row![column(left), column(right)]
            .spacing(look.px(32.0))
            .into()
    } else {
        Column::with_children(keys.iter().map(line))
            .spacing(look.px(8.0))
            .into()
    };
    let content = column![
        bold(look, t("help_title"), 16.0, look.glass_ink),
        scrollable(container(lists).padding(Padding::ZERO.right(look.px(10.0)))),
    ]
    .spacing(look.px(14.0));
    let width = if wide { 880.0 } else { 460.0 };
    over_everything(kept(
        panel(look, content)
            .padding(look.px(24.0))
            .max_width(look.px(width).min(places.window.width - 32.0)),
    ))
}

/// A pill at the place of the bar, or above it when the bar is there.
fn pill<'a>(
    look: &Look,
    content: impl Into<Element<'a, Message>>,
    bottom: f32,
    places: &Places,
) -> Element<'a, Message> {
    let pill = panel(look, content)
        .padding(Padding::from([look.px(11.0), look.px(20.0)]))
        .max_width(places.window.width - 24.0);
    container(pill)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Horizontal::Center)
        .align_y(Vertical::Bottom)
        .padding(Padding::ZERO.bottom(bottom))
        .into()
}

pub fn notice<'a>(notice: &Notice, look: &Look, places: &Places) -> Element<'a, Message> {
    let sentence = text(notice.text.clone())
        .size(look.sz(13.0))
        .font(look.typo.regular)
        .color(if notice.is_problem {
            look.glass_error
        } else {
            look.glass_ink
        });
    let look = *look;
    let close = Press::new(space(), move |frame: &mut Frame, status: Status| {
        let nothing = look.glass_ink.scale_alpha(0.0);
        glass::rounded(frame, &status, nothing, look.glass_ink, look.glass_ink);
        let unit = 0.7 * look.typo.scale;
        icons::draw(
            frame,
            &look,
            Icon::Cross,
            frame.center(),
            unit,
            look.glass_muted,
        );
    })
    .width(look.px(26.0))
    .height(look.px(26.0))
    .on_press(Message::DismissNotice);
    let content = row![
        container(sentence).max_width((places.window.width - look.px(130.0)).min(look.px(760.0))),
        close
    ]
    .spacing(look.px(10.0))
    .align_y(Vertical::Center);
    let bottom = places.window.height - places.bar.y + 14.0 * places.unit;
    pill(&look, content, bottom, places)
}

pub fn opening<'a>(look: &Look, places: &Places) -> Element<'a, Message> {
    let sentence = words(look, t("opening"), 14.0, look.glass_ink);
    container(panel(look, sentence).padding(Padding::from([look.px(12.0), look.px(22.0)])))
        .center_x(Length::Fill)
        .center_y(places.window.height)
        .into()
}

/// The size of what is lit, under its right corner or inside it when there is
/// no room.
pub fn size_of_choice<'a>(
    choosing: &Choosing,
    look: &Look,
    places: &Places,
) -> Element<'a, Message> {
    let frame = choosing.frame();
    let lit = choosing.table.view.frame_to_window(frame);
    let size = t_with(
        "size",
        &[
            ("width", &frame.width.to_string()),
            ("height", &frame.height.to_string()),
        ],
    );
    let letters = size.chars().count() as f32;
    let (width, height) = (
        letters * look.sz(13.0) * 0.66 + look.px(24.0),
        look.sz(13.0) * 1.3 + look.px(12.0),
    );
    let margin = 10.0;
    let is_everything =
        lit.width >= places.window.width - 1.0 && lit.height >= places.window.height - 1.0;
    let (x, y) = if is_everything {
        // Where the size is in the editor.
        let x = places.window.width - places.header_side - width;
        (x, places.header - height / 2.0)
    } else {
        let below = lit.y + lit.height + margin;
        let end = if choosing.is_dragging() {
            places.window.height - margin
        } else {
            // Above the sentence that says what to do.
            places.bar.y - margin
        };
        let inside = (lit.y + lit.height).min(end) - height - margin;
        let y = if below + height <= end { below } else { inside };
        (lit.x + lit.width - width, y)
    };
    let x = x.clamp(margin, (places.window.width - width - margin).max(margin));
    let label = panel(look, words(look, size, 13.0, look.glass_ink))
        .center_x(width)
        .center_y(height);
    pin(label).position(Point::new(x, y.max(margin))).into()
}

pub fn how_to_choose<'a>(
    choosing: &Choosing,
    look: &Look,
    places: &Places,
) -> Element<'a, Message> {
    if choosing.is_dragging() {
        return space().into();
    }
    let mut ways = vec![("choice_drag", "choice_region")];
    if choosing.knows_windows() {
        ways.push(("choice_click", "choice_window"));
    }
    ways.push(("key_enter", "choice_screen"));
    if choosing.has_other_screens() {
        ways.push(("key_m", "choice_next_screen"));
    }
    ways.push(("key_escape", "choice_cancel"));
    let ways = ways.into_iter().map(|(key, does)| {
        row![
            words(look, t(key), 13.0, look.glass_ink).font(look.typo.bold),
            words(look, t(does), 13.0, look.glass_muted),
        ]
        .spacing(look.px(8.0))
        .into()
    });
    let line = row(ways)
        .spacing(look.px(24.0))
        .wrap()
        .vertical_spacing(look.px(4.0));
    let bottom = places.window.height - places.bar.y - places.bar.height;
    pill(look, line, bottom, places)
}
