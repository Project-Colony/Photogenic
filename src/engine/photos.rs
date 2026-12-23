//! The pictures of a folder, as photos: when each was taken, and a small one of
//! it.

use super::open::{self, OpenError};
use image::RgbaImage;
use jiff::Timestamp;
use jiff::civil::DateTime;
use jiff::tz::TimeZone;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Photo {
    pub path: PathBuf,
    /// In the time of the place where the computer is.
    pub taken: DateTime,
    pub size: u64,
    /// When the file was last written, which tells that it has changed.
    pub modified: SystemTime,
}

/// Every picture of `folder`, the newest first. The folders in it are not
/// opened. A folder that does not exist yet has none.
pub fn all(folder: &Path) -> io::Result<Vec<Photo>> {
    let entries = match folder.read_dir() {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        entries => entries?,
    };
    let photos = entries.filter_map(|entry| Photo::read(entry.ok()?.path()));
    let mut photos: Vec<_> = photos.collect();
    sort(&mut photos);
    Ok(photos)
}

/// The newest first. The name breaks a tie.
pub fn sort(photos: &mut [Photo]) {
    photos.sort_by(|a, b| (b.taken, &b.path).cmp(&(a.taken, &a.path)));
}

impl Photo {
    /// `None` for what is not a picture that can be opened.
    pub fn read(path: PathBuf) -> Option<Self> {
        let extension = path.extension()?.to_ascii_lowercase();
        let is_picture = ["png", "jpg", "jpeg", "webp"]
            .iter()
            .any(|known| extension == *known);
        let details = path.metadata().ok().filter(|_| is_picture)?;
        if !details.is_file() {
            return None;
        }
        let modified = details.modified().ok()?;
        Some(Self {
            taken: time_in(&path.file_stem()?.to_string_lossy()).or_else(|| local(modified))?,
            size: details.len(),
            modified,
            path,
        })
    }
}

pub fn local(time: SystemTime) -> Option<DateTime> {
    let time = Timestamp::try_from(time).ok()?;
    Some(time.to_zoned_datetime(TimeZone::system()).datetime())
}

/// The time in the name of a capture, as most programs write it:
/// "2026-12-22-140733_hyprshot", "Screenshot from 2026-12-22 14-07-33". A copy
/// of the file or a change of disk gives it another date, not another name.
fn time_in(name: &str) -> Option<DateTime> {
    /// The year, the month, the day, then the hour, the minute and the second.
    const DIGITS: usize = 14;
    let signs: Vec<char> = name.chars().collect();
    let starts = (0..signs.len()).filter(|start| {
        let is_first = *start == 0 || !signs[start - 1].is_ascii_digit();
        is_first && signs[*start].is_ascii_digit()
    });
    let mut times = starts.filter_map(|start| {
        let mut digits = Vec::with_capacity(DIGITS);
        let mut is_after_digit = true;
        for sign in &signs[start..] {
            match sign.to_digit(10) {
                Some(digit) => digits.push(i16::try_from(digit).ok()?),
                // One or two signs between two numbers, never a word.
                None if "-_.: Tt".contains(*sign) || is_after_digit && *sign == 'h' => {}
                None => return None,
            }
            is_after_digit = sign.is_ascii_digit();
            if digits.len() == DIGITS {
                break;
            }
        }
        if digits.len() < DIGITS {
            return None;
        }
        let number = |from: usize, to: usize| {
            digits[from..to]
                .iter()
                .fold(0, |number, digit| number * 10 + digit)
        };
        let part = |from: usize| i8::try_from(number(from, from + 2)).ok();
        let year = Some(number(0, 4)).filter(|year| (1990..=2100).contains(year))?;
        DateTime::new(year, part(4)?, part(6)?, part(8)?, part(10)?, part(12)?, 0).ok()
    });
    times.next()
}

