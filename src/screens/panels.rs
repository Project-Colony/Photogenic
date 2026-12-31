//! What comes over the picture for a moment: help, a question, a message, and
//! the two labels of the choice of a region.

use super::places::Places;
use super::{bar, command, questions, shifted};
use crate::app;
use crate::app::choosing::Choosing;
use crate::app::desk::Desk;
use crate::app::{Action, App, Message, Notice, Sheet, Stage};
use crate::engine::document::cuts::Axis;
use crate::engine::document::object::Shape;
use crate::engine::geometry::Frame;
use crate::i18n::{t, t_with};
use crate::on_screen::IS_HERE;
use crate::ui::glass::{bold, panel, words};
use crate::ui::{Look, Press, Status, glass};
use iced::alignment::{Horizontal, Vertical};
use iced::widget::canvas::Frame as Drawing;
use iced::widget::{
    Column, column, container, mouse_area, pin, row, scrollable, space, text, text_input, tooltip,
};
use iced::{Element, Length, Padding, Point, Rectangle, Size};

pub fn sheet<'a>(
    app: &'a App,
    sheet: &Sheet,
    look: &Look,
    places: &Places,
) -> Element<'a, Message> {
    match (sheet, app.desk()) {
        (Sheet::Colours, Some(desk)) => bar::colours(desk.editor.ink(), look, places),
        (Sheet::Variants, Some(desk)) => bar::variants(desk, look, places),
        (Sheet::Endings, Some(_)) => bar::endings(look, places),
        (Sheet::Question(after), _) => questions::about_work(app, after, look, places),
        (Sheet::Leftover(leftover), _) => questions::about_the_first(leftover, look, places),
        (Sheet::Bin(photos), _) => questions::about_the_bin(photos, look, places),
        (Sheet::Photo, _) => questions::as_photo(app, look, places),
        (Sheet::Help, _) => help(app, look, places),
        (Sheet::Menu(at), Some(desk)) => menu(desk, *at, look, places),
        _ => space().into(),
    }
}

/// The window behind takes nothing while an answer is awaited.
pub fn over_everything<'a>(content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    let layer = container(content)
        .center(Length::Fill)
        .padding(16)
        .style(|_theme| container::background(iced::Color::BLACK.scale_alpha(0.45)));
    mouse_area(layer)
        .interaction(iced::mouse::Interaction::Idle)
        .on_press(Message::CloseSheet)
        .into()
}

fn kept<'a>(content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    iced::widget::opaque(content)
}

