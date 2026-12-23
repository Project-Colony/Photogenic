//! Making the photos of the pile and of the table from the files.

use super::{App, Message};
use crate::dates;
use crate::engine::photos::{self, Photo as File};
use crate::engine::render::{card, flatten, text};
use crate::engine::{background, unfinished};
use crate::i18n::{self, Locale};
use colony_ui::ui_font;
use iced::advanced::image::Handle;
use iced::{Font, Point, Task};
use image::RgbaImage;
use jiff::ZonedDateTime;
use jiff::civil::Date;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

/// How many lie in the corner.
const COUNT: usize = 5;
/// The size of the photos of the pile, in their own pixels.
const PHOTO_SCALE: f32 = 3.0;

/// A photo of the pile.
#[derive(Debug, Clone)]
pub struct Photo {
    pub path: PathBuf,
    pub handle: Handle,
    pub kind: Kind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    File,
    /// Work that a stopped Photogenic has left.
    Unfinished,
    /// The last one of the row, with so many more behind it: it opens the
    /// table.
    AndMore(usize),
}

impl App {
    /// Looks at the folder again. `is_new` when a capture was just added.
    pub(super) fn load_photos(&self, is_new: bool) -> Task<Message> {
        let captures = &self.prefs.captures;
        let Some(folder) = captures.folder().filter(|_| captures.show_last) else {
            return Task::done(Message::Photos(Some(Vec::new()), false));
        };
        let (font, locale) = (ui_font(), i18n::locale());
        let works = self.left_behind();
        Task::perform(
            background::run(move || develop(&folder, &works, font, locale)),
            move |photos| Message::Photos(photos, is_new),
        )
    }

    /// The work that another Photogenic has left, and that is not on the table
    /// now.
    pub(super) fn left_behind(&self) -> Vec<PathBuf> {
        let works = self.session_folder.as_deref().map(unfinished::left_behind);
        let mut works = works.unwrap_or_default();
        works.retain(|work| Some(work) != self.recovery.source.as_ref());
        works
    }
}

/// A file that cannot be read is left out: it is not the place to say so, and a
/// click on it could do nothing.
fn develop(folder: &Path, works: &[PathBuf], font: Font, locale: Locale) -> Vec<Photo> {
    let today = ZonedDateTime::now().date();
    let found = photos::all(folder).unwrap_or_else(|error| {
        tracing::warn!("cannot list {}: {error}", folder.display());
        Vec::new()
    });
    let works = works.iter().take(1).filter_map(|path| {
        let time = path.metadata().ok()?.modified().ok()?;
        let caption = dates::caption(photos::local(time)?, today, locale);
        Some(Photo {
            handle: develop_one(path, &caption, font, PHOTO_SCALE)?,
            path: path.clone(),
            kind: Kind::Unfinished,
        })
    });
    let works: Vec<_> = works.collect();
    let room = COUNT - works.len();
    let hidden = found.len().saturating_sub(room);
    // One at a time: five large files at once would fill the memory.
    let files = found
        .iter()
        .filter_map(|file| of_the_pile(file, 0, font, locale, today))
        .take(room);
    let mut photos: Vec<_> = works.into_iter().chain(files).collect();
    if hidden > 0
        && let Some(last) = photos.last_mut()
        && last.kind == Kind::File
        && let Some(file) = found.iter().find(|file| file.path == last.path)
        && let Some(more) = of_the_pile(file, hidden, font, locale, today)
    {
        *last = more;
    }
    photos
}

/// `more` is how many photos are behind this one.
fn of_the_pile(file: &File, more: usize, font: Font, locale: Locale, today: Date) -> Option<Photo> {
    let (width, height) = inside(PHOTO_SCALE);
    let mut picture = photos::thumbnail(&file.path, width, height).ok()?;
    let mut caption = dates::caption(file.taken, today, locale);
    if more > 0 {
        caption = i18n::t_in(locale, "photos_all").to_string();
        write_over(
            &mut picture,
            &format!("+{}", dates::count(more, locale)),
            font,
        );
    }
    Some(Photo {
        path: file.path.clone(),
        handle: handle(&card::card(&picture, &caption, font, PHOTO_SCALE)),
        kind: if more > 0 {
            Kind::AndMore(more)
        } else {
            Kind::File
        },
    })
}

