//! Sending the picture as a photo: in the white frame of the pile, with the time
//! or a typed line under it.

use super::{After, App, Message, Sheet, Way};
use crate::dates;
use crate::engine::background;
use crate::engine::photos::Photo as File;
use crate::engine::render::card::{self, Parts};
use crate::engine::render::{flatten, text};
use crate::i18n;
use iced::advanced::image::Handle;
use iced::widget::operation;
use iced::{Size, Task};
use jiff::ZonedDateTime;

/// The field for the line under the photo.
pub const CAPTION: &str = "caption";
/// More would be written too small to be read.
const LONGEST: usize = 60;
/// The largest side of the photo that is shown before it is sent, in pixels.
const LARGEST: u32 = 900;

pub struct Framed {
    pub caption: String,
    /// The photo without its line, `None` while it is being drawn.
    pub photo: Option<Handle>,
    /// Its picture, and the pixels in a point, to know where the line goes.
    picture: (u32, u32),
    unit: f32,
}

impl Framed {
    /// The parts of the photo, for one that is `width` wide in the window, and how
    /// much smaller that is.
    pub fn parts(&self) -> Parts {
        Parts::new(self.picture, self.unit)
    }
}

impl App {
    /// Shows the picture in its frame, ready for another line than the time.
    pub(super) fn open_frame(&mut self) -> Task<Message> {
        let taken = self.earlier.first().and_then(|first| first.file.clone());
        let taken = taken.and_then(File::read).map(|file| file.taken);
        let Some(desk) = self.desk_mut() else {
            return Task::none();
        };
        desk.release();
        desk.editor.finish_text();
        let document = desk.editor.document().snapshot();
        let now = ZonedDateTime::now();
        let caption = dates::caption(
            taken.unwrap_or_else(|| now.datetime()),
            now.date(),
            i18n::locale(),
        );
        let visible = document.visible();
        let whole = (visible.width, visible.height);
        let picture = smaller(whole);
        // As large in the window as on the real one.
        let unit = card::unit_for(whole) * picture.0 as f32 / whole.0.max(1) as f32;
        self.framed = Some(Framed {
            caption,
            photo: None,
            picture,
            unit,
        });
        self.sheet = Some(Sheet::Photo);
        let draw = move || {
            let small = image::imageops::thumbnail(&flatten(&document), picture.0, picture.1);
            let photo = card::card(&small, "", text::caption_font(false), unit);
            Handle::from_rgba(photo.width(), photo.height(), photo.into_raw())
        };
        Task::batch([
            Task::perform(background::run(draw), Message::Framed),
            operation::focus(CAPTION),
            operation::select_all(CAPTION),
        ])
    }

    pub(super) fn frame_drawn(&mut self, photo: Option<Handle>) {
        if let Some(framed) = &mut self.framed {
            framed.photo = photo;
        }
    }

    pub(super) fn type_caption(&mut self, words: String) {
        if let Some(framed) = &mut self.framed {
            framed.caption = words.chars().take(LONGEST).collect();
        }
    }

    pub(super) fn send_as_photo(&mut self) -> Task<Message> {
        self.sheet = None;
        let Some(framed) = self.framed.take() else {
            return Task::none();
        };
        let words = framed.caption.trim().to_string();
        self.end(Way::Photo(words), After::Close)
    }
}

fn smaller((width, height): (u32, u32)) -> (u32, u32) {
    let ratio = (LARGEST as f32 / width.max(height).max(1) as f32).min(1.0);
    let side = |length: u32| ((length as f32 * ratio).round() as u32).max(1);
    (side(width), side(height))
}

/// How much smaller a photo of `size` has to be to fit in `room`.
pub fn ratio(size: Size, room: Size) -> f32 {
    (room.width / size.width)
        .min(room.height / size.height)
        .min(1.0)
}
