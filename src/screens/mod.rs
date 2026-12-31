//! What each state of the window looks like. Nothing here changes the state.

mod bar;
mod home;
pub mod panels;
pub mod places;
pub mod preferences;
mod questions;
pub mod table;

use crate::app::choosing::{Choosing, shade};
use crate::app::desk::{Desk, Small, Table};
use crate::app::photos::Kind;
use crate::app::{Action, App, Label, Message, Notice, SLIDE, Sheet, Stage};
use crate::engine::geometry::{Grip, between};
use crate::i18n::{t, t_with};
use crate::on_screen::IS_HERE;
use crate::ui::glass::{self, words};
use crate::ui::motion::Between;
use crate::ui::overview::Overview;
use crate::ui::pile::{Card, Outline, Pile};
use crate::ui::viewfinder::{Corners, Knob, Pointed, Viewfinder};
use crate::ui::{Look, Press, Status};
use crate::{NAME, app};
use iced::alignment::{Horizontal, Vertical};
use iced::mouse::Interaction;
use iced::widget::canvas::{Frame, Path};
use iced::widget::{Stack, container, image, pin, row, space, text, text_editor, tooltip};
use iced::{Color, Element, Length, Padding, Point, Rectangle, Size, Vector, border};
use places::Places;

pub fn view(app: &App) -> Element<'_, Message> {
    let look = Look::current(app.window);
    if app.page.is_some() {
        return preferences::view(app, &look);
    }
    let places = app.places(&look);
    let is_bare = app.is_bare;
    let is_settled = app.leaving.is_none() && !is_bare;
    if app.is_at_table() {
        let mut layers = Stack::new().push(table::view(app, &look, &places));
        let look = table::raised(&look);
        if let Some(sheet) = &app.sheet {
            layers = layers.push(panels::sheet(app, sheet, &look, &places));
        }
        if app.opening.is_some() {
            layers = layers.push(panels::opening(&look, &places));
        } else if let Some(notice) = app.notice.as_ref().filter(|notice| shows(app, notice)) {
            let bottom = places.above_bar(14.0);
            layers = layers.push(panels::notice(notice, bottom, None, &look, &places));
        }
        return layers.into();
    }

    let mut layers = Stack::new()
        .push(viewfinder(app, &look, &places))
        .width(Length::Fill)
        .height(Length::Fill);
    if let Some(field) = field(app, &look) {
        layers = layers.push(field);
    }
    match &app.stage {
        Stage::Home { problem } if is_settled => {
            if app.opening.is_none() {
                layers = layers.push(home::view(app, &look, &places, problem.as_deref()));
            }
            layers = layers.push(header(app, &look, &places));
        }
        Stage::Choosing(choosing) if is_settled => {
            layers = layers
                .push(panels::how_to_choose(app, choosing, &look, &places))
                .push(panels::size_of_choice(choosing, &look, &places))
                .push(loupe(app, choosing));
        }
        Stage::Editing(desk) if is_settled => {
            layers = layers
                .push(header(app, &look, &places))
                .push(bar::view(app, desk, &look, &places))
                .push(panels::how_to_end_a_text(desk, &look, &places));
            if desk.editor.is_cropping() && desk.editor.is_busy() {
                layers = layers.push(panels::size_of_crop(desk, &look, &places));
            }
            if let Some(label) = panels::size_of_cut(desk, &look, &places) {
                layers = layers.push(label);
            }
        }
        _ => {}
    }
    let has_pile = match &app.stage {
        Stage::Home { .. } => home::Room::new(&look, &places).has_pile,
        Stage::Choosing(_) => false,
        Stage::Editing(_) => places.shows_pile,
    };
    let small = app.desk().and_then(|desk| Some((desk, desk.small?)));
    match small.filter(|_| app.leaving.is_none()) {
        _ if is_bare => {}
        Some((desk, small)) => layers = layers.push(small_view(app, desk, small, &look)),
        None if has_pile => layers = layers.push(pile(app, &look, &places)),
        None => {}
    }
    if is_settled {
        if let Some(sheet) = &app.sheet {
            layers = layers.push(panels::sheet(app, sheet, &look, &places));
        }
        if app.opening.is_some() {
            layers = layers.push(panels::opening(&look, &places));
            return layers.into();
        }
    }
    if let Some(notice) = app.notice.as_ref().filter(|notice| shows(app, notice)) {
        let bottom = match &app.stage {
            Stage::Home { .. } => 26.0 * places.unit,
            Stage::Choosing(choosing) => panels::row_of_a_notice(notice, choosing, &look, &places),
            Stage::Editing(_) => places.above_bar(if places.bar_on_top { 26.0 } else { 14.0 }),
        };
        let paper = small.map(|(_, small)| small.paper);
        layers = layers.push(panels::notice(notice, bottom, paper, &look, &places));
    }
    layers.into()
}