/// Without the keys of what this system does not have.
fn here(lines: Vec<(String, &'static str)>) -> Vec<(String, &'static str)> {
    let is_here = |(_, does): &(String, &'static str)| IS_HERE || *does != "help_keep";
    lines.into_iter().filter(is_here).collect()
}

/// Keys that go together: the name of the group, then what to press and what
/// happens.
pub struct Keys {
    pub title: &'static str,
    pub lines: Vec<(String, &'static str)>,
}

pub fn keys_of_the_editor() -> [Keys; 5] {
    [
        Keys {
            title: "help_draw",
            lines: vec![
                ("1 - 7".to_string(), "help_tools"),
                (t("key_same").to_string(), "help_variants"),
                (t("key_shift").to_string(), "help_shift"),
                (t("key_alt").to_string(), "help_alt"),
                (t("key_double_click").to_string(), "help_double_click"),
                (t("key_badge").to_string(), "help_badge"),
                (t("key_click_badge").to_string(), "help_click_badge"),
                (t("key_wheel_over").to_string(), "help_wheel"),
                (t("key_thickness").to_string(), "help_thickness"),
                (command("key_z"), "help_undo"),
                (shifted("key_z"), "help_redo"),
                (t("key_right_click").to_string(), "help_menu"),
            ],
        },
        Keys {
            title: "help_select",
            lines: vec![
                (shift_and("key_click"), "help_select_more"),
                (command("key_a"), "help_select_all"),
                (command("key_d"), "help_duplicate"),
                (t("key_order").to_string(), "help_order"),
                (t("key_arrows").to_string(), "help_arrows"),
                (t("key_space").to_string(), "help_space"),
                (t("key_delete").to_string(), "help_delete"),
            ],
        },
        Keys {
            title: "help_end",
            lines: vec![
                (t("key_enter").to_string(), "help_done"),
                (t("key_alt_enter").to_string(), "help_as_photo"),
                (command("key_c"), "help_copy"),
                (shifted("key_c"), "help_copy_file"),
                (command("key_s"), "help_save"),
                (shifted("key_s"), "help_save_as"),
                (t("key_escape").to_string(), "help_escape"),
                (command("key_w"), "help_close"),
            ],
        },
        Keys {
            title: "help_view",
            lines: vec![
                (command("key_wheel"), "help_zoom"),
                (command("key_plus_minus"), "help_zoom_middle"),
                (
                    format!("{}, {}", command("key_zero"), command("key_one")),
                    "help_fit",
                ),
                (t("key_middle").to_string(), "help_pan"),
                (t("key_pages_ends").to_string(), "help_pages"),
                ("H".to_string(), "help_hide"),
                ("F11".to_string(), "help_full"),
            ],
        },
        Keys {
            title: "help_program",
            lines: here(vec![
                (command("key_o"), "help_open"),
                (command("key_v"), "help_paste"),
                (t("key_g").to_string(), "help_album"),
                (t("key_p_on_photo").to_string(), "help_keep"),
                (command("key_comma"), "help_preferences"),
                (t("key_tab").to_string(), "help_tab"),
                ("F1".to_string(), "help_keys"),
            ]),
        },
    ]
}

fn keys_of_the_first_screen(can_capture: bool) -> Keys {
    let capture = can_capture.then(|| (command("key_n"), "help_capture"));
    let others = vec![
        (t("key_g").to_string(), "help_album"),
        (command("key_o"), "help_open"),
        (command("key_v"), "help_paste"),
        (command("key_comma"), "help_preferences"),
        (t("key_tab").to_string(), "help_tab"),
        ("F11".to_string(), "help_full"),
        (t("key_escape").to_string(), "help_close"),
    ];
    Keys {
        title: "help_program",
        lines: capture.into_iter().chain(others).collect(),
    }
}

/// Finding photos, choosing them, and what can be done with them.
pub fn keys_of_the_table() -> [Keys; 3] {
    [
        Keys {
            title: "help_find",
            lines: vec![
                (t("key_arrows").to_string(), "help_table_arrows"),
                (t("key_pages").to_string(), "help_table_pages"),
                (t("key_ends").to_string(), "help_table_ends"),
                (t("key_type").to_string(), "help_table_type"),
                (command("key_f"), "help_table_search"),
            ],
        },
        Keys {
            title: "help_choose",
            lines: vec![
                (t("key_space").to_string(), "help_table_space"),
                (
                    format!("{}, {}", command("key_a_click"), shift_and("key_click")),
                    "help_table_more",
                ),
                (shift_and("key_arrows"), "help_table_extend"),
                (command("key_a"), "help_select_all"),
                (t("key_escape").to_string(), "help_table_escape"),
            ],
        },
        Keys {
            title: "help_photos",
            lines: here(vec![
                (t("key_enter").to_string(), "help_table_open"),
                (t("key_c").to_string(), "help_table_copy"),
                (shifted("key_c"), "help_table_copy_files"),
                (t("key_p").to_string(), "help_keep"),
                (t("key_delete").to_string(), "help_table_bin"),
                (command("key_z"), "help_table_back"),
                (command("key_n"), "help_capture"),
            ]),
        },
    ]
}

/// What to take, how to adjust it, and the other ways to take something.
/// `screens` is how many there are.
pub fn keys_of_the_choice(knows_windows: bool, screens: usize) -> [Keys; 3] {
    let mut choose = vec![(t("choice_drag").to_string(), "choice_region")];
    let mut take = Vec::new();
    if knows_windows {
        choose.push((t("choice_click").to_string(), "choice_window"));
        choose.push((t("key_tab").to_string(), "help_choice_tab"));
        take.push((t("key_w").to_string(), "help_choice_alone"));
        take.push((t("key_shift_w").to_string(), "help_choice_glass"));
    }
    choose.push((t("key_enter").to_string(), "choice_screen"));
    if screens > 1 {
        choose.push((t("key_m").to_string(), "choice_next_screen"));
    }
    choose.push((t("key_escape").to_string(), "choice_cancel"));
    take.push((t("key_s").to_string(), "help_choice_scroll"));
    take.push((t("key_r").to_string(), "help_choice_again"));
    take.push((t("key_d").to_string(), "help_choice_later"));
    let adjust = vec![
        (t("key_digits").to_string(), "help_choice_size"),
        (t("key_shift").to_string(), "help_choice_shift"),
        (t("key_alt").to_string(), "help_choice_alt"),
        (t("key_space").to_string(), "help_choice_carry"),
        (t("key_c").to_string(), "help_choice_colour"),
    ];
    [
        Keys {
            title: "help_choice",
            lines: choose,
        },
        Keys {
            title: "help_adjust",
            lines: adjust,
        },
        Keys {
            title: "help_take",
            lines: take,
        },
    ]
}

/// Without a mouse.
pub fn keys_of_the_cross() -> Keys {
    Keys {
        title: "help_cross",
        lines: vec![
            (t("key_arrows").to_string(), "help_choice_arrows"),
            (shift_and("key_arrows"), "help_choice_far"),
            (t("key_enter").to_string(), "help_choice_space"),
        ],
    }
}

fn shift_and(key: &str) -> String {
    format!("{}+{}", t("key_shift"), t(key).to_lowercase())
}

fn help<'a>(app: &App, look: &Look, places: &Places) -> Element<'a, Message> {
    let line = |(key, does): (String, &'static str)| -> Element<'a, Message> {
        row![
            words(look, key, 12.0, look.glass_ink)
                .font(look.typo.bold)
                .width(look.px(128.0)),
            words(look, t(does), 12.0, look.glass_muted).width(Length::Fill),
        ]
        .spacing(look.px(8.0))
        .into()
    };
    let group = |keys: Keys| -> Element<'a, Message> {
        let title = bold(look, t(keys.title), 13.0, look.accent_on_glass);
        column![title]
            .extend(keys.lines.into_iter().map(line))
            .spacing(look.px(5.0))
            .into()
    };
    let groups =
        |keys: Vec<Keys>| Column::with_children(keys.into_iter().map(group)).spacing(look.px(14.0));
    let is_wide = places.window.width > look.px(900.0);
    let in_columns = |columns: Vec<Vec<Keys>>| {
        let width = 90.0 + 350.0 * columns.len() as f32;
        let columns = columns.into_iter().map(|keys| groups(keys).into());
        (row(columns).spacing(look.px(24.0)).into(), width)
    };
    let (lists, width): (Element<'a, Message>, f32) = match &app.stage {
        _ if app.is_at_table() => {
            let [find, choose, act] = keys_of_the_table();
            if is_wide {
                in_columns(vec![vec![find], vec![choose], vec![act]])
            } else {
                (groups(vec![find, choose, act]).into(), 500.0)
            }
        }
        Stage::Home { .. } => {
            let keys = keys_of_the_first_screen(app.cannot_capture.is_none());
            (group(keys), 460.0)
        }
        Stage::Choosing(choosing) => {
            let [choose, adjust, take] =
                keys_of_the_choice(choosing.knows_windows(), choosing.screens());
            let cross = keys_of_the_cross();
            if is_wide {
                in_columns(vec![vec![choose, cross], vec![adjust, take]])
            } else {
                (groups(vec![choose, adjust, take, cross]).into(), 500.0)
            }
        }
        Stage::Editing(_) if is_wide => {
            let [draw, select, end, view, program] = keys_of_the_editor();
            // The three of them are whole in the window of the design.
            if places.window.width > look.px(1100.0) {
                in_columns(vec![vec![draw], vec![select, program], vec![end, view]])
            } else {
                in_columns(vec![vec![draw, select], vec![end, view, program]])
            }
        }
        Stage::Editing(_) => (groups(keys_of_the_editor().into()).into(), 460.0),
    };
    let title = row![
        bold(look, t("help_title"), 16.0, look.glass_ink),
        space().width(Length::Fill),
        words(look, t("key_escape"), 12.0, look.glass_muted),
        glass::cross(look, look.glass_ink, Message::CloseSheet),
    ]
    .spacing(look.px(8.0))
    .align_y(Vertical::Center);
    let content = column![
        title,
        scrollable(container(lists).padding(Padding::ZERO.right(look.px(14.0)))),
    ]
    .spacing(look.px(12.0));
    over_everything(kept(
        panel(look, content)
            .padding(look.px(22.0))
            .max_width(look.px(width).min(places.window.width - 32.0)),
    ))
}

/// What the bar has no room for, where the picture was clicked.
fn menu<'a>(desk: &Desk, at: Point, look: &Look, places: &Places) -> Element<'a, Message> {
    let document = desk.editor.document();
    let act = |is_possible: bool, action| is_possible.then_some(Message::Act(action));
    let mut lines = vec![
        (
            "menu_undo",
            command("key_z"),
            act(document.can_undo(), Action::Undo),
        ),
        (
            "menu_redo",
            shifted("key_z"),
            act(document.can_redo(), Action::Redo),
        ),
    ];
    if desk.editor.selection().next().is_some() {
        lines.extend(
            [
                ("menu_duplicate", command("key_d"), Action::Duplicate),
                (
                    "menu_forward",
                    t("key_page_up").to_string(),
                    Action::Reorder(true),
                ),
                (
                    "menu_back",
                    t("key_page_down").to_string(),
                    Action::Reorder(false),
                ),
                ("menu_delete", t("key_delete").to_string(), Action::Delete),
            ]
            .map(|(name, key, action)| (name, key, act(true, action))),
        );
    }
    lines.push((
        "photos_all",
        t("key_g").to_string(),
        Some(Message::Act(Action::Album)),
    ));
    lines.push((
        "help_title",
        "F1".to_string(),
        Some(Message::Act(Action::Help)),
    ));
    lines.push((
        "settings_close",
        t("key_escape").to_string(),
        Some(Message::Act(Action::Close)),
    ));

    let margin = look.px(8.0);
    let width = look.px(290.0).min(places.window.width - 40.0);
    // The height of a line is the one of its words and of the space around.
    let height = lines.len() as f32 * (look.sz(13.0) * 1.3 + look.px(18.0));
    let size = Size::new(width + 2.0 * margin, height + 2.0 * margin);
    let lines = lines
        .into_iter()
        .map(|(name, key, message)| glass::menu_line(look, t(name), &key, message, width).into());
    let at = Point::new(
        at.x.min(places.window.width - size.width - 4.0).max(4.0),
        at.y.min(places.window.height - size.height - 4.0).max(4.0),
    );
    let menu = panel(look, Column::with_children(lines)).padding(margin);
    pin(kept(menu)).position(at).into()
}

/// The first text of a picture says how it ends: Enter is a new line.
pub fn how_to_end_a_text<'a>(desk: &Desk, look: &Look, places: &Places) -> Element<'a, Message> {
    let texts = desk.editor.document().objects().iter();
    let texts = texts.filter(|object| matches!(object.shape, Shape::Text(_)));
    let Some(typing) = desk.typing().filter(|_| texts.count() == 1) else {
        return space().into();
    };
    let words = words(look, t("text_ends"), 12.0, look.glass_ink);
    let label = panel(look, words).padding(Padding::from([look.px(6.0), look.px(12.0)]));
    let letters = t("text_ends").chars().count() as f32 * look.sz(12.0) * 0.62;
    let size = Size::new(letters + look.px(24.0), look.sz(12.0) * 1.3 + look.px(12.0));
    let text = Rectangle::new(typing.at, Size::new(typing.width, typing.height));
    pin(label)
        .position(beside_a_text(text, size, places))
        .into()
}

/// Under the text, or above it where the bar or the photos would hide a label
/// of this size, or else beside the photos.
fn beside_a_text(text: Rectangle, size: Size, places: &Places) -> Point {
    const GAP: f32 = 10.0;
    let photos = places.shows_pile.then(|| places.pile());
    let hidden_by = |corner: Point| {
        let label = Rectangle::new(corner, size);
        photos.filter(|photos| label.intersects(photos))
    };
    let end = places.window.height - places.above_bar(0.0);
    let last = (places.window.width - size.width - 4.0).max(4.0);
    let x = text.x.clamp(4.0, last);
    let below = Point::new(x, text.y + text.height + GAP);
    let above = Point::new(x, (text.y - size.height - GAP).max(4.0));
    if below.y + size.height < end && hidden_by(below).is_none() {
        return below;
    }
    match hidden_by(above) {
        Some(photos) => Point::new((photos.x - size.width).max(4.0), above.y),
        None => above,
    }
}

/// A pill in the middle of the window, `bottom` points above its end.
/// In the middle of the first `room` of the window, and at most so wide.
fn pill<'a>(
    look: &Look,
    content: impl Into<Element<'a, Message>>,
    bottom: f32,
    room: f32,
    most: f32,
) -> Element<'a, Message> {
    let pill = panel(look, content)
        .padding(Padding::from([look.px(11.0), look.px(20.0)]))
        .max_width(most.min(room - 24.0));
    container(pill)
        .width(room)
        .height(Length::Fill)
        .align_x(Horizontal::Center)
        .align_y(Vertical::Bottom)
        .padding(Padding::ZERO.bottom(bottom))
        .into()
}

/// A message above the bar. `paper` is the small view, which stays in sight.
pub fn notice<'a>(
    notice: &Notice,
    bottom: f32,
    paper: Option<Rectangle>,
    look: &Look,
    places: &Places,
) -> Element<'a, Message> {
    let sentence = text(notice.text.clone())
        .size(look.sz(13.0))
        .font(look.typo.regular)
        .color(if notice.is_problem {
            look.glass_error
        } else {
            look.glass_ink
        });
    let close = glass::cross(look, look.glass_muted, Message::DismissNotice);
    let content = row![
        container(sentence).max_width(notice_width(look, places)),
        close
    ]
    .spacing(look.px(10.0))
    .align_y(Vertical::Center);
    let (room, most) = paper.map_or((places.window.width, places.window.width), |paper| {
        places.beside_the_small_view(paper, look.px(420.0))
    });
    pill(look, content, bottom, room, most)
}

