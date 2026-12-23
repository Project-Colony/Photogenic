//! All the photos of some folders, by day and by month, and how one is found.

use super::photos::{self, Photo};
use jiff::civil::Date;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant, SystemTime};

/// How long the folders have to answer, all together. A disk of the network can
/// hang for ever.
const PATIENCE: Duration = Duration::from_secs(3);

#[derive(Debug, Default, PartialEq)]
pub struct Album {
    /// The newest first.
    pub photos: Vec<Photo>,
    pub days: Vec<Group>,
    pub months: Vec<Group>,
}

/// Photos of the same day, or of the same month.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Group {
    /// The place of the first one in the album.
    pub first: usize,
    pub count: usize,
    /// The bytes of their files.
    pub size: u64,
    /// The one of the first photo.
    pub date: Date,
}

impl Album {
    /// Reads `folders` in place, and says what [`stamp`] each one had. One that
    /// cannot be read is left out, and its photos are missing: the log says why.
    pub fn read(folders: &[PathBuf]) -> (Self, Vec<Option<SystemTime>>) {
        let answers = in_each(folders, |folder| {
            (stamp(folder), real(folder), photos::all(folder))
        });
        let (mut all, mut stamps, mut known) = (Vec::new(), Vec::new(), HashSet::new());
        for (folder, answer) in folders.iter().zip(answers) {
            let Some((stamp, real, photos)) = answer else {
                tracing::warn!("{} does not answer", folder.display());
                stamps.push(None);
                continue;
            };
            stamps.push(stamp);
            match photos {
                // The same folder can be there twice, by two of its names.
                Ok(photos) if known.insert(real) => all.extend(photos),
                Ok(_) => {}
                Err(error) => tracing::warn!("cannot list {}: {error}", folder.display()),
            }
        }
        photos::sort(&mut all);
        (Self::new(all), stamps)
    }

    /// `photos` are in order.
    pub fn new(photos: Vec<Photo>) -> Self {
        let day = |photo: &Photo| photo.taken.date();
        Self {
            days: groups(&photos, day),
            months: groups(&photos, |photo| day(photo).first_of_month()),
            photos,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.photos.is_empty()
    }

    /// The places of the photos that answer to `query`, the newest first.
    pub fn find(&self, query: &Query) -> Vec<usize> {
        let places = self.photos.iter().enumerate();
        places
            .filter(|(_, photo)| query.is_for(photo))
            .map(|(place, _)| place)
            .collect()
    }
}

/// When something was last added to or taken from a folder.
pub fn stamp(folder: &Path) -> Option<SystemTime> {
    folder.metadata().ok()?.modified().ok()
}

/// Whether `folder` is one of `known`, maybe by another of its names.
pub fn is_among(folder: &Path, known: &[PathBuf]) -> bool {
    let known = in_each(known, real);
    let real = real(folder);
    known.into_iter().flatten().any(|known| known == real)
}

/// The path of a folder without links.
fn real(folder: &Path) -> PathBuf {
    folder
        .canonicalize()
        .unwrap_or_else(|_| folder.to_path_buf())
}

/// What `look` says of each folder, `None` for one that takes too long. Each has
/// a thread of its own: one that hangs does not hold the others.
fn in_each<T: Send + 'static>(folders: &[PathBuf], look: fn(&Path) -> T) -> Vec<Option<T>> {
    let answers: Vec<_> = folders
        .iter()
        .cloned()
        .map(|folder| {
            let (sender, answer) = mpsc::channel();
            thread::spawn(move || sender.send(look(&folder)));
            answer
        })
        .collect();
    let end = Instant::now() + PATIENCE;
    let left = || end.saturating_duration_since(Instant::now());
    let answers = answers.into_iter();
    answers
        .map(|answer| answer.recv_timeout(left()).ok())
        .collect()
}

fn groups(photos: &[Photo], key: impl Fn(&Photo) -> Date) -> Vec<Group> {
    let mut first = 0;
    photos
        .chunk_by(|a, b| key(a) == key(b))
        .map(|photos| {
            let group = Group {
                first,
                count: photos.len(),
                size: photos.iter().map(|photo| photo.size).sum(),
                date: photos[0].taken.date(),
            };
            first += photos.len();
            group
        })
        .collect()
}

