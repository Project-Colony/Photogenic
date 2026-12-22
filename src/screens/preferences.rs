//! The Preferences page: the categories of the Colony kit, then the captures
//! and the keys.

use super::panels::keys;
use crate::app::{App, Message, PAGE, Page};
use crate::i18n::{t, t_with};
use crate::logging;
use crate::preferences::{Captures, Language};
use crate::ui::look::{mix, typography};
use crate::ui::reach::Reach;
use crate::ui::{Look, Press, Status, glass};
use crate::{NAME, app};
use colony_ui::Typography;
use colony_ui::theme::Palette;
use colony_ui::widgets::{self, ABOUT_CATEGORY, PreferencesView, STANDARD_CATEGORIES};
use iced::alignment::Vertical;
use iced::widget::canvas::{Frame, Path};
use iced::widget::{Column, Row, column, container, row, scrollable, space, text};
use iced::{Element, Length, Padding, Point, Size, border};
use std::path::PathBuf;

const LANGUAGE_SECTION: &str = "language";

/// The program's own categories, after the ones of the kit.
const CAPTURES_CATEGORY: usize = 3;
pub const KEYS_CATEGORY: usize = 4;

pub fn view<'a>(app: &'a App, look: &Look) -> Element<'a, Message> {
    static CLOSED: std::sync::LazyLock<Page> = std::sync::LazyLock::new(Page::default);
    let page = app.page.as_ref().unwrap_or(&CLOSED);
    // The page has the sizes of the kit, whatever the window.
    let typo = typography();
    let look = Look { typo, ..*look };
    let kit = PreferencesView::new(
        typo,
        &app.prefs.standard,
        &page.expanded,
        Message::Preference,
        Message::ToggleSection,
    );
    let content: Element<'a, Message> = match page.category {
        0 => kit.general().push(language(app, page, &typo)).into(),
        1 => kit.appearance().into(),
        2 => kit.accessibility().into(),
        CAPTURES_CATEGORY => captures(app, &look),
        KEYS_CATEGORY => shortcuts_page(app, &look),
        _ => about(app, &typo).into(),
    };
    let labels: Vec<&'static str> = STANDARD_CATEGORIES
        .iter()
        .map(|key| t(key))
        .chain([
            t("preferences_cat_captures"),
            t("preferences_cat_keys"),
            t(ABOUT_CATEGORY),
        ])
        .collect();

    let content = scrollable(
        container(Reach::new(content, &look)).padding(Padding::ZERO.right(18.0).bottom(24.0)),
    )
    .id(PAGE)
    .width(Length::Fill)
    .height(Length::Fill);
    let is_narrow = app.window.width < 640.0 * typo.scale;
    let body: Element<'a, Message> = if is_narrow {
        let categories = labels.iter().enumerate().map(|(index, label)| {
            category(
                &look,
                label,
                index == page.category,
                Message::Category(index),
            )
        });
        column![Row::with_children(categories).spacing(4).wrap(), content]
            .spacing(16)
            .into()
    } else {
        let categories = widgets::category_list(&typo, labels, page.category, Message::Category);
        row![Reach::new(categories, &look), content].into()
    };

    // The name stays where it was: it closes the page too.
    let name = widgets::identity_button(&typo, NAME, 22, true, Message::TogglePreferences);
    let header = widgets::preferences_header(&typo, Message::TogglePreferences);
    let mut page = column![
        Reach::new(container(name).width(Length::Shrink), &look),
        Reach::new(header, &look),
        body
    ]
    .spacing(16)
    .padding(if is_narrow { [16, 18] } else { [24, 34] })
    .max_width(1240)
    .height(Length::Fill);
    if let Some(notice) = &app.notice {
        page = page.push(widgets::toast(&typo, &notice.text, Message::DismissNotice));
    }
    let ground = look.ground;
    container(page)
        .center_x(Length::Fill)
        .height(Length::Fill)
        .style(move |_theme| container::background(ground))
        .into()
}