/// Large white letters on a picture that is darker for them.
fn write_over(picture: &mut RgbaImage, words: &str, font: Font) {
    for pixel in picture.pixels_mut() {
        for channel in &mut pixel.0[..3] {
            *channel = (f32::from(*channel) * 0.4) as u8;
        }
        pixel.0[3] = 255;
    }
    let (width, height) = picture.dimensions();
    let middle = Point::new(width as f32 / 2.0, height as f32 / 2.0);
    card::write_on(picture, words, font, height as f32 * 0.26, middle);
}

/// The pixels of the picture inside the frame of a small photo.
fn inside(unit: f32) -> (u32, u32) {
    let (width, height) = card::PICTURE;
    let pixels = |points: u32| (points as f32 * unit).round() as u32;
    (pixels(width), pixels(height))
}

/// The photo of a file, or of unfinished work, `unit` pixels in a point. `None`
/// when it cannot be read.
pub fn develop_one(path: &Path, caption: &str, font: Font, unit: f32) -> Option<Handle> {
    let (width, height) = inside(unit);
    let picture = if unfinished::is_unfinished(path) {
        let work = unfinished::open(path).ok()?;
        photos::middle_of(&flatten(&work), width, height)
    } else {
        photos::thumbnail(path, width, height).ok()?
    };
    Some(handle(&card::card(&picture, caption, font, unit)))
}

fn handle(picture: &RgbaImage) -> Handle {
    let (width, height) = picture.dimensions();
    Handle::from_rgba(width, height, picture.as_raw().clone())
}

/// What stands for a photo that is not there yet, or that cannot be read.
pub fn blank(is_damaged: bool) -> Handle {
    static BLANKS: LazyLock<[Handle; 2]> = LazyLock::new(|| {
        [false, true].map(|is_damaged| {
            let (width, height) = inside(2.0);
            let grey = image::Rgba([206, 211, 208, 255]);
            let mut picture = RgbaImage::from_pixel(width, height, grey);
            if is_damaged {
                let middle = Point::new(width as f32 / 2.0, height as f32 / 2.0);
                let size = height as f32 * 0.5;
                card::write_on(&mut picture, "?", text::caption_font(false), size, middle);
            }
            handle(&card::card(&picture, "", text::caption_font(false), 2.0))
        })
    });
    BLANKS[usize::from(is_damaged)].clone()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::tests::with_globals;
    use crate::engine::negative::tests::drawn;
    use crate::preferences::tests::Folder;

    fn kinds(photos: &[Photo]) -> Vec<Kind> {
        photos.iter().map(|photo| photo.kind).collect()
    }

    fn save(folder: &Folder, names: impl IntoIterator<Item = String>) {
        for name in names {
            RgbaImage::new(40, 30).save(folder.0.join(name)).unwrap();
        }
    }

    #[test]
    fn a_damaged_file_does_not_hide_the_others() {
        with_globals(|| {
            let folder = Folder::new("pile");
            save(&folder, ["a.png", "b.png"].map(String::from));
            std::fs::write(folder.0.join("broken.png"), "not a picture").unwrap();
            let develop = |folder: &Path| develop(folder, &[], ui_font(), Locale::En);
            assert_eq!(kinds(&develop(&folder.0)), [Kind::File; 2]);
            assert!(develop(&folder.0.join("missing")).is_empty());
        });
    }

    #[test]
    fn the_last_photo_of_a_long_row_says_how_many_there_are() {
        with_globals(|| {
            let folder = Folder::new("pile-more");
            save(&folder, (1..=5).map(|number| format!("{number}.png")));
            let works = Folder::new("pile-work");
            let bench = unfinished::Bench::new(&works.0).unwrap();
            bench.write(&drawn()).unwrap();
            drop(bench);
            let left = unfinished::left_behind(&works.0);

            let develop = |works: &[PathBuf]| develop(&folder.0, works, ui_font(), Locale::En);
            assert_eq!(kinds(&develop(&[])), [Kind::File; 5]);
            save(&folder, (6..=9).map(|number| format!("{number}.png")));
            let row = develop(&[]);
            assert_eq!(kinds(&row)[3..], [Kind::File, Kind::AndMore(4)]);
            let row = develop(&left);
            assert_eq!(row[0].kind, Kind::Unfinished);
            assert_eq!((row.len(), row[4].kind), (5, Kind::AndMore(5)));
        });
    }
}