/// Only the frozen screen, as if there was no window.
pub fn still(table: &Table, window: Size) -> Element<'_, Message> {
    let mut finder = nothing(Rectangle::with_size(window));
    finder.tiles = table.tiles();
    finder.into()
}

/// Whether a message is in nobody's way. If not, it waits.
fn shows(app: &App, notice: &Notice) -> bool {
    let is_drawing = app.desk().is_some_and(|desk| desk.editor.is_busy());
    let is_clear = match app.sheet {
        None => true,
        // These open where the message lies.
        Some(Sheet::Colours | Sheet::Variants | Sheet::Endings | Sheet::Menu(_)) => false,
        Some(
            Sheet::Help | Sheet::Question(_) | Sheet::Leftover(_) | Sheet::Bin(_) | Sheet::Photo,
        ) => notice.is_problem,
    };
    is_clear && !is_drawing && !app.is_bare
}

/// The corners as they are now, on their way to where they go.
pub fn corners(app: &App, places: &Places) -> Corners {
    let is_crop = app.desk().is_some_and(|desk| desk.editor.is_cropping());
    let mut around = app.motion.corners.value(app.now);
    if app.opening.is_some() && colony_ui::effects_enabled() {
        // A lens that looks for its distance.
        let time = app.now.elapsed().as_secs_f32();
        around = around.shrink(6.0 * places.unit * (1.0 + (time * 7.0).sin()));
    }
    let mut corners = Corners {
        around,
        arm: places.arm * if is_crop { 0.7 } else { 1.0 },
        width: 3.0 * places.unit.max(0.7) * if is_crop { 1.5 } else { 1.0 },
        inks: app.inks.corners,
    };
    if !is_crop && app.desk().is_some() {
        // In a narrow window the bar hides the lower ones, but for their ends.
        for ([a, _, c], ink) in corners.lines().into_iter().zip(&mut corners.inks) {
            if between(a, c).intersects(&places.bar) {
                *ink = Color::TRANSPARENT;
            }
        }
    }
    corners
}

fn nothing<'a>(window: Rectangle) -> Viewfinder<'a, Message> {
    Viewfinder {
        tiles: Vec::new(),
        enlarged: false,
        clip: window,
        lit: None,
        shade: 0.0,
        outlines: Vec::new(),
        thirds: false,
        knobs: Vec::new(),
        corners: None,
        cross: None,
        caret: None,
        accent: Color::WHITE,
        follows: false,
        interaction: Box::new(|_| Interaction::Idle),
        on_pointer: Message::Pointed,
    }
}

/// The enlarged pixels under the pointer, above everything else: the hand
/// brings them where the eyes are.
fn loupe<'a>(app: &App, choosing: &Choosing) -> Element<'a, Message> {
    let Some((place, handle)) = choosing.loupe(app.window) else {
        return space().into();
    };
    // As many pixels as the screen has there.
    let picture = image(handle)
        .width(place.width)
        .height(place.height)
        .filter_method(image::FilterMethod::Nearest);
    pin(picture).position(place.position()).into()
}

