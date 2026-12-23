//! All the photos on a dark table, by day. The bar has what starts a new
//! picture, and what can be done with the photos that are chosen.

use super::places::Places;
use super::{command, name};
use crate::app::album::{SEARCH, TABLE, Table};
use crate::app::{Action, App, Label, Message, photos};
use crate::dates;
use crate::engine::album::Album;
use crate::engine::photos::Photo;
use crate::engine::unfinished;
use crate::i18n::{self, t, t_with};
use crate::on_screen::IS_HERE;
use crate::ui::contact::{Contact, Print};
use crate::ui::glass::{self, hint, panel, words};
use crate::ui::icons::{self, Icon};
use crate::ui::viewfinder::Corners;
use crate::ui::{Look, Press, Status};
use iced::alignment::{Horizontal, Vertical};
use iced::widget::canvas::{Frame, Path, Stroke};
use iced::widget::{Stack, column, container, row, scrollable, space, text_input, tooltip};
use iced::{Color, Element, Length, Padding, Rectangle};

/// The photos are a little smaller here than in the pile.
const SMALLER: f32 = 0.9;
/// The disc of a button of the bar.
const DISC: f32 = 44.0;

/// The part of the window where the photos are.
pub struct Sight {
    pub width: f32,
    pub height: f32,
    pub unit: f32,
    pub dates: f32,
    /// What the bar hides at the end.
    pub below: f32,
    top: f32,
    side: f32,
    is_narrow: bool,
}

impl Sight {
    pub fn new(look: &Look, places: &Places) -> Self {
        let window = places.window;
        let is_narrow = window.width < look.px(620.0);
        let side = if is_narrow { 16.0 } else { places.header_side };
        let top = places.header * 2.0;
        Self {
            width: (window.width - 2.0 * side).max(1.0),
            height: (window.height - top).max(1.0),
            unit: places.pile_unit * SMALLER,
            dates: look.px(if is_narrow { 62.0 } else { 92.0 }),
            below: under_the_bar(places),
            top,
            side,
            is_narrow,
        }
    }
}

/// The height of the window that the bar takes, with the space above it.
pub fn under_the_bar(places: &Places) -> f32 {
    places.window.height - places.bar.y + 22.0 * places.unit
}

pub fn view<'a>(app: &'a App, look: &Look, places: &Places) -> Element<'a, Message> {
    let table = &app.table_of_photos;
    let sight = Sight::new(look, places);
    let ink = look.glass_ink;
    let ground = Color {
        a: 1.0,
        ..look.glass
    };

    let mut finder = super::nothing(Rectangle::with_size(places.window));
    finder.corners = Some(Corners {
        around: places.inside,
        arm: places.arm,
        width: 3.0 * places.unit.max(0.7),
        inks: [ink.scale_alpha(0.8); 4],
    });
    let mut layers = Stack::new()
        .push(
            container(finder)
                .width(Length::Fill)
                .height(Length::Fill)
                .style(move |_theme| container::background(ground)),
        )
        .width(Length::Fill)
        .height(Length::Fill);
    match table.album.as_deref() {
        Some(album) if !album.is_empty() => {
            layers = layers.push(photos_of(table, album, look, &sight));
        }
        Some(_) => {
            let sentence = words(look, t("home_no_photos"), 15.0, look.glass_muted);
            layers = layers.push(container(sentence).center(Length::Fill));
        }
        None => {}
    }
    layers = layers.push(header(app, table, look, places));
    if app.sheet.is_none() {
        layers = layers.push(bar(app, table, look, places));
    }
    if let Some(search) = search(table, look, places) {
        layers = layers.push(search);
    }
    layers.into()
}