pub fn opening<'a>(look: &Look, places: &Places) -> Element<'a, Message> {
    let sentence = words(look, t("opening"), 14.0, look.glass_ink);
    container(panel(look, sentence).padding(Padding::from([look.px(12.0), look.px(22.0)])))
        .center_x(Length::Fill)
        .center_y(places.window.height)
        .into()
}

/// The size of the region that is being chosen, where the editor has the one of
/// the picture. A click on it opens a field.
pub fn size_of_choice<'a>(
    choosing: &'a Choosing,
    look: &Look,
    places: &Places,
) -> Element<'a, Message> {
    let is_said_by_the_loupe = choosing.is_drawing() && choosing.loupe(places.window).is_some();
    if choosing.field.is_none() && is_said_by_the_loupe {
        return space().into();
    }
    let size = size_of(choosing.frame());
    let (width, height) = label_size(12.0, look);
    let left = |width: f32| {
        let x = places.window.width - places.header_side - width;
        Point::new(x.max(8.0), (places.header - height / 2.0).max(8.0))
    };
    let Some(field) = &choosing.field else {
        let look = *look;
        let ink = if choosing.has_shape() {
            look.accent_on_glass
        } else {
            look.glass_ink
        };
        let label = Press::new(
            words(&look, size, 13.0, ink),
            move |frame: &mut Drawing, status: Status| {
                glass::rounded(frame, &status, look.glass, look.glass_ink, look.glass_ink);
            },
        )
        .width(width)
        .height(height)
        .align(Horizontal::Center, Vertical::Center)
        .on_press(Message::OpenSize);
        let (name, keys) = (t("size_field"), t("key_digits"));
        let label = glass::hint(&look, label, name, keys, tooltip::Position::Bottom);
        return pin(label).position(left(width)).into();
    };

    let (ink, muted, accent) = (look.glass_ink, look.glass_muted, look.accent);
    let input = text_input("1280x720, 16:9", &field.text)
        .id(app::SIZE)
        .on_input(Message::TypeSize)
        .on_submit(Message::AcceptSize)
        .font(look.typo.regular)
        .size(look.sz(13.0))
        .padding(Padding::from([0.0, look.px(4.0)]))
        .style(move |_theme, _status| text_input::Style {
            background: iced::Color::TRANSPARENT.into(),
            border: iced::border::rounded(0),
            icon: muted,
            placeholder: muted,
            value: ink,
            selection: accent.scale_alpha(0.6),
        });
    let width = look.px(190.0);
    let field_of_glass = panel(look, input)
        .center_y(height)
        .width(width)
        .padding(Padding::ZERO.horizontal(look.px(12.0)));
    let mut content = column![field_of_glass].spacing(look.px(6.0));
    if field.is_refused {
        let limits = choosing.limits();
        let most = [
            ("width", &*limits.width.to_string()),
            ("height", &*limits.height.to_string()),
        ];
        let sentence = words(look, t_with("size_refused", &most), 12.0, look.glass_error);
        let sentence = panel(look, sentence).padding([look.px(8.0), look.px(12.0)]);
        content = content.push(sentence.width(width));
    }
    pin(content.width(width)).position(left(width)).into()
}

