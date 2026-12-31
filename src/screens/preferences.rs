//! The Preferences page: the categories of the Colony kit, then the captures
//! and the keys.

use super::panels::{keys_of_the_choice, keys_of_the_cross, keys_of_the_editor};
use super::places::Places;
use crate::app;
use crate::app::{App, Label, Message, PAGE, Page};
use crate::dates;
use crate::i18n::{self, t, t_with};
use crate::logging;
use crate::preferences::{Captures, Language};
use crate::shortcuts;
use crate::ui::look::{mix, typography};
use crate::ui::reach::Reach;
use crate::ui::{Look, Press, Status, glass};
use colony_ui::Typography;
use colony_ui::theme::{Palette, contrast_on};
use colony_ui::widgets::{self, ABOUT_CATEGORY, PreferencesView, STANDARD_CATEGORIES};
use iced::alignment::Vertical;
use iced::widget::canvas::{Frame, Path};
use iced::widget::{Column, Row, column, container, row, scrollable, space, text};
use iced::{Element, Length, Padding, Point, Size, border};
use std::path::PathBuf;

pub const LANGUAGE_SECTION: &str = "language";

/// The program's own categories, after the ones of the kit.
const CAPTURES_CATEGORY: usize = 3;
pub const KEYS_CATEGORY: usize = 4;

pub fn view<'a>(app: &'a App, look: &Look) -> Element<'a, Message> {
    static CLOSED: std::sync::LazyLock<Page> = std::sync::LazyLock::new(Page::default);
    let page = app.page.as_ref().unwrap_or(&CLOSED);
    let places = Places::new(app.window, look);
    let label = Label {
        ink: look.heading,
        on_glass: false,
    };
    let name = super::name(look, label, 1.0, true);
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

    let header = widgets::preferences_header(&typo, Message::TogglePreferences);
    let mut page = column![Reach::new(header, &look), body]
        .spacing(16)
        .max_width(1240)
        .height(Length::Fill);
    if let Some(notice) = &app.notice {
        page = page.push(if notice.is_problem {
            problem(&look, &notice.text)
        } else {
            widgets::toast(&typo, &notice.text, Message::DismissNotice)
        });
    }
    // The name stays where it was: it closes the page too. The page is under
    // it, from the same side.
    let name = container(name)
        .padding(Padding::ZERO.left((places.header_side - look.px(10.0)).max(0.0)))
        .height(places.header * 2.0)
        .align_y(Vertical::Center);
    let side = if is_narrow { 18.0 } else { places.header_side };
    let page = container(page).padding(Padding::ZERO.horizontal(side).bottom(18.0));
    let ground = look.ground;
    container(column![name, page])
        .width(Length::Fill)
        .height(Length::Fill)
        .style(move |_theme| container::background(ground))
        .into()
}

/// The toast of the kit is for what went well.
fn problem<'a>(look: &Look, words: &str) -> Element<'a, Message> {
    let ink = look.error;
    let line = row![
        glass::words(look, words, 13.0, ink).width(Length::Fill),
        glass::cross(look, ink, Message::DismissNotice),
    ]
    .spacing(12)
    .align_y(Vertical::Center);
    container(line)
        .padding([8, 16])
        .style(move |_theme| container::Style {
            background: Some(ink.scale_alpha(0.08).into()),
            border: border::rounded(8).color(ink).width(1),
            ..container::Style::default()
        })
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
        // The ink of the same list in a wide window.
        (look.accent, contrast_on(look.accent))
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
        (
            "captures_program",
            "captures_program_desc",
            captures.name_program,
            changed(|captures| captures.name_program = !captures.name_program),
        ),
    ]
    .map(|(title, detail, is_on, message)| switch(look, t(title), t(detail), is_on, message));
    let keeps = captures.keep_negatives;
    let negatives = switch(
        look,
        t("negatives_keep"),
        t("negatives_keep_desc"),
        keeps,
        changed(|captures| captures.keep_negatives = !captures.keep_negatives),
    );
    let (count, size) = app.drawer_size.unwrap_or_default();
    let kept = if count == 0 {
        t("negatives_none").to_string()
    } else {
        let locale = i18n::locale();
        let count = dates::count(count, locale);
        let words = [("count", &*count), ("size", &dates::size(size, locale))];
        t_with("negatives_size", &words)
    };
    let asks = count > 0 && app.page.as_ref().is_some_and(|page| page.asks_to_erase);
    let kept = if asks {
        // For good, so it is not done by the first press.
        row![
            glass::words(look, t("negatives_erase_question"), 13.0, look.heading),
            action(t("negatives_erase_now"), Message::EraseNegatives),
            action(t("bin_keep"), Message::AskToErase(false)),
        ]
    } else {
        let erase = action(t("negatives_erase"), Message::AskToErase(true));
        row![glass::words(look, kept, 13.0, look.muted)].push((count > 0).then_some(erase))
    };
    let kept = kept.spacing(14).align_y(Vertical::Center).wrap();
    let others = captures.others.iter().map(|folder| {
        let mut without = captures.clone();
        without.others.retain(|other| other != folder);
        row![
            glass::words(look, app::short(folder), 13.0, look.muted),
            action(t("others_remove"), Message::Captures(without)),
        ]
        .spacing(14)
        .align_y(Vertical::Center)
        .wrap()
        .into()
    });
    let others = Column::with_children(others).spacing(6);
    let edges = app.prefs.edges;
    let edges = switch(
        look,
        t("drawing_edges"),
        t("drawing_edges_desc"),
        edges,
        Message::Edges(!edges),
    );
    let tears = app.prefs.tears;
    let tears = switch(
        look,
        t("drawing_tears"),
        t("drawing_tears_desc"),
        tears,
        Message::Tears(!tears),
    );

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
    .push(glass::bold(look, t("others_title"), 13.0, look.heading))
    .push(glass::words(look, t("others_desc"), 12.0, look.muted))
    .push(others)
    .push(action(t("others_add"), Message::AddFolder))
    .push(space().height(10))
    .push(column(toggles).spacing(4))
    .push(space().height(10))
    .push(glass::bold(look, t("negatives_title"), 13.0, look.heading))
    .push(negatives)
    .push(kept)
    .push(space().height(10))
    .push(glass::bold(look, t("help_draw"), 13.0, look.heading))
    .push(edges)
    .push(tears)
    .into()
}