/// The picture, its corners, and what can be caught on it.
fn viewfinder<'a>(app: &'a App, look: &Look, places: &Places) -> Viewfinder<'a, Message> {
    let window = Rectangle::with_size(app.window);
    let flight = app.motion.flight.value(app.now);
    let mut corners = corners(app, places);
    for ink in &mut corners.inks {
        *ink = ink.scale_alpha(1.0 - flight);
    }
    let mut finder = nothing(window);
    finder.corners = (!app.is_bare).then_some(corners);
    finder.accent = look.accent;
    if let Some(table) = app.table() {
        finder.tiles = table.tiles();
        finder.enlarged = table.view.zoom() >= 1.0;
    }
    match &app.stage {
        Stage::Home { .. } => {}
        Stage::Choosing(choosing) => {
            finder.lit = Some(choosing.lit());
            finder.shade = shade(look);
            finder.cross = choosing.cross();
            finder.follows = true;
            finder.interaction = Box::new(|_| Interaction::Crosshair);
        }
        Stage::Editing(desk) => {
            let editor = &desk.editor;
            let view = &desk.table.view;
            let visible = view.frame_to_window(editor.document().visible());
            finder.cross = app
                .cross
                .filter(|_| editor.typing().is_none())
                .map(|at| view.to_window(at));
            finder.follows = app.cross.is_some();
            if editor.is_cropping() {
                finder.lit = Some(visible);
                finder.shade = if look.strong { 0.75 } else { 0.6 };
                finder.thirds = editor.is_busy();
                finder.knobs = sides(visible);
            } else {
                finder.clip = visible.intersection(&window).unwrap_or(window);
                if !app.is_bare {
                    finder.outlines = desk.outlines();
                    finder.knobs = desk.knobs();
                }
                finder.caret = desk.typing().map(|typing| typing.caret);
            }
            finder.interaction = Box::new(move |at| match app.corner_at(at) {
                Some(Grip::TopLeft | Grip::BottomRight) => Interaction::ResizingDiagonallyDown,
                Some(_) => Interaction::ResizingDiagonallyUp,
                None => desk.interaction(at),
            });
            if flight > 0.0 {
                take_away(&mut finder, visible, flight, app, places);
            }
        }
    }
    finder
}

/// The sides of the crop. Its corners are the ones of the viewfinder.
fn sides(area: Rectangle) -> Vec<Knob> {
    let inside = area.shrink(3.0);
    let (across, down) = (Vector::new(1.0, 0.0), Vector::new(0.0, 1.0));
    let mut knobs = Vec::new();
    if area.width > 90.0 {
        knobs.push(Knob::Bar(Grip::Top.place(inside), across));
        knobs.push(Knob::Bar(Grip::Bottom.place(inside), across));
    }
    if area.height > 90.0 {
        knobs.push(Knob::Bar(Grip::Left.place(inside), down));
        knobs.push(Knob::Bar(Grip::Right.place(inside), down));
    }
    knobs
}

/// The finished picture shrinks towards the pile while it is copied and saved.
fn take_away(
    finder: &mut Viewfinder<'_, Message>,
    visible: Rectangle,
    flight: f32,
    app: &App,
    places: &Places,
) {
    let keeps = app.prefs.captures.keep_files;
    let size = Size::new(150.0, 90.0) * places.pile_unit;
    let end = if keeps && places.shows_pile {
        let pile = places.pile();
        Rectangle::new(
            pile.center() + Vector::new(-70.0, -30.0) * places.unit,
            size,
        )
    } else {
        // Only copied: it goes nowhere in particular.
        visible.shrink(visible.width.min(visible.height) * 0.04)
    };
    let now = Rectangle::between(visible, end, flight);
    let ratio = Size::new(
        now.width / visible.width.max(1.0),
        now.height / visible.height.max(1.0),
    );
    for (place, _) in &mut finder.tiles {
        *place = Rectangle {
            x: now.x + (place.x - visible.x) * ratio.width,
            y: now.y + (place.y - visible.y) * ratio.height,
            width: place.width * ratio.width,
            height: place.height * ratio.height,
        };
    }
    finder.clip = now;
    finder.enlarged = false;
    finder.lit = None;
    finder.knobs.clear();
    finder.outlines.clear();
    finder.cross = None;
    finder.interaction = Box::new(|_| Interaction::Progress);
}

/// The field that takes the letters. The picture shows them: here only what is
/// selected can be seen.
fn field<'a>(app: &'a App, look: &Look) -> Option<Element<'a, Message>> {
    let desk = app.desk()?;
    let typing = desk.typing()?;
    let selection = look.accent.scale_alpha(0.45);
    let field = text_editor(desk.field.as_ref()?)
        .id(app::FIELD)
        .font(typing.font)
        .size(typing.size)
        .line_height(text::LineHeight::Relative(
            crate::engine::render::text::LINE_HEIGHT,
        ))
        .padding(0)
        .width(typing.width)
        .wrapping(typing.wrapping)
        .key_binding(|press| {
            use iced::keyboard::{Key, key::Named};
            use text_editor::{Binding, Status};
            if !matches!(press.status, Status::Focused { .. }) {
                return None;
            }
            match press.key {
                Key::Named(Named::Escape) => Some(Binding::Custom(Message::Act(Action::Escape))),
                Key::Named(Named::Enter) if press.modifiers.command() => {
                    Some(Binding::Custom(Message::Act(Action::Accept)))
                }
                _ => Binding::from_key_press(press),
            }
        })
        .on_action(Message::Typed)
        .style(move |_theme, _status| text_editor::Style {
            background: Color::TRANSPARENT.into(),
            border: border::rounded(0),
            placeholder: Color::TRANSPARENT,
            value: Color::TRANSPARENT,
            selection,
        });
    Some(pin(field).position(typing.at).into())
}