fn size_of(frame: Frame) -> String {
    let (width, height) = (frame.width.to_string(), frame.height.to_string());
    t_with("size", &[("width", &width), ("height", &height)])
}

/// The space of a label with so many letters.
fn label_size(letters: f32, look: &Look) -> (f32, f32) {
    (
        letters * look.sz(13.0) * 0.66 + look.px(24.0),
        look.sz(13.0) * 1.3 + look.px(12.0),
    )
}

/// The size of the crop while it is dragged: the one at the top of the window
/// steps aside for the pointer.
pub fn size_of_crop<'a>(desk: &Desk, look: &Look, places: &Places) -> Element<'a, Message> {
    let frame = desk.editor.document().visible();
    let lit = desk.table.view.frame_to_window(frame);
    let size = size_of(frame);
    let (width, height) = label_size(size.chars().count() as f32, look);
    let margin = 10.0;
    // Under the right corner of the frame, or inside it when that would be
    // under the bar.
    let end = places.window.height - places.above_bar(0.0) - margin;
    let below = lit.y + lit.height + margin;
    let right = lit.x + lit.width - width;
    let (x, y) = if below + height <= end {
        (right, below)
    } else {
        // Clear of the corner.
        let y = (lit.y + lit.height).min(end) - height - margin;
        (right - margin, y)
    };
    let x = x.clamp(margin, (places.window.width - width - margin).max(margin));
    let label = panel(look, words(look, size, 13.0, look.glass_ink))
        .center_x(width)
        .center_y(height);
    pin(label).position(Point::new(x, y.max(margin))).into()
}

