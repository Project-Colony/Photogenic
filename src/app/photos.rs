//! Making the photos of the pile from the last captures of the folder.

use super::desk::PHOTO_SCALE;
use super::{App, Message};
use crate::engine::background;
use crate::engine::photos::{self, latest};
use crate::engine::render::card;
use crate::i18n::{self, Locale};
use colony_ui::ui_font;
use iced::advanced::image::Handle;
use iced::{Font, Task};
use jiff::{Timestamp, ZonedDateTime, tz::TimeZone};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

const COUNT: usize = 5;

#[derive(Debug, Clone)]
pub struct Photo {
    pub path: PathBuf,
    pub handle: Handle,
}

impl App {
    /// Looks at the folder again. `is_new` when a capture was just added.
    pub(super) fn load_photos(&self, is_new: bool) -> Task<Message> {
        let captures = &self.prefs.captures;
        let Some(folder) = captures.folder().filter(|_| captures.show_last) else {
            return Task::done(Message::Photos(Some(Vec::new()), false));
        };
        let (font, locale) = (ui_font(), i18n::locale());
        Task::perform(
            background::run(move || develop(&folder, font, locale)),
            move |photos| Message::Photos(photos, is_new),
        )
    }
}

/// A file that cannot be read is left out: it is not the place to say so, and a
/// click on it could do nothing.
fn develop(folder: &Path, font: Font, locale: Locale) -> Vec<Photo> {
    let now = ZonedDateTime::now();
    let found = latest(folder, COUNT).unwrap_or_else(|error| {
        tracing::warn!("cannot list {}: {error}", folder.display());
        Vec::new()
    });
    std::thread::scope(|scope| {
        let workers: Vec<_> = found
            .into_iter()
            .map(|photo| {
                let caption = caption(photo.taken, &now, locale);
                scope.spawn(move || {
                    let (width, height) = card::PICTURE;
                    let picture =
                        photos::thumbnail(&photo, width * PHOTO_SCALE, height * PHOTO_SCALE)
                            .ok()?;
                    let card = card::card(&picture, &caption, font, PHOTO_SCALE);
                    let (width, height) = card.dimensions();
                    Some(Photo {
                        path: photo.path,
                        handle: Handle::from_rgba(width, height, card.into_raw()),
                    })
                })
            })
            .collect();
        workers
            .into_iter()
            .filter_map(|worker| worker.join().ok().flatten())
            .collect()
    })
}

/// The time of today's captures, the day of the others.
fn caption(taken: SystemTime, now: &ZonedDateTime, locale: Locale) -> String {
    let Ok(taken) = Timestamp::try_from(taken) else {
        return String::new();
    };
    let taken = taken.to_zoned_datetime(TimeZone::system());
    let format = match (taken.date() == now.date(), locale) {
        (true, _) => "%H:%M",
        (false, Locale::Fr) => "%d/%m/%Y",
        (false, Locale::En) => "%-d %b %Y",
    };
    taken.strftime(format).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::tests::with_globals;
    use crate::preferences::tests::Folder;
    use std::time::Duration;

    #[test]
    fn a_photo_says_its_time_today_and_its_day_after() {
        let now = ZonedDateTime::now();
        let taken = SystemTime::now();
        assert_eq!(
            caption(taken, &now, Locale::En),
            now.strftime("%H:%M").to_string()
        );
        let old = taken - Duration::from_secs(40 * 86_400);
        let french = caption(old, &now, Locale::Fr);
        assert_eq!(french.split('/').count(), 3, "{french}");
    }

    #[test]
    fn a_damaged_file_does_not_hide_the_others() {
        with_globals(|| {
            let folder = Folder::new("pile");
            for name in ["a.png", "b.png"] {
                image::RgbaImage::new(40, 30)
                    .save(folder.0.join(name))
                    .unwrap();
            }
            std::fs::write(folder.0.join("broken.png"), "not a picture").unwrap();
            let photos = develop(&folder.0, ui_font(), Locale::En);
            assert_eq!(photos.len(), 2);
            assert!(develop(&folder.0.join("missing"), ui_font(), Locale::En).is_empty());
        });
    }
}
