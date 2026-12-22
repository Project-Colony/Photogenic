//! The last captures of the folder, which lie in a corner of the window.

use super::open::{self, OpenError};
use image::RgbaImage;
use std::cmp::Reverse;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Photo {
    pub path: PathBuf,
    pub taken: SystemTime,
}

/// The `count` newest pictures of `folder`, the newest first. A folder that
/// does not exist yet has none.
pub fn latest(folder: &Path, count: usize) -> io::Result<Vec<Photo>> {
    let entries = match folder.read_dir() {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        entries => entries?,
    };
    let mut photos: Vec<_> = entries
        .filter_map(|entry| {
            let entry = entry.ok()?;
            let path = entry.path();
            let extension = path.extension()?.to_ascii_lowercase();
            let is_picture = ["png", "jpg", "jpeg", "webp"]
                .iter()
                .any(|known| extension == *known);
            let details = entry.metadata().ok()?;
            (is_picture && details.is_file()).then_some(Photo {
                taken: details.modified().ok()?,
                path,
            })
        })
        .collect();
    // The name breaks a tie, and it has the time in it.
    photos.sort_by_key(|photo| Reverse((photo.taken, photo.path.clone())));
    photos.truncate(count);
    Ok(photos)
}

/// The picture of `photo`, small enough for a square of `side` pixels. It is
/// made from the finished file, where nothing hidden is left, and kept nowhere.
pub fn thumbnail(photo: &Photo, side: u32) -> Result<RgbaImage, OpenError> {
    let picture = open::file(&photo.path)?;
    let (width, height) = picture.dimensions();
    let scale = side as f32 / width.max(height) as f32;
    if scale >= 1.0 {
        return Ok(picture);
    }
    let reduced = |length: u32| ((length as f32 * scale).round() as u32).max(1);
    Ok(image::imageops::thumbnail(
        &picture,
        reduced(width),
        reduced(height),
    ))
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
        let start = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000);
        for (name, age) in [
            ("b.png", 3),
            ("a.JPG", 1),
            ("notes.txt", 0),
            ("c.png", 3),
            ("d.webp", 2),
        ] {
            let file = File::create(folder.0.join(name)).unwrap();
            file.set_modified(start - Duration::from_secs(age)).unwrap();
        }
        fs::create_dir(folder.0.join("folder.png")).unwrap();

        let names = |count| -> Vec<_> {
            latest(&folder.0, count)
                .unwrap()
                .into_iter()
                .map(|photo| photo.path.file_name().unwrap().to_owned())
                .collect()
        };
        assert_eq!(names(10), ["a.JPG", "d.webp", "c.png", "b.png"]);
        assert_eq!(names(2), ["a.JPG", "d.webp"]);
        assert_eq!(latest(&folder.0.join("missing"), 3).unwrap(), []);
    }

    #[test]
    fn a_thumbnail_keeps_the_shape_and_is_never_enlarged() {
        let folder = Folder::new("thumbnail");
        let photo = |name: &str, width, height| {
            let path = folder.0.join(name);
            RgbaImage::new(width, height).save(&path).unwrap();
            Photo {
                path,
                taken: SystemTime::now(),
            }
        };
        let size = |photo: &Photo| thumbnail(photo, 300).unwrap().dimensions();
        assert_eq!(size(&photo("wide.png", 1200, 600)), (300, 150));
        assert_eq!(size(&photo("small.png", 20, 10)), (20, 10));
        assert_eq!(size(&photo("strip.png", 2, 3000)), (1, 300));
    }
}