/// How much of the picture the hand is taking out, beside the join.
pub fn size_of_cut<'a>(desk: &Desk, look: &Look, places: &Places) -> Option<Element<'a, Message>> {
    const APART: f32 = 22.0;
    let (axis, count, join) = desk.editor.closing()?;
    let key = match axis {
        Axis::Rows => "cut_rows",
        Axis::Columns => "cut_columns",
    };
    let sentence = t_with(key, &[("count", &count.to_string())]);
    let (width, height) = label_size(sentence.chars().count() as f32, look);
    let at = desk.table.view.to_window(join);
    let inside =
        |value: f32, size: f32, window: f32| value.clamp(8.0, (window - size - 8.0).max(8.0));
    let corner = Point::new(
        inside(at.x + APART, width, places.window.width),
        inside(at.y - height - APART, height, places.window.height),
    );
    let label = panel(look, words(look, sentence, 13.0, look.glass_ink))
        .center_x(width)
        .center_y(height);
    Some(pin(label).position(corner).into())
}

pub fn how_to_choose<'a>(
    app: &App,
    choosing: &Choosing,
    look: &Look,
    places: &Places,
) -> Element<'a, Message> {
    if choosing.is_drawing() || app.notice.is_some() || app.sheet.is_some() {
        return space().into();
    }
    let mut ways = Vec::new();
    if choosing.scrolls {
        ways.push(("scroll_title", "scroll_what"));
    }
    ways.push(("choice_drag", "choice_region"));
    if choosing.knows_windows() {
        ways.push(("choice_click", "choice_window"));
    }
    if choosing.window().is_some() && !choosing.scrolls {
        ways.push(("key_w", "choice_alone"));
    }
    ways.push(("key_enter", "choice_screen"));
    ways.push(if choosing.scrolls {
        ("key_s", "scroll_off")
    } else {
        ("key_s", "scroll_on")
    });
    if app.has_last_frame {
        ways.push(("key_r", "choice_again"));
    }
    if choosing.screens() > 1 {
        ways.push(("key_m", "choice_next_screen"));
    }
    ways.push(("key_d", "choice_later"));
    ways.push(("key_escape", "choice_cancel"));
    ways.push(("key_f1", "help_keys"));
    let (gap, line_gap) = (look.px(24.0), look.px(4.0));
    let inside = places.window.width - 24.0 - look.px(40.0);
    // As the row below wraps them.
    let mut lines = 1.0;
    let mut end = -gap;
    for (key, does) in &ways {
        let width = length_of(t(key), look) + look.px(8.0) + length_of(t(does), look);
        end += gap + width;
        if end > inside {
            (lines, end) = (lines + 1.0, width);
        }
    }
    let height = lines * (line_height(look) + line_gap) - line_gap + look.px(22.0);
    let ways = ways.into_iter().map(|(key, does)| {
        row![
            words(look, t(key), 13.0, look.glass_ink).font(look.typo.bold),
            words(look, t(does), 13.0, look.glass_muted),
        ]
        .spacing(look.px(8.0))
        .into()
    });
    let line = row(ways).spacing(gap).wrap().vertical_spacing(line_gap);
    let bottom = clear_of_the_edge(choosing, height, look, places);
    // The words give way to a hand that comes for what is under them.
    let row = places.window.height - bottom - height / 2.0;
    let is_near = |at: Point| (at.y - row).abs() < height / 2.0 + look.px(28.0);
    let loupe = choosing.loupe(places.window).map(|(place, _)| place);
    let is_under = |loupe: Rectangle| {
        let middle = loupe.y + loupe.height / 2.0;
        (middle - row).abs() < (loupe.height + height) / 2.0 + look.px(10.0)
    };
    if choosing.pointer().is_some_and(is_near) || loupe.is_some_and(is_under) {
        return space().into();
    }
    pill(look, line, bottom, places.window.width, places.window.width)
}

