//! The finished picture as a PNG file, without ever replacing one.

use crate::NAME;
use image::codecs::png::{CompressionType, FilterType, PngEncoder};
use image::{ExtendedColorType, ImageEncoder, RgbaImage};
use jiff::ZonedDateTime;
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// `Pictures/Photogenic`, whatever the name of the first folder in the user's
/// language. `None` on a system without a home folder.
pub fn default_folder() -> Option<PathBuf> {
    dirs::picture_dir()
        .or_else(|| dirs::home_dir().map(|home| home.join("Pictures")))
        .map(|pictures| pictures.join(NAME))
}

/// The name of a capture finished at `time`. It says when, and nothing about
/// what is in the picture, but for its `program` when the user wants it.
pub fn file_name(time: &ZonedDateTime, program: Option<&str>) -> String {
    const NAME: &str = env!("CARGO_PKG_NAME");
    let time = time.strftime("%Y-%m-%d-%H%M%S");
    match program.map(plain).filter(|program| !program.is_empty()) {
        Some(program) => format!("{NAME}-{time}-{program}.png"),
        None => format!("{NAME}-{time}.png"),
    }
}

/// The name of a program with only what every disk accepts: a program chooses
/// its own, and "../../x" is possible.
fn plain(program: &str) -> String {
    let kept = program.chars().map(|letter| match letter {
        letter if letter.is_alphanumeric() || "._-".contains(letter) => letter,
        _ => '-',
    });
    let kept: String = kept.take(40).collect();
    kept.trim_matches(['.', '-']).to_string()
}

/// The picture as PNG: its pixels, and nothing that says who made it or how.
pub fn png(picture: &RgbaImage) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    PngEncoder::new_with_quality(&mut bytes, CompressionType::Fast, FilterType::Adaptive)
        .write_image(
            picture,
            picture.width(),
            picture.height(),
            ExtendedColorType::Rgba8,
        )
        .map_err(io::Error::other)?;
    Ok(bytes)
}

/// Writes `bytes` to `path` exactly: a script that asked for this file looks
/// there. An error when the name is taken.
pub fn write_exactly(path: &Path, bytes: &[u8]) -> io::Result<PathBuf> {
    let mut file = File::create_new(path)?;
    file.write_all(bytes)
        .and_then(|()| file.sync_all())
        .inspect_err(|_| {
            let _ = fs::remove_file(path);
        })?;
    Ok(path.to_path_buf())
}

/// Writes `bytes` to `path`, or next to it with a number when that name is
/// taken. Answers with the file that was written.
///
/// The picture is whole before it gets its name: a hidden file receives it
/// first, so that a power cut or a full disk leaves no cut picture.
pub fn write_new(path: &Path, bytes: &[u8]) -> io::Result<PathBuf> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let mut hidden = OsString::from(".");
    hidden.push(path.file_name().unwrap_or_default());
    hidden.push(".part");
    let (hidden, mut file) = create_new(&path.with_file_name(hidden))?;
    let written = file.write_all(bytes).and_then(|()| file.sync_all());
    drop(file);

    let named = written.and_then(|()| {
        // An empty file takes the name, as no system can both rename and
        // refuse a taken name on every disk. It is ours, so it can go.
        let (path, name) = create_new(path)?;
        drop(name);
        fs::rename(&hidden, &path).inspect_err(|_| {
            let _ = fs::remove_file(&path);
        })?;
        Ok(path)
    });
    if named.is_err() {
        let _ = fs::remove_file(&hidden);
    }
    named
}

fn create_new(path: &Path) -> io::Result<(PathBuf, File)> {
    for candidate in beside(path) {
        match File::create_new(&candidate) {
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            result => return result.map(|file| (candidate, file)),
        }
    }
    unreachable!("the names have no end")
}

/// `path`, then the names next to it for when it is taken.
pub fn beside(path: &Path) -> impl Iterator<Item = PathBuf> {
    std::iter::once(path.to_path_buf()).chain((2..).map(|number| numbered(path, number)))
}

