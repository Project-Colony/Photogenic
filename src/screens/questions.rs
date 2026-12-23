//! The questions that wait for an answer, over everything else.

use super::panels::over_everything;
use super::places::Places;
use crate::app::album::ToBin;
use crate::app::as_photo::{CAPTION, ratio};
use crate::app::leftover::Leftover;
use crate::app::{self, After, App, Message, Way};
use crate::dates;
use crate::i18n::{self, t, t_with};
use crate::ui::Look;
use crate::ui::glass::{Weight, bold, button, panel, words};
use iced::alignment::{Horizontal, Vertical};
use iced::widget::{
    Column, Row, column, container, image, pin, scrollable, space, stack, text_input,
};
use iced::{Color, Element, Length, Padding, Point, Size};

type Answers = Vec<(&'static str, Weight, Message)>;

/// A title, what there is to know, and the answers. The panel keeps the clicks
/// on it: only one beside it closes it.
fn ask<'a>(
    look: &Look,
    places: &Places,
    title: &str,
    details: Vec<Element<'a, Message>>,
    answers: Answers,
) -> Element<'a, Message> {
    let answers = answers
        .into_iter()
        .map(|(words, weight, message)| button(look, t(words), weight, message).into());
    let answers = Row::with_children(answers)
        .spacing(look.px(8.0))
        .wrap()
        .vertical_spacing(look.px(8.0));
    let content = column![bold(look, title, 16.0, look.glass_ink)]
        .extend(details)
        .push(space().height(look.px(8.0)))
        .push(answers)
        .spacing(look.px(8.0));
    // In the smallest window, the answers are under the end of it.
    let content = scrollable(container(content).padding(look.px(24.0)));
    over_everything(iced::widget::opaque(
        panel(look, content).max_width(look.px(600.0).min(places.window.width - 32.0)),
    ))
}

pub fn about_work<'a>(
    app: &App,
    after: &After,
    look: &Look,
    places: &Places,
) -> Element<'a, Message> {
    let is_kept = app.prefs.captures.keep_files;
    let (title, done, leave) = match after {
        After::Close | After::Stay => (
            "question_close",
            if is_kept {
                "question_copy_save_close"
            } else {
                "question_copy_close"
            },
            "question_close_anyway",
        ),
        After::Table => (
            "question_table",
            if is_kept {
                "question_copy_and_save"
            } else {
                "question_copy"
            },
            "question_table_anyway",
        ),
        After::Open(_) | After::Show(_) => (
            "question_replace",
            if is_kept {
                "question_copy_and_save"
            } else {
                "question_copy"
            },
            "question_replace_anyway",
        ),
    };
    let answers = vec![
        (
            done,
            Weight::Main,
            Message::Finish(Way::Done, after.clone()),
        ),
        (leave, Weight::Other, Message::Discard(after.clone())),
        ("question_back", Weight::Other, Message::CloseSheet),
    ];
    let detail = words(look, t("question_detail"), 13.0, look.glass_muted);
    ask(look, places, t(title), vec![detail.into()], answers)
}

/// The first photo still shows what the mask hides.
pub fn about_the_first<'a>(
    leftover: &Leftover,
    look: &Look,
    places: &Places,
) -> Element<'a, Message> {
    let sentence = |key| words(look, t(key), 13.0, look.glass_muted).into();
    let ends = leftover.way.is_some();
    let no = ("question_back", Weight::Other, Message::CloseSheet);
    let (title, details, answers) = match &leftover.files[..] {
        // No file shows it, and nothing can be done from here.
        [] => {
            let go_on = if ends { "first_done" } else { "first_close" };
            (
                "first_copy_title",
                vec![sentence("first_copy_only")],
                vec![(go_on, Weight::Main, Message::AnswerLeftover(false)), no],
            )
        }
        files => {
            let one_or = |one, several| if files.len() == 1 { one } else { several };
            let mut details = vec![sentence(one_or("first_file", "first_files"))];
            let names = files.iter().map(|file| app::short(file));
            details.extend(names.map(|name| words(look, name, 13.0, look.glass_ink).into()));
            details.push(sentence(if leftover.was_copied {
                "first_copied"
            } else {
                "first_history"
            }));
            let (to_bin, keep) = if ends {
                (
                    one_or("first_bin_done", "firsts_bin_done"),
                    one_or("first_keep_done", "firsts_keep_done"),
                )
            } else {
                (
                    one_or("first_bin", "firsts_bin"),
                    one_or("first_keep", "firsts_keep"),
                )
            };
            let answers = vec![
                (to_bin, Weight::Main, Message::AnswerLeftover(true)),
                (keep, Weight::Other, Message::AnswerLeftover(false)),
                no,
            ];
            (one_or("first_title", "firsts_title"), details, answers)
        }
    };
    ask(look, places, t(title), details, answers)
}