fn category<'a>(
    look: &Look,
    label: &str,
    is_chosen: bool,
    message: Message,
) -> Element<'a, Message> {
    let look = *look;
    let (fill, ink) = if is_chosen {
        (look.accent, look.accent_ink)
    } else {
        (mix(look.ground, look.accent, 0.1), look.heading)
    };
    let label = glass::words(&look, label, 13.0, ink);
    Press::new(label, move |frame: &mut Frame, status: Status| {
        glass::rounded(frame, &status, fill, ink, look.heading);
    })
    .padding([7, 13])
    .on_press(message)
    .into()
}

fn language<'a>(app: &App, page: &Page, typo: &Typography) -> Element<'a, Message> {
    let options = Language::ALL.map(|choice| (choice, t(choice.label_key()).to_string()));
    let list = widgets::dropdown(typo, options, &app.prefs.language, Message::Language);
    let content = column![
        widgets::section_description(typo, t("preferences_language_desc")),
        widgets::setting_row(
            typo,
            t("preferences_language"),
            t("preferences_language_auto_desc"),
            list,
        ),
    ];
    widgets::collapsible_section(
        typo,
        t("preferences_section_language"),
        page.expanded.contains(LANGUAGE_SECTION),
        Message::ToggleSection(LANGUAGE_SECTION),
        content.into(),
    )
}

fn captures<'a>(app: &App, look: &Look) -> Element<'a, Message> {
    let captures = &app.prefs.captures;
    let folder = captures.folder().map_or_else(
        || t("save_no_folder").to_string(),
        |folder| app::short(&folder),
    );
    let action = |label: &str, message: Message| -> Element<'a, Message> {
        let look = *look;
        let fill = mix(look.ground, look.accent, 0.14);
        let label = glass::words(&look, label, 13.0, look.heading);
        Press::new(label, move |frame: &mut Frame, status: Status| {
            glass::rounded(frame, &status, fill, look.accent, look.heading);
        })
        .padding([8, 14])
        .on_press(message)
        .into()
    };
    let mut folder_actions = row![
        action(t("folder_pick"), Message::PickFolder),
        action(t("folder_show"), Message::ShowFolder),
    ]
    .spacing(8);
    if captures.folder.is_some() {
        let usual = Captures {
            folder: None,
            ..captures.clone()
        };
        folder_actions = folder_actions.push(action(t("folder_usual"), Message::Captures(usual)));
    }

    let changed = |change: fn(&mut Captures)| {
        let mut captures = captures.clone();
        change(&mut captures);
        Message::Captures(captures)
    };
    let toggles = [
        (
            "captures_keep",
            "captures_keep_desc",
            captures.keep_files,
            changed(|captures| captures.keep_files = !captures.keep_files),
        ),
        (
            "captures_pointer",
            "captures_pointer_desc",
            captures.with_pointer,
            changed(|captures| captures.with_pointer = !captures.with_pointer),
        ),
        (
            "captures_last",
            "captures_last_desc",
            captures.show_last,
            changed(|captures| captures.show_last = !captures.show_last),
        ),
    ]
    .map(|(title, detail, is_on, message)| switch(look, t(title), t(detail), is_on, message));

    widgets::category_heading(
        &look.typo,
        t("preferences_cat_captures"),
        t("captures_desc"),
    )
    .push(glass::bold(look, t("folder_title"), 13.0, look.heading))
    .push(glass::words(look, folder, 13.0, look.muted))
    .push(space().height(4))
    .push(folder_actions.wrap())
    .push(space().height(10))
    .push(column(toggles).spacing(4))
    .into()
}