/// A setting that is on or off, drawn like the one of the kit, whose switch is
/// crushed by a long description in a narrow window. The whole line can be
/// pressed.
fn switch<'a>(
    look: &Look,
    title: &str,
    detail: &str,
    is_on: bool,
    message: Message,
) -> Element<'a, Message> {
    let track = Size::new(34.0, 18.0);
    let words = column![
        glass::words(look, title, 13.0, Palette::TEXT_PRIMARY()),
        glass::words(look, detail, 11.0, look.muted),
    ]
    .spacing(2)
    .width(Length::Fill);
    let line = row![words, space().width(track.width)]
        .spacing(10)
        .align_y(Vertical::Center);
    let look = *look;
    Press::new(line, move |frame: &mut Frame, status: Status| {
        let area = Path::rounded_rectangle(Point::ORIGIN, frame.size(), border::radius(6));
        let hover = Palette::BG_CARD_HOVER().scale_alpha(status.hover);
        frame.fill(&area, hover);
        let at = Point::new(
            frame.width() - track.width - 4.0,
            (frame.height() - track.height) / 2.0,
        );
        let fill = if is_on {
            look.accent
        } else {
            Palette::BG_CARD_HOVER()
        };
        let radius = track.height / 2.0;
        frame.fill(&Path::rounded_rectangle(at, track, radius.into()), fill);
        let x = at.x + if is_on { track.width - radius } else { radius };
        let knob = Path::circle(Point::new(x, at.y + radius), radius - 2.0);
        frame.fill(&knob, Palette::TEXT_PRIMARY());
        if status.focused {
            glass::ring(frame, look.heading, 6.0);
        }
    })
    .width(Length::Fill)
    .padding([6, 4])
    .on_press(message)
    .into()
}

fn shortcuts_page<'a>(app: &App, look: &Look) -> Element<'a, Message> {
    let bindings = app.shortcuts();
    let lines = container(
        text(bindings.clone())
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
    let copy = super::home::quiet(
        look,
        t(if app.has_copied_lines {
            "shortcuts_copied"
        } else {
            "shortcuts_copy"
        }),
    )
    .on_press(Message::CopyShortcuts(bindings));
    let sentence = |words: String| glass::words(look, words, 12.0, look.muted);
    let title = |key| glass::bold(look, t(key), 13.0, look.heading);
    let page =
        widgets::category_heading(&look.typo, t("preferences_cat_keys"), t("shortcuts_desc"))
            .push(title("shortcuts_capture"));
    let page = if let Some(never) = &app.cannot_capture {
        page.push(sentence(never.message()))
    } else {
        let mut what = t("shortcuts_capture_desc").to_string();
        if app.desktop.knows_windows() {
            what = format!("{what} {}", t("shortcuts_capture_window"));
        }
        page.push(sentence(what))
            .push(sentence(super::home::where_to_paste(app.desktop)))
            .push(lines)
            .push(copy)
            .push(
                shortcuts::has_rule(app.desktop).then(|| sentence(t("shortcuts_rule").to_string())),
            )
    };
    // All of them: another screen can come.
    let choice = keys_of_the_choice(app.desktop.knows_windows(), 2);
    let can_capture = app.cannot_capture.is_none();
    choice
        .into_iter()
        .chain([keys_of_the_cross()])
        .filter(|_| can_capture)
        .chain(keys_of_the_editor())
        .fold(page, |page, keys| {
            let lines = keys.lines.into_iter().map(|(key, does)| {
                row![
                    glass::words(look, key, 13.0, look.heading).width(look.px(170.0)),
                    glass::words(look, t(does), 13.0, look.muted).width(Length::Fill),
                ]
                .spacing(10)
                .into()
            });
            page.push(space().height(10))
                .push(title(keys.title))
                .push(Column::with_children(lines).spacing(8))
        })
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