/// What was typed to find a photo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Query {
    /// What is known of the date. Several months can start with the same
    /// letters.
    Date {
        day: Option<i8>,
        months: Vec<i8>,
        year: Option<i16>,
    },
    /// A part of the name of the file, which can have the program in it.
    Name(String),
}

/// In French, then in English, without their accents.
const MONTHS: [[&str; 2]; 12] = [
    ["janvier", "january"],
    ["fevrier", "february"],
    ["mars", "march"],
    ["avril", "april"],
    ["mai", "may"],
    ["juin", "june"],
    ["juillet", "july"],
    ["aout", "august"],
    ["septembre", "september"],
    ["octobre", "october"],
    ["novembre", "november"],
    ["decembre", "december"],
];

impl Query {
    /// `None` as long as nothing was typed. A date starts with the day, in both
    /// languages: "12/11", "12 novembre", "11/2026", "2026-11-12".
    pub fn read(words: &str) -> Option<Self> {
        let words = plain(words.trim());
        let date = date(&words);
        (!words.is_empty()).then(|| date.unwrap_or(Self::Name(words)))
    }

    fn is_for(&self, photo: &Photo) -> bool {
        match self {
            Self::Date { day, months, year } => {
                let date = photo.taken.date();
                day.is_none_or(|day| day == date.day())
                    && (months.is_empty() || months.contains(&date.month()))
                    && year.is_none_or(|year| year == date.year())
            }
            Self::Name(part) => {
                let name = photo.path.file_name().unwrap_or_default();
                plain(&name.to_string_lossy()).contains(part)
            }
        }
    }
}

fn date(words: &str) -> Option<Query> {
    enum Part {
        Day(i8),
        Months(Vec<i8>),
        Year(i16),
    }
    let is_between = |sign: char| "/-. ".contains(sign);
    let parts = words.split(is_between).filter(|part| !part.is_empty());
    let parts: Option<Vec<_>> = parts
        .map(|part| match part.parse::<i16>() {
            Ok(number @ 1..=31) if part.len() <= 2 => Some(Part::Day(number as i8)),
            Ok(year @ 1990..=2100) => Some(Part::Year(year)),
            Ok(_) => None,
            Err(_) => {
                // Three letters: "mar" is a month, "ma" could be anything.
                let is_one = |names: &[&str; 2]| names.iter().any(|name| name.starts_with(part));
                let months = (1..).zip(&MONTHS).filter(|(_, names)| is_one(names));
                let months: Vec<_> = months.map(|(month, _)| month).collect();
                (part.len() >= 3 && !months.is_empty()).then_some(Part::Months(months))
            }
        })
        .collect();
    let month = |number: i8| (1..=12).contains(&number).then(|| vec![number]);
    let (day, months, year) = match &parts?[..] {
        [Part::Day(day)] => (Some(*day), Vec::new(), None),
        [Part::Year(year)] => (None, Vec::new(), Some(*year)),
        [Part::Months(months)] => (None, months.clone(), None),
        [Part::Months(months), Part::Year(year)] => (None, months.clone(), Some(*year)),
        [Part::Day(day), Part::Months(months)] => (Some(*day), months.clone(), None),
        [Part::Day(day), Part::Months(months), Part::Year(year)] => {
            (Some(*day), months.clone(), Some(*year))
        }
        [Part::Day(day), Part::Day(number)] => (Some(*day), month(*number)?, None),
        [Part::Day(day), Part::Day(number), Part::Year(year)]
        | [Part::Year(year), Part::Day(number), Part::Day(day)] => {
            (Some(*day), month(*number)?, Some(*year))
        }
        // The year in two digits.
        [Part::Day(day), Part::Day(number), Part::Day(year)] => {
            (Some(*day), month(*number)?, Some(2000 + i16::from(*year)))
        }
        [Part::Day(number), Part::Year(year)] | [Part::Year(year), Part::Day(number)] => {
            (None, month(*number)?, Some(*year))
        }
        _ => return None,
    };
    Some(Query::Date { day, months, year })
}