/// A setting that is on or off. The whole line can be pressed.
fn switch<'a>(
    look: &Look,
    title: &str,
    detail: &str,
    is_on: bool,
    message: Message,
) -> Element<'a, Message> {
    let track = Size::new(look.px(38.0), look.px(22.0));
    let words = column![
        glass::words(look, title, 13.0, look.heading),
        glass::words(look, detail, 12.0, look.muted),
    ]
    .spacing(3)
    .width(Length::Fill);
    let line = row![words, space().width(track.width)]
        .spacing(16)
        .align_y(Vertical::Center);
    let look = *look;
    Press::new(line, move |frame: &mut Frame, status: Status| {
        let hover = mix(look.ground, look.accent, 0.1 * status.hover);
        let area = Path::rounded_rectangle(Point::ORIGIN, frame.size(), border::radius(9));
        frame.fill(&area, hover);
        let at = Point::new(
            frame.width() - track.width - 10.0,
            (frame.height() - track.height) / 2.0,
        );
        let fill = if is_on {
            look.accent
        } else {
            mix(look.ground, look.muted, 0.55)
        };
        let radius = track.height / 2.0;
        frame.fill(&Path::rounded_rectangle(at, track, radius.into()), fill);
        let x = if is_on {
            at.x + track.width - radius
        } else {
            at.x + radius
        };
        let knob = Path::circle(Point::new(x, at.y + radius), radius - 3.0);
        frame.fill(&knob, if is_on { look.accent_ink } else { look.ground });
        if status.focused {
            glass::ring(frame, look.heading, 9.0);
        }
    })
    .width(Length::Fill)
    .padding([9, 10])
    .on_press(message)
    .into()
}

fn shortcuts_page<'a>(app: &App, look: &Look) -> Element<'a, Message> {
    let lines = container(
        text(app.shortcuts.clone())
            .size(look.sz(12.0))
            .font(look.typo.regular)
            .color(look.heading),
    )
    .padding(14)
    .width(Length::Fill)
    .style(|_theme| container::Style {
        background: Some(Palette::BG_CARD().into()),
        border: border::rounded(8),
        ..container::Style::default()
    });
    let copy = super::home::quiet(look, t("shortcuts_copy"))
        .on_press(Message::CopyShortcuts(app.shortcuts.clone()));
    let keys = keys().into_iter().map(|(key, does)| {
        row![
            glass::words(look, key, 13.0, look.heading).width(look.px(170.0)),
            glass::words(look, t(does), 13.0, look.muted).width(Length::Fill),
        ]
        .spacing(10)
        .into()
    });
    widgets::category_heading(&look.typo, t("preferences_cat_keys"), t("shortcuts_desc"))
        .push(glass::bold(
            look,
            t("shortcuts_capture"),
            13.0,
            look.heading,
        ))
        .push(glass::words(
            look,
            t("shortcuts_capture_desc"),
            12.0,
            look.muted,
        ))
        .push(lines)
        .push(copy)
        .push(space().height(12))
        .push(glass::bold(look, t("shortcuts_editor"), 13.0, look.heading))
        .push(Column::with_children(keys).spacing(8))
        .into()
}

fn about<'a>(app: &App, typo: &Typography) -> Column<'a, Message> {
    let line = |value: String| {
        text(value)
            .size(typo.sz(13))
            .font(typo.regular)
            .color(Palette::TEXT_SECONDARY())
    };
    let path_line = |key, path: Option<PathBuf>| {
        let path = path.map_or_else(
            || t("preferences_about_no_folder").to_string(),
            |path| path.display().to_string(),
        );
        line(t_with(key, &[("path", &path)]))
    };
    widgets::category_heading(typo, t(ABOUT_CATEGORY), t("preferences_about_desc"))
        .push(line(t_with(
            "preferences_about_version",
            &[("version", env!("CARGO_PKG_VERSION"))],
        )))
        .push(line(t("preferences_about_license").to_string()))
        .push(line(t_with(
            "preferences_about_source",
            &[("url", env!("CARGO_PKG_REPOSITORY"))],
        )))
        .push(path_line("preferences_about_file", app.prefs_path.clone()))
        .push(path_line("preferences_about_log", logging::file_path()))
}