/// The photos that would go to the bin, by their names.
pub fn about_the_bin<'a>(photos: &ToBin, look: &Look, places: &Places) -> Element<'a, Message> {
    let locale = i18n::locale();
    let total = photos.paths.len();
    let title = match total {
        1 => t("bin_one").to_string(),
        _ => t_with("bin_several", &[("count", &dates::count(total, locale))]),
    };
    let lines = photos.lines.iter().map(|[name, when]| {
        Row::new()
            .push(words(look, name, 13.0, look.glass_ink).width(Length::Fill))
            .push(words(look, when, 13.0, look.glass_muted))
            .spacing(look.px(14.0))
            .into()
    });
    let mut list = Column::with_children(lines).spacing(look.px(5.0));
    let more = total - photos.lines.len();
    if more > 0 {
        let more = t_with("and_more", &[("count", &dates::count(more, locale))]);
        list = list.push(words(look, more, 13.0, look.glass_muted));
    }
    let list = container(scrollable(
        container(list).padding(Padding::ZERO.right(look.px(16.0))),
    ))
    .max_height((places.window.height - look.px(230.0)).clamp(40.0, look.px(260.0)));
    let detail = match total {
        1 => "bin_detail_one",
        _ => "bin_detail",
    };
    let detail = t_with(detail, &[("size", &dates::size(photos.size, locale))]);
    let mut details = vec![
        list.into(),
        words(look, detail, 13.0, look.glass_muted).into(),
    ];
    if photos.has_work {
        details.push(words(look, t("bin_work"), 13.0, look.glass_error).into());
    }
    let answers = vec![
        ("photo_bin", Weight::Main, Message::PutInBin),
        ("bin_keep", Weight::Other, Message::CloseSheet),
    ];
    ask(look, places, &title, details, answers)
}

/// The picture in its white frame. The line is typed where it will be.
pub fn as_photo<'a>(app: &'a App, look: &Look, places: &Places) -> Element<'a, Message> {
    let Some(framed) = &app.framed else {
        return space().into();
    };
    let parts = framed.parts();
    let whole = Size::new(parts.width as f32, parts.height as f32);
    let room = Size::new(
        (places.window.width - 60.0).min(look.px(560.0)),
        places.window.height - look.px(190.0),
    );
    let ratio = ratio(whole, room);
    let size = whole * ratio;
    let photo: Element<'a, Message> = match &framed.photo {
        Some(photo) => image(photo.clone())
            .width(size.width)
            .height(size.height)
            .into(),
        None => container(words(look, t("opening"), 13.0, look.glass_muted))
            .center_x(size.width)
            .center_y(size.height)
            .into(),
    };
    let ink = Color::from_rgb8(0x44, 0x44, 0x44);
    let (accent, muted) = (look.accent, Color::from_rgb8(0x8a, 0x8a, 0x8a));
    // A small photo is written on in letters that can still be read here.
    let letter = (parts.caption_size * ratio).clamp(11.0, 30.0);
    let height = letter * 1.7;
    let width = (size.width - 2.0 * parts.margin as f32 * ratio) * 0.86;
    let field = text_input(t("photo_caption"), &framed.caption)
        .id(CAPTION)
        .on_input(Message::TypeCaption)
        .on_submit(Message::Act(app::Action::Accept))
        .font(look.typo.regular)
        .size(letter)
        .padding(0)
        .align_x(Horizontal::Center)
        .style(move |_theme, _status| text_input::Style {
            background: Color::TRANSPARENT.into(),
            border: iced::border::rounded(3).color(accent).width(1.5),
            icon: muted,
            placeholder: muted,
            value: ink,
            selection: accent.scale_alpha(0.4),
        });
    let field = container(field).center_x(width).center_y(height);
    let at = Point::new(
        (size.width - width) / 2.0,
        parts.caption * ratio - height / 2.0,
    );
    let photo = stack![photo, pin(field).position(at)]
        .width(size.width)
        .height(size.height);
    let keeps = app.prefs.captures.keep_files;
    let detail = t(if keeps {
        "photo_sent_and_saved"
    } else {
        "photo_sent"
    });
    let answers = Row::new()
        .push(button(
            look,
            t("photo_send"),
            Weight::Main,
            Message::Act(app::Action::Accept),
        ))
        .push(button(
            look,
            t("question_back"),
            Weight::Other,
            Message::CloseSheet,
        ))
        .spacing(look.px(8.0))
        .align_y(Vertical::Center);
    let content = column![
        photo,
        words(look, detail, 13.0, look.glass_muted).align_x(Horizontal::Center),
        answers,
    ]
    .spacing(look.px(10.0))
    .align_x(Horizontal::Center);
    over_everything(iced::widget::opaque(
        panel(look, content)
            .padding(look.px(16.0))
            .max_width(places.window.width - 16.0),
    ))
}