fn photos_of<'a>(
    table: &'a Table,
    album: &'a Album,
    look: &Look,
    sight: &Sight,
) -> Element<'a, Message> {
    let locale = i18n::locale();
    let is_narrow = sight.is_narrow;
    let contact = Contact {
        rows: &table.rows,
        print: Box::new(|photo| Print {
            handle: match table.print(photo) {
                Some(Some(handle)) => handle,
                Some(None) => photos::blank(true),
                None => photos::blank(false),
            },
            has_dot: album.photos.get(photo).is_some_and(is_work),
        }),
        margin: crate::app::desk::PHOTO_MARGIN,
        name: Box::new(|photo| album.photos.get(photo).map(name_of).unwrap_or_default()),
        month: Box::new(move |month| {
            let month = &album.months[month];
            [
                dates::month(month.date, locale),
                content_of(month.count, month.size),
            ]
        }),
        day: Box::new(move |day| {
            let date = album.days[day].date;
            let mut name = dates::weekday(date, locale).to_string();
            if is_narrow {
                name = name.chars().take(3).chain(['.']).collect();
            }
            [date.day().to_string(), name]
        }),
        cursor: table.cursor,
        chosen: &table.chosen,
        open: Box::new(|photo| {
            if album.photos.get(photo).is_some_and(is_work) {
                t("photo_resume")
            } else if table.is_changeable(photo) {
                t("photo_change")
            } else {
                t("photo_open")
            }
        }),
        is_left_out: Box::new(|photo| table.is_left_out(photo)),
        on_pick: Message::Pick,
        on_let_go: Message::LetGo,
        ink: look.glass_ink,
        muted: look.glass_muted,
        look: raised(look),
    };
    let accent = look.accent;
    // A photo that is turned goes a little out of its row.
    let around = Padding::ZERO
        .left(sight.side)
        .right((sight.side - 14.0).max(0.0));
    let photos = container(contact).padding(around);
    let photos = scrollable(photos)
        .id(TABLE)
        .on_scroll(|seen| Message::TableScrolled(seen.absolute_offset().y, seen.bounds().height))
        .width(Length::Fill)
        .height(Length::Fill)
        .style(move |theme, status| {
            let mut style = scrollable::default(theme, status);
            style.vertical_rail.background = None;
            style.vertical_rail.scroller.background = match status {
                scrollable::Status::Active { .. } => Color::WHITE.scale_alpha(0.35),
                _ => accent,
            }
            .into();
            style
        });
    column![space().height(sight.top), photos].into()
}

fn is_work(photo: &Photo) -> bool {
    unfinished::is_unfinished(&photo.path)
}

/// The name of the file, or what it is when it has none that says anything.
pub fn name_of(photo: &Photo) -> String {
    if is_work(photo) {
        return t("photo_unfinished").to_string();
    }
    let name = photo.path.file_name().unwrap_or_default();
    name.to_string_lossy().into_owned()
}

/// "1 036 photos, 512 Mo".
fn content_of(count: usize, size: u64) -> String {
    let locale = i18n::locale();
    let size = dates::size(size, locale);
    let number = dates::count(count, locale);
    let key = if count == 1 { "photo_one" } else { "photos" };
    t_with(key, &[("count", &number), ("size", &size)])
}

/// The name of the program, and the month in sight once its own name has been
/// scrolled away.
fn header<'a>(app: &App, table: &Table, look: &Look, places: &Places) -> Element<'a, Message> {
    let label = Label {
        ink: look.glass_ink,
        on_glass: false,
    };
    let title = name(look, label, 1.0, app.desk().is_none());
    let side = look.px(10.0);
    let is_away = table.scroll > 40.0 * table.rows.unit;
    let month = table.rows.month_at(table.scroll).filter(|_| is_away);
    let month = month.zip(table.album.as_deref());
    let month = month.map(|(month, album)| {
        let month = &album.months[month];
        let mut line = row![
            words(
                look,
                dates::month(month.date, i18n::locale()),
                14.0,
                look.glass_ink
            )
            .font(look.typo.bold)
        ]
        .spacing(look.px(14.0));
        if places.window.width > look.px(760.0) {
            let content = content_of(month.count, month.size);
            line = line.push(words(look, content, 14.0, look.glass_muted));
        }
        line
    });
    container(
        row![title, space().width(Length::Fill)]
            .push(month)
            .align_y(Vertical::Center),
    )
    .padding(Padding::ZERO.horizontal((places.header_side - side).max(0.0)))
    .height(places.header * 2.0)
    .align_y(Vertical::Center)
    .into()
}