/// `capture.png` becomes `capture-2.png`.
fn numbered(path: &Path, number: u32) -> PathBuf {
    let mut name = OsString::from(path.file_stem().unwrap_or_default());
    name.push(format!("-{number}"));
    if let Some(extension) = path.extension() {
        name.push(".");
        name.push(extension);
    }
    path.with_file_name(name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::open;
    use crate::preferences::tests::Folder;
    use image::Rgba;

    #[test]
    fn a_file_is_never_replaced() {
        let folder = Folder::new("save");
        let path = folder.0.join("new folder").join("capture.png");

        let written: Vec<_> = [b"one", b"two", b"six"]
            .iter()
            .map(|bytes| write_new(&path, *bytes).unwrap())
            .collect();

        let names: Vec<_> = written
            .iter()
            .map(|path| path.file_name().unwrap().to_str().unwrap())
            .collect();
        assert_eq!(names, ["capture.png", "capture-2.png", "capture-3.png"]);
        assert_eq!(fs::read(&written[0]).unwrap(), b"one");
        assert_eq!(fs::read(&written[2]).unwrap(), b"six");
        let files = fs::read_dir(path.parent().unwrap()).unwrap().count();
        assert_eq!(files, 3, "no hidden file is left");
    }

    /// A link that leads nowhere is not a free name: writing through it would
    /// make a file somewhere else.
    #[cfg(unix)]
    #[test]
    fn a_dead_link_is_a_taken_name() {
        let folder = Folder::new("save-link");
        let elsewhere = folder.0.join("elsewhere.png");
        std::os::unix::fs::symlink(&elsewhere, folder.0.join("a.png")).unwrap();

        let written = write_new(&folder.0.join("a.png"), b"x").unwrap();

        assert_eq!(written, folder.0.join("a-2.png"));
        assert!(!elsewhere.exists());
    }

    /// The picture appears whole: nobody can find a part of it under its name.
    /// Not on Windows, where looking at a file can hold it.
    #[cfg(unix)]
    #[test]
    fn a_picture_has_its_name_only_once_it_is_whole() {
        use std::sync::atomic::{AtomicBool, Ordering};
        let folder = Folder::new("save-whole");
        let path = folder.0.join("a.png");
        let bytes = vec![7; 32 * 1024 * 1024];
        let is_done = AtomicBool::new(false);
        std::thread::scope(|scope| {
            scope.spawn(|| {
                while !is_done.load(Ordering::Relaxed) {
                    let length = fs::metadata(&path).map_or(0, |file| file.len());
                    assert!(length == 0 || length == bytes.len() as u64, "{length}");
                }
            });
            let written = write_new(&path, &bytes);
            is_done.store(true, Ordering::Relaxed);
            assert_eq!(written.unwrap(), path);
        });
    }

    #[test]
    fn a_folder_that_cannot_be_made_is_an_error() {
        let folder = Folder::new("save-error");
        let file = folder.0.join("file");
        fs::write(&file, "").unwrap();
        assert!(write_new(&file.join("capture.png"), b"x").is_err());
    }

    #[test]
    fn the_name_says_when() {
        let time: ZonedDateTime = "2026-12-22T14:07:33+01:00[Europe/Brussels]"
            .parse()
            .unwrap();
        let name = |program| file_name(&time, program);
        assert_eq!(name(None), "photogenic-2026-12-22-140733.png");
        for (program, end) in [
            ("firefox", "-firefox.png"),
            ("org.kde.dolphin", "-org.kde.dolphin.png"),
            ("Écran 2", "-Écran-2.png"),
            ("../../etc", "-etc.png"),
            ("...", "140733.png"),
            ("", "140733.png"),
        ] {
            let name = name(Some(program));
            assert!(name.ends_with(end) && !name.contains('/'), "{name}");
        }
        assert!(name(Some(&"x".repeat(900))).len() < 100);
    }

    #[test]
    fn a_file_asked_by_its_name_has_this_name_or_none() {
        let folder = Folder::new("save-exactly");
        let path = folder.0.join("a.png");
        assert_eq!(write_exactly(&path, b"one").unwrap(), path);
        let taken = write_exactly(&path, b"two").unwrap_err();
        assert_eq!(taken.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read(&path).unwrap(), b"one");
        assert_eq!(fs::read_dir(&folder.0).unwrap().count(), 1);
    }

    /// Two known programs left the whole capture behind a cropped one, after
    /// the end mark. Here the file is the header, the pixels and the end.
    #[test]
    fn a_png_holds_its_pixels_and_nothing_else() {
        let picture = RgbaImage::from_fn(300, 200, |x, y| Rgba([x as u8, y as u8, 7, 255]));
        let bytes = png(&picture).unwrap();

        let mut chunks = Vec::new();
        let mut rest = &bytes[8..];
        while !rest.is_empty() {
            let length = u32::from_be_bytes(rest[..4].try_into().unwrap()) as usize;
            chunks.push(String::from_utf8(rest[4..8].to_vec()).unwrap());
            rest = &rest[length + 12..];
        }
        chunks.dedup();
        assert_eq!(chunks, ["IHDR", "IDAT", "IEND"]);
        assert_eq!(open::decode(&bytes).unwrap(), picture);
    }
}