/// The name of the program, which opens Preferences, and the size of the
/// picture.
fn header<'a>(app: &'a App, look: &Look, places: &Places) -> Element<'a, Message> {
    let shown = app.motion.rest.value(app.now);
    let side = look.px(10.0);
    let is_home = matches!(app.stage, Stage::Home { .. });
    let name = glass::hint(
        look,
        name(look, app.inks.name, shown, is_home),
        t("settings_title"),
        &format!("{}   {}", command("key_comma"), t("keys_are_there")),
        tooltip::Position::Bottom,
    );

    let size = app
        .desk()
        .filter(|_| places.shows_size)
        .map(|desk| size_label(app, desk, look, shown));
    container(
        row![name, space().width(Length::Fill)]
            .push(size)
            .align_y(Vertical::Center),
    )
    .padding(Padding::ZERO.horizontal((places.header_side - side).max(0.0)))
    .height(places.header * 2.0)
    .align_y(Vertical::Center)
    .into()
}

/// The same with Shift.
pub fn shifted(key: &str) -> String {
    format!("{}+{}", command("key_shift"), t(key))
}

/// The name, with the gear of Preferences where no picture is under it.
fn name<'a>(look: &Look, label: Label, shown: f32, has_gear: bool) -> Press<'a, Message> {
    let ink = label.ink.scale_alpha(shown);
    let gear = has_gear.then(|| {
        text(colony_ui::widgets::icons::GEAR)
            .size(look.sz(13.0))
            .font(colony_ui::fonts::glyph_font())
            .color(ink)
    });
    let name = words(look, NAME, 17.0, ink).font(look.typo.bold);
    let line = row![name]
        .push(gear)
        .spacing(look.px(10.0))
        .align_y(Vertical::Center);
    plate(look, line, label, shown).on_press(Message::TogglePreferences)
}

fn size_label<'a>(
    app: &App,
    desk: &app::desk::Desk,
    look: &Look,
    shown: f32,
) -> Element<'a, Message> {
    let frame = desk.editor.document().visible();
    let zoom = desk.table.view.zoom();
    let size = t_with(
        "size",
        &[
            ("width", &frame.width.to_string()),
            ("height", &frame.height.to_string()),
        ],
    );
    let ink = app.inks.size.ink.scale_alpha(0.85 * shown);
    let mut label = row![words(look, size, 14.0, ink)].spacing(look.px(12.0));
    if zoom != 1.0 {
        let percent = (zoom * 100.0).round().max(1.0).to_string();
        label = label.push(words(
            look,
            t_with("zoom", &[("percent", &percent)]),
            14.0,
            ink,
        ));
    }
    let (name, key, action) = if desk.table.view.is_fitted() {
        ("zoom_real", command("key_one"), Action::RealSize)
    } else {
        ("zoom_fit", command("key_zero"), Action::Fit)
    };
    let button = plate(look, label, app.inks.size, shown);
    if zoom == 1.0 && desk.table.view.is_fitted() {
        // Nothing to change: the picture is whole and at its size.
        return button.into();
    }
    glass::hint(
        look,
        button.on_press(Message::Act(action)),
        t(name),
        &key,
        tooltip::Position::Bottom,
    )
}