fn bar<'a>(app: &App, table: &Table, look: &Look, places: &Places) -> Element<'a, Message> {
    let unit = places.bar_unit;
    let button = |icon: Icon, name: &str, key: String, message: Message| {
        let disc = disc(look, icon, unit).on_press(message);
        hint(look, disc, t(name), &key, tooltip::Position::Top)
    };
    let picked = table.picked_photos();
    let act = Message::Act;
    let content = if picked.is_empty() {
        // Nothing is captured on some systems: there, it is not offered.
        let shutter = app.cannot_capture.is_none().then(|| {
            let shutter = shutter(look, unit).on_press(act(Action::New));
            let key = command("key_n");
            hint(
                look,
                shutter,
                t("home_capture"),
                &key,
                tooltip::Position::Top,
            )
        });
        row![
            button(
                Icon::Search,
                "table_search",
                t("table_search_keys").to_string(),
                act(Action::Search)
            ),
            button(
                Icon::Folder,
                "home_open",
                command("key_o"),
                act(Action::Browse)
            ),
        ]
        .push(shutter)
        .push(button(
            Icon::Clipboard,
            "home_paste",
            command("key_v"),
            act(Action::Paste),
        ))
        .push(button(
            Icon::Help,
            "help_title",
            "F1".to_string(),
            act(Action::Help),
        ))
    } else {
        let size = picked.iter().map(|photo| photo.size).sum();
        let count = words(look, content_of(picked.len(), size), 13.0, look.glass_ink);
        let count = container(count).padding(Padding::ZERO.horizontal(12.0 * unit));
        let open = (picked.len() == 1).then(|| {
            button(
                Icon::Open,
                "photo_open",
                t("key_enter").to_string(),
                act(Action::Accept),
            )
        });
        row![count]
            .push(open)
            .push(button(
                Icon::Copy,
                "question_copy",
                t("key_c").to_string(),
                act(Action::Copy),
            ))
            .push(IS_HERE.then(|| {
                button(
                    Icon::Pin,
                    "photo_keep",
                    t("key_p").to_string(),
                    act(Action::Keep),
                )
            }))
            .push(button(
                Icon::Bin,
                "photo_bin",
                t("key_delete").to_string(),
                act(Action::Delete),
            ))
            .push(button(
                Icon::Cross,
                "table_let_go",
                t("key_escape").to_string(),
                act(Action::LetGo),
            ))
    };
    let content = content.spacing(6.0 * unit).align_y(Vertical::Center);
    let radius = places.bar.height / 2.0;
    let line = look.glass_line;
    let glass = raised(look).glass;
    let bar = container(content)
        .padding(Padding::ZERO.horizontal(12.0 * unit))
        .center_y(places.bar.height)
        .style(move |_theme| container::Style {
            background: Some(glass.into()),
            border: iced::border::rounded(radius).color(line).width(1.0),
            shadow: iced::Shadow {
                color: Color::BLACK.scale_alpha(0.5),
                offset: iced::Vector::new(0.0, 4.0),
                blur_radius: 18.0,
            },
            ..container::Style::default()
        });
    let bottom = places.window.height - places.bar.y - places.bar.height;
    container(iced::widget::opaque(bar))
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Horizontal::Center)
        .align_y(Vertical::Bottom)
        .padding(Padding::ZERO.bottom(bottom))
        .into()
}

/// The glass over the table has its colour: a little lighter, to be seen on it.
pub fn raised(look: &Look) -> Look {
    let ground = Color {
        a: 1.0,
        ..look.glass
    };
    Look {
        glass: crate::ui::look::mix(ground, Color::WHITE, 0.09),
        ..*look
    }
}