/// The middle of `photo`, exactly as large as asked. It is made from the
/// finished file, where nothing hidden is left, and kept nowhere.
/// With the bytes of the file, for who has to know it again.
pub fn thumbnail(photo: &Path, width: u32, height: u32) -> Result<(RgbaImage, Vec<u8>), OpenError> {
    let (picture, bytes) = open::for_a_photo(photo)?;
    Ok((middle_of(&picture, width, height), bytes))
}

pub fn middle_of(picture: &RgbaImage, width: u32, height: u32) -> RgbaImage {
    let (whole_width, whole_height) = picture.dimensions();
    let scale = (whole_width as f32 / width as f32).min(whole_height as f32 / height as f32);
    let part = |length: u32, whole: u32| ((length as f32 * scale).round() as u32).clamp(1, whole);
    let (part_width, part_height) = (part(width, whole_width), part(height, whole_height));
    let middle = image::imageops::crop_imm(
        picture,
        (whole_width - part_width) / 2,
        (whole_height - part_height) / 2,
        part_width,
        part_height,
    );
    image::imageops::thumbnail(&*middle, width, height)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::preferences::tests::Folder;
    use std::fs::{self, File};
    use std::time::Duration;

    #[test]
    fn the_newest_pictures_come_first_and_other_files_are_left_out() {
        let folder = Folder::new("photos");
        let start = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000_000);
        for (name, age) in [
            ("b.png", 3),
            ("a.JPG", 1),
            ("notes.txt", 0),
            ("c.png", 3),
            ("d.webp", 2),
            // Copied long ago, and taken after all the others.
            ("photogenic-2026-12-22-140733.png", 900),
        ] {
            let file = File::create(folder.0.join(name)).unwrap();
            file.set_modified(start - Duration::from_secs(age)).unwrap();
        }
        fs::create_dir(folder.0.join("folder.png")).unwrap();

        let photos = all(&folder.0).unwrap();
        let names = photos.iter().map(|photo| photo.path.file_stem().unwrap());
        let names: Vec<_> = names.collect();
        assert_eq!(names, ["photogenic-2026-12-22-140733", "a", "d", "c", "b"]);
        assert_eq!(all(&folder.0.join("missing")).unwrap(), []);
    }

    #[test]
    fn the_name_of_a_capture_tells_when_it_was_taken() {
        let time = |name| time_in(name).map(|time| time.to_string());
        for name in [
            "photogenic-2026-12-22-140733",
            "photogenic-2026-12-22-140733-2",
            "2026-12-22-140733_hyprshot",
            "Screenshot from 2026-12-22 14-07-33",
            "Capture d'écran 2 du 2026-12-22 14:07:33",
            "satty-20261222-14:07:33",
            "IMG_20261222_140733",
            "x264 2026.12.22 14h07.33",
        ] {
            assert_eq!(time(name).as_deref(), Some("2026-12-22T14:07:33"), "{name}");
        }
        for name in [
            "",
            "2026-12-22",
            "2026-13-22-140733",
            "2026-12-22-250733",
            "DSC02026",
            "123456789012345678",
            "2026-12-22 at noon 140733",
        ] {
            assert_eq!(time(name), None, "{name}");
        }
    }

    #[test]
    fn a_thumbnail_is_the_middle_of_any_picture() {
        let folder = Folder::new("thumbnail");
        for (width, height) in [(1200, 600), (20, 10), (2, 3000), (900, 1), (1, 1)] {
            let path = folder.0.join(format!("{width}x{height}.png"));
            let picture = RgbaImage::from_fn(width, height, |x, _| {
                let is_middle = x >= width / 4 && x <= width * 3 / 4;
                image::Rgba([if is_middle { 255 } else { 0 }, 0, 0, 255])
            });
            picture.save(&path).unwrap();
            let (small, _) = thumbnail(&path, 150, 90).unwrap();
            assert_eq!(small.dimensions(), (150, 90));
            assert_eq!(small.get_pixel(75, 45).0, [255, 0, 0, 255], "{width}");
        }
    }
}