/// In small letters, without the accents of French.
fn plain(words: &str) -> String {
    let letters = words.chars().flat_map(char::to_lowercase);
    letters
        .map(|letter| match letter {
            'à' | 'â' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' => 'i',
            'ô' | 'ö' => 'o',
            'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            letter => letter,
        })
        .collect()
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use jiff::civil::date as day;

    pub fn photo(name: &str, taken: Date) -> Photo {
        Photo {
            path: PathBuf::from(format!("/photos/{name}.png")),
            taken: taken.at(12, 0, 0, 0),
            size: 100,
            modified: SystemTime::UNIX_EPOCH,
        }
    }

    fn album() -> Album {
        Album::new(vec![
            photo("a-firefox", day(2026, 12, 22)),
            photo("b-Éditeur", day(2026, 12, 22)),
            photo("c", day(2026, 12, 12)),
            photo("d-kitty", day(2026, 11, 12)),
            photo("e-firefox", day(2025, 7, 12)),
            photo("f", day(2025, 6, 1)),
        ])
    }

    #[test]
    fn the_days_and_the_months_follow_the_photos() {
        let album = album();
        let days: Vec<_> = album
            .days
            .iter()
            .map(|day| (day.first, day.count))
            .collect();
        assert_eq!(days, [(0, 2), (2, 1), (3, 1), (4, 1), (5, 1)]);
        let months: Vec<_> = album
            .months
            .iter()
            .map(|month| (month.first, month.count, month.size))
            .collect();
        assert_eq!(months, [(0, 3, 300), (3, 1, 100), (4, 1, 100), (5, 1, 100)]);
        assert!(Album::default().is_empty() && Album::new(Vec::new()).days.is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_with_two_names_shows_its_photos_once() {
        let folder = crate::preferences::tests::Folder::new("album-link");
        let real = folder.0.join("captures");
        std::fs::create_dir(&real).unwrap();
        std::fs::write(real.join("a.png"), "").unwrap();
        let link = folder.0.join("link");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        let missing = folder.0.join("missing");

        let (album, stamps) = Album::read(&[link.clone(), missing.clone(), real.clone()]);
        assert_eq!(album.photos.len(), 1);
        assert_eq!(album.photos[0].path, link.join("a.png"));
        assert!(stamps[0].is_some() && stamps[1].is_none() && stamps[0] == stamps[2]);
        assert!(is_among(&link, &[missing.clone(), real]));
        assert!(!is_among(&folder.0, &[missing, link]));
    }

    #[test]
    fn a_folder_that_never_answers_does_not_hold_the_others() {
        let folders = ["quick", "stuck"].map(PathBuf::from);
        let start = Instant::now();
        let answers = in_each(&folders, |folder| {
            if folder.ends_with("stuck") {
                thread::sleep(PATIENCE * 20);
            }
        });
        assert_eq!(answers, [Some(()), None]);
        assert!(start.elapsed() < PATIENCE * 2);
    }

    #[test]
    fn a_date_or_a_part_of_the_name_finds_photos() {
        let album = album();
        for (words, places) in [
            ("12/11", &[3][..]),
            ("12/", &[2, 3, 4]),
            ("12", &[2, 3, 4]),
            ("12.12.2026", &[2]),
            ("22/12/26", &[0, 1]),
            ("2026-11-12", &[3]),
            ("11/2026", &[3]),
            ("2025", &[4, 5]),
            ("décembre", &[0, 1, 2]),
            ("Dec 2025", &[]),
            ("12 nov", &[3]),
            ("jui", &[4, 5]),
            ("12 july 2025", &[4]),
            ("FireFox", &[0, 4]),
            ("edit", &[1]),
            ("99/99", &[]),
            ("nothing", &[]),
        ] {
            let query = Query::read(words).unwrap();
            assert_eq!(album.find(&query), places, "{words}: {query:?}");
        }
        assert_eq!(Query::read("  "), None);
        // Not a month and not a date: a part of a name.
        for words in ["1080", "ma", "mail", "13/13", "a/b"] {
            let query = Query::read(words).unwrap();
            assert_eq!(query, Query::Name(words.to_string()));
        }
    }
}