/// The width of words in the letters of the pills, which all have the same.
fn length_of(words: &str, look: &Look) -> f32 {
    words.chars().count() as f32 * look.sz(13.0) * 0.62
}

fn line_height(look: &Look) -> f32 {
    look.sz(13.0) * 1.3
}

/// Where a pill of this height goes during a choice, from the bottom of the
/// window. The user looks at the edge of the part that is lit, so the words go
/// under it, or well above.
fn clear_of_the_edge(choosing: &Choosing, height: f32, look: &Look, places: &Places) -> f32 {
    let usual = places.window.height - places.bar.y - places.bar.height;
    let gap = look.px(10.0);
    let lit = choosing.lit();
    let edge = places.window.height - lit.y - lit.height;
    if edge < usual - gap || edge > usual + height + gap {
        usual
    } else if edge >= height + 2.0 * gap {
        (edge - height) / 2.0
    } else {
        edge + height + 2.0 * gap
    }
}

/// Where a message goes during a choice: as the ways to choose, and to the top
/// when the hand or the loupe is there.
pub fn row_of_a_notice(notice: &Notice, choosing: &Choosing, look: &Look, places: &Places) -> f32 {
    let widest = notice_width(look, places);
    let mut size = Size::new(0.0, 0.0);
    for line in notice.text.lines() {
        let length = length_of(line, look);
        size.width = length.min(widest).max(size.width);
        size.height += (length / widest).ceil().max(1.0) * line_height(look);
    }
    // With the space around, and the cross that closes it.
    let size = size + Size::new(look.px(90.0), look.px(22.0));
    let bottom = clear_of_the_edge(choosing, size.height, look, places);
    let corner = Point::new(
        (places.window.width - size.width) / 2.0,
        places.window.height - bottom - size.height,
    );
    let words = Rectangle::new(corner, size).expand(look.px(10.0));
    let loupe = choosing.loupe(places.window).map(|(place, _)| place);
    let is_covered = loupe.is_some_and(|loupe| loupe.intersects(&words))
        || choosing.pointer().is_some_and(|at| words.contains(at));
    if is_covered {
        let top = places.under_header + look.px(10.0);
        (places.window.height - top - size.height).max(0.0)
    } else {
        bottom
    }
}

fn notice_width(look: &Look, places: &Places) -> f32 {
    (places.window.width - look.px(130.0)).min(look.px(760.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::tests::with_globals;
    use crate::ui::look::DRAWN_FOR;

    #[test]
    fn the_words_beside_a_text_are_never_under_the_photos() {
        with_globals(|| {
            let places = Places::new(DRAWN_FOR, &Look::current(DRAWN_FOR));
            let size = Size::new(270.0, 28.0);
            for (x, y) in (0..11).flat_map(|x| (1..11).map(move |y| (x, y))) {
                let corner = Point::new(100.0 * x as f32, 40.0 * y as f32);
                let text = Rectangle::new(corner, Size::new(150.0, 40.0));
                let label = Rectangle::new(beside_a_text(text, size, &places), size);
                assert!(!label.intersects(&places.pile()), "{text:?} {label:?}");
                assert!(!label.intersects(&places.bar), "{text:?} {label:?}");
                assert!(!label.intersects(&text), "{text:?} {label:?}");
            }
        });
    }
}