/// Words that lie on the picture, on glass when the pointer comes or when the
/// picture would hide them.
fn plate<'a>(
    look: &Look,
    content: impl Into<Element<'a, Message>>,
    label: Label,
    shown: f32,
) -> Press<'a, Message> {
    let look = *look;
    Press::new(content, move |frame: &mut Frame, status: Status| {
        // The words keep their colour, so the glass takes the other one.
        let is_dark = label.ink.relative_luminance() > 0.5;
        let glass = if is_dark { look.glass } else { Color::WHITE };
        let resting = if label.on_glass { 0.9 } else { 0.0 };
        let strength =
            (resting + 0.6 * status.hover).min(0.92) + if status.pressed { 0.08 } else { 0.0 };
        let radius = frame.height() / 2.0;
        let pill = Path::rounded_rectangle(Point::ORIGIN, frame.size(), radius.into());
        frame.fill(
            &pill,
            Color {
                a: strength * shown,
                ..glass
            },
        );
        if status.focused {
            glass::ring(frame, label.ink, radius);
        }
    })
    .padding(Padding::from([look.px(5.0), look.px(10.0)]))
    .align(Horizontal::Center, Vertical::Center)
}

/// "Ctrl" and a key, in the words of the interface.
pub fn command(key: &str) -> String {
    let control = if cfg!(target_os = "macos") {
        "Cmd"
    } else {
        "Ctrl"
    };
    format!("{control}+{}", t(key))
}

/// All of a long picture, and where the window is in it.
fn small_view<'a>(app: &App, desk: &Desk, small: Small, look: &Look) -> Element<'a, Message> {
    let Small {
        area,
        paper,
        picture,
    } = small;
    let ratio = picture.width / area.width.max(1) as f32;
    let view = &desk.table.view;
    let shown = view.shown().to_rectangle();
    let corner = area.to_rectangle().position();
    Overview {
        tiles: desk.table.small_tiles(area, picture),
        paper,
        picture,
        shown: Rectangle::new(
            picture.position() + (shown.position() - corner) * ratio,
            shown.size() * ratio,
        ),
        opacity: app.motion.rest.value(app.now),
        on_look: Message::LookAt,
        on_scroll: |lines| Message::Pointed(Pointed::Panned(lines * SLIDE)),
        look: *look,
    }
    .into()
}

fn pile<'a>(app: &App, look: &Look, places: &Places) -> Element<'a, Message> {
    let cards = app
        .photos
        .iter()
        .map(|photo| Card {
            handle: photo.handle.clone(),
            margin: app::desk::PHOTO_MARGIN,
            name: match photo.kind {
                Kind::Unfinished => t("photo_unfinished").to_string(),
                Kind::AndMore(_) => t("photos_all").to_string(),
                Kind::File => {
                    let name = photo.path.file_name().unwrap_or_default();
                    name.to_string_lossy().into_owned()
                }
            },
            open: match photo.kind {
                Kind::Unfinished => t("photo_resume").to_string(),
                Kind::AndMore(_) => t("key_g").to_string(),
                Kind::File => {
                    let open = if photo.is_changeable {
                        t("photo_change")
                    } else {
                        t("photo_open")
                    };
                    if IS_HERE {
                        format!("{open}{}", t("photo_or_keep"))
                    } else {
                        open.to_string()
                    }
                }
            },
            on_press: match photo.kind {
                Kind::AndMore(_) => Message::OpenTable,
                _ => Message::OpenPhoto(photo.path.clone()),
            },
            on_keep: (IS_HERE && photo.kind == Kind::File).then_some(Message::KeepOnScreen),
            path: photo.path.clone(),
            has_dot: photo.kind == Kind::Unfinished,
        })
        .collect();
    let is_home = matches!(app.stage, Stage::Home { .. });
    let is_drawing = app.desk().is_some_and(|desk| desk.editor.is_busy());
    let is_typing = app
        .desk()
        .is_some_and(|desk| desk.editor.typing().is_some());
    Pile {
        cards,
        unit: places.pile_unit,
        raised: if is_home { 0.0 } else { places.pile_raised },
        // Above the bar, or at the bottom when there is none.
        row: if is_home { home::ROW } else { 204.0 },
        spreads: if is_home {
            home::Room::new(look, places).has_free_row(app)
        } else {
            !is_drawing
        },
        on_drag: (!is_home).then_some(Message::Pointed),
        opacity: app.motion.rest.value(app.now),
        landing: app.motion.landing.value(app.now),
        empty: (is_home && app.prefs.captures.show_last).then(|| Outline {
            color: look.muted,
            words: t("home_no_photos"),
            font: look.typo.regular,
        }),
        hears_keys: !is_typing,
        look: *look,
    }
    .into()
}