fn disc<'a>(look: &Look, icon: Icon, unit: f32) -> Press<'a, Message> {
    let look = *look;
    Press::new(space(), move |frame: &mut Frame, status: Status| {
        let radius = frame.width() / 2.0;
        let strength = if status.pressed {
            0.24
        } else {
            0.14 * status.hover
        };
        let ground = look.glass_ink.scale_alpha(strength);
        frame.fill(&Path::circle(frame.center(), radius), ground);
        icons::draw(frame, &look, icon, frame.center(), unit, look.glass_ink);
        if status.focused {
            glass::ring(frame, look.glass_ink, radius);
        }
    })
    .width(DISC * unit)
    .height(DISC * unit)
}

/// The shutter of the first screen, in the middle of the bar.
fn shutter<'a>(look: &Look, unit: f32) -> Press<'a, Message> {
    let look = *look;
    Press::new(space(), move |frame: &mut Frame, status: Status| {
        let (middle, radius) = (frame.center(), frame.width() / 2.0);
        let pushed = if status.pressed {
            0.92
        } else {
            1.0 + 0.05 * status.hover
        };
        let ring = Stroke::default()
            .with_color(look.glass_ink)
            .with_width(2.6 * unit);
        frame.stroke(&Path::circle(middle, radius * 0.86), ring);
        frame.fill(&Path::circle(middle, radius * 0.66 * pushed), look.accent);
        if status.focused {
            glass::ring(frame, look.glass_ink, radius);
        }
    })
    .width(54.0 * unit)
    .height(54.0 * unit)
}

/// What is typed to find a photo, and what was found.
fn search<'a>(table: &'a Table, look: &Look, places: &Places) -> Option<Element<'a, Message>> {
    let search = table.search.as_ref()?;
    let (ink, muted, accent) = (look.glass_ink, look.glass_muted, look.accent);
    let input = text_input(t("table_search_example"), &search.text)
        .id(SEARCH)
        .on_input(Message::TypeSearch)
        .on_submit(Message::Act(Action::Accept))
        .font(look.typo.regular)
        .size(look.sz(15.0))
        .padding(0)
        .style(move |_theme, _status| text_input::Style {
            background: Color::TRANSPARENT.into(),
            border: iced::border::rounded(0),
            icon: muted,
            placeholder: muted,
            value: ink,
            selection: accent.scale_alpha(0.6),
        });
    let (answer, color) = match (search.found.len(), search.text.trim().is_empty()) {
        (_, true) => (String::new(), muted),
        (0, _) => (t("table_nothing_found").to_string(), look.glass_error),
        (count, _) => {
            let place = dates::count(search.place + 1, i18n::locale());
            let count = dates::count(count, i18n::locale());
            let words = [("place", &*place), ("count", &*count)];
            (t_with("table_found", &words), muted)
        }
    };
    let line = row![
        container(input).width(look.px(250.0)),
        words(look, answer, 13.0, color),
        glass::cross(look, muted, Message::LeaveField),
    ]
    .spacing(look.px(14.0))
    .align_y(Vertical::Center);
    let ground = raised(look).glass;
    let field = panel(look, line)
        .padding(Padding::from([look.px(8.0), look.px(18.0)]))
        .style(move |_theme| container::Style {
            background: Some(ground.into()),
            border: iced::border::rounded(24.0).color(accent).width(1.5),
            ..container::Style::default()
        });
    // Between the name and the month, or under them.
    let top = if places.window.width > look.px(1000.0) {
        places.header - look.px(21.0)
    } else {
        places.header * 2.0 - look.px(18.0)
    };
    let field = container(iced::widget::opaque(field))
        .center_x(Length::Fill)
        .padding(Padding::ZERO.top(top.max(4.0)));
    Some(field.into())
}
