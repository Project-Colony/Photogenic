//! Where the negatives are kept: one file for each photo, in a folder that only
//! the user can read.
//!
//! The name of a negative has two parts: where its photo was saved, and the
//! bytes of the photo. The second one finds it again, also after the photo was
//! moved. The first one tells that a photo was changed by another program. What
//! erases a negative goes by both.

use super::form::{FormError, from_bytes, to_bytes};
use super::seal::{Sealed, seal};
use crate::NAME;
use crate::engine::document::Document;
use colony_ui::paths;
use sha2::{Digest, Sha256};
use std::fs::{self, DirEntry, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

const EXTENSION: &str = "negative";
/// The one of a photo that is in the bin. Its name also has the second when it
/// went there.
const IN_THE_BIN: &str = "binned";
/// Empty: all that was drawn on this photo is in its pixels.
const FLAT: &str = "flat";
const HALF_WRITTEN: &str = "part";
/// How long a negative is kept.
const LIFE: Duration = Duration::from_secs(30 * 86_400);
/// How long it waits for a photo that is in the bin. Other windows start in the
/// meantime, each with [`Drawer::tidy`]: only time tells that nobody will bring
/// the photo back.
const LIFE_IN_THE_BIN: Duration = Duration::from_secs(86_400);
/// How much they can take together, in bytes.
const ROOM: u64 = 500_000_000;
/// Longer than any disk takes to write one.
const ABANDONED: Duration = Duration::from_secs(600);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Drawer {
    folder: PathBuf,
}

/// What there is for a photo.
pub enum Found {
    Nothing,
    Negative(Box<Sealed>),
    /// Everything that was drawn is in its pixels: a mask or the crop cut it.
    Flat,
    /// Another program has changed the photo since.
    Changed,
    /// A newer Photogenic kept it.
    Newer,
    Damaged,
}

/// What the negatives of a photo are known by. To take while the photo is still
/// at its place.
#[derive(Debug, Clone)]
pub struct Mark {
    place: String,
    /// `None` for a photo that cannot be read.
    content: Option<String>,
}

/// The name of a file of the drawer, without what says its kind.
struct Name {
    place: String,
    content: String,
    /// For one in the bin: the seconds since 1970.
    since: Option<u64>,
}

impl Name {
    fn read(stem: &str) -> Option<Self> {
        let (name, since) = match stem.split_once('.') {
            Some((name, since)) => (name, since.parse().ok()),
            None => (stem, None),
        };
        let (place, content) = name.split_once('-')?;
        Some(Self {
            place: place.to_string(),
            content: content.to_string(),
            since,
        })
    }

    fn is_of(&self, mark: &Mark) -> bool {
        self.place == mark.place || Some(&self.content) == mark.content.as_ref()
    }
}

impl Drawer {
    /// `None` on a system without a folder for it.
    pub fn usual() -> Option<Self> {
        let folder = paths::locate::data_dir(NAME).ok()?;
        Some(Self::new(folder.join("negatives")))
    }

    pub fn new(folder: PathBuf) -> Self {
        Self { folder }
    }

    /// Keeps what can still be changed in `document`, which was saved as
    /// `photo`. Nothing is written when nothing was drawn.
    pub fn keep(&self, photo: &Path, document: &Document) -> io::Result<()> {
        if document.objects().is_empty() {
            return Ok(());
        }
        let sealed = seal(document);
        let is_flat = sealed.document.objects().is_empty();
        if is_flat && !sealed.has_laid {
            return Ok(());
        }
        let name = format!("{}-{}", place(photo), content(&fs::read(photo)?));
        if is_flat {
            self.write(&name, FLAT, &[])
        } else {
            self.write(&name, EXTENSION, &to_bytes(&sealed)?)
        }
    }

    /// The bytes have their name only once they are all there: a program that
    /// is stopped leaves the older negatives as they were.
    fn write(&self, name: &str, kind: &str, bytes: &[u8]) -> io::Result<()> {
        make_private_folder(&self.folder)?;
        let path = self.folder.join(name).with_extension(kind);
        let part = path.with_extension(format!("{}.{HALF_WRITTEN}", std::process::id()));
        let written = private_file(&part)
            .and_then(|mut file| {
                file.write_all(bytes)?;
                file.sync_all()
            })
            .and_then(|()| fs::rename(&part, &path));
        if written.is_err() {
            let _ = fs::remove_file(&part);
        }
        written
    }

    /// The negative of `photo`, which has these `bytes`.
    pub fn find(&self, photo: &Path, bytes: &[u8]) -> Found {
        let (place, content) = (place(photo), content(bytes));
        let with_these_bytes = |kind| {
            self.named(kind)
                .find(|(_, name)| name.content == content)
                .map(|(path, _)| path)
        };
        let negative = with_these_bytes(EXTENSION).or_else(|| {
            // A photo that is there is not in the bin: something else has put it
            // back, or it is a copy of the one that went.
            let path = with_these_bytes(IN_THE_BIN)?;
            let back = without_time(&path).with_extension(EXTENSION);
            fs::rename(&path, &back).is_ok().then_some(back)
        });
        if let Some(path) = negative {
            let read = fs::read(&path).map_err(|error| {
                tracing::warn!("a negative cannot be read: {error}");
                FormError::Damaged
            });
            return match read.and_then(|bytes| from_bytes(&bytes, true)) {
                Ok(sealed) => Found::Negative(Box::new(sealed)),
                Err(FormError::Newer) => Found::Newer,
                Err(FormError::Damaged) => Found::Damaged,
            };
        }
        if with_these_bytes(FLAT).is_some() {
            return Found::Flat;
        }
        if self.named(EXTENSION).any(|(_, name)| name.place == place) {
            Found::Changed
        } else {
            Found::Nothing
        }
    }

    /// Whether what was drawn on a photo with these `bytes` can be changed.
    pub fn has(&self, bytes: &[u8]) -> bool {
        // Most drawers are empty, and most photos are large.
        let mut names = self.named(EXTENSION).map(|(_, name)| name).peekable();
        names.peek().is_some() && {
            let content = content(bytes);
            names.any(|name| name.content == content)
        }
    }

    pub fn mark(&self, photo: &Path) -> Mark {
        // The photo is only read when there is something to compare it with.
        let is_empty = self.entries().next().is_none();
        let bytes = (!is_empty).then(|| fs::read(photo));
        Mark {
            place: place(photo),
            content: bytes.and_then(Result::ok).map(|bytes| content(&bytes)),
        }
    }

    /// The photo is in the bin. Its negative waits there for some time: the photo
    /// can come back with it.
    pub fn set_aside(&self, photo: &Mark) {
        self.set_aside_at(photo, SystemTime::now());
    }

    fn set_aside_at(&self, photo: &Mark, now: SystemTime) {
        let kind = format!("{}.{IN_THE_BIN}", seconds(now));
        for (path, _) in self.of(photo, EXTENSION) {
            rename(&path, &path.with_extension(&kind));
        }
    }

    /// The photo is back from the bin.
    pub fn bring_back(&self, photo: &Mark) {
        for (path, _) in self.of(photo, IN_THE_BIN) {
            rename(&path, &without_time(&path).with_extension(EXTENSION));
        }
    }

    /// Erases the negatives of `photo` at once.
    pub fn forget(&self, photo: &Mark) {
        for kind in [EXTENSION, IN_THE_BIN, FLAT] {
            for (path, _) in self.of(photo, kind) {
                erase(&path);
            }
        }
    }

    fn of(&self, photo: &Mark, kind: &str) -> impl Iterator<Item = (PathBuf, Name)> {
        self.named(kind).filter(|(_, name)| name.is_of(photo))
    }

    /// Erases what is too old at `now`, then the oldest ones until the rest fits
    /// in its room.
    pub fn tidy(&self, now: SystemTime) {
        self.tidy_to(now, ROOM);
    }

    fn tidy_to(&self, now: SystemTime, room: u64) {
        let mut kept = Vec::new();
        for entry in self.entries() {
            let path = entry.path();
            let Ok(details) = entry.metadata() else {
                continue;
            };
            let written = details.modified().unwrap_or(now);
            let age = now.duration_since(written).unwrap_or_default();
            let is_over = match path.extension().and_then(|extension| extension.to_str()) {
                Some(EXTENSION | FLAT) => age > LIFE,
                Some(IN_THE_BIN) => {
                    let since = name_of(&path).and_then(|name| name.since);
                    let waited = since.map(|since| seconds(now).saturating_sub(since));
                    let is_awaited = waited.is_some_and(|time| time < LIFE_IN_THE_BIN.as_secs());
                    age > LIFE || !is_awaited
                }
                Some(HALF_WRITTEN) => age > ABANDONED,
                // Not ours.
                _ => continue,
            };
            if is_over {
                erase(&path);
            } else {
                kept.push((written, details.len(), path));
            }
        }
        kept.sort_unstable_by(|a, b| b.cmp(a));
        let mut taken = 0;
        for (_, size, path) in kept {
            taken += size;
            if taken > room {
                erase(&path);
            }
        }
    }

    /// How many photos can still be changed, and the bytes that this takes.
    pub fn size(&self) -> (usize, u64) {
        let sizes = self
            .named(EXTENSION)
            .filter_map(|(path, _)| Some(path.metadata().ok()?.len()));
        sizes.fold((0, 0), |(count, bytes), size| (count + 1, bytes + size))
    }

    pub fn erase_all(&self) {
        for entry in self.entries() {
            erase(&entry.path());
        }
    }

    fn entries(&self) -> impl Iterator<Item = DirEntry> + use<> {
        // Without the folder, there is none.
        let entries = self.folder.read_dir().into_iter().flatten();
        entries.filter_map(Result::ok)
    }

    /// The files with this extension, each with its name.
    fn named(&self, extension: &str) -> impl Iterator<Item = (PathBuf, Name)> + use<> {
        let extension = extension.to_string();
        self.entries().filter_map(move |entry| {
            let path = entry.path();
            let is_one = path.extension()?.to_str()? == extension;
            let name = name_of(&path)?;
            is_one.then_some((path, name))
        })
    }
}

fn name_of(path: &Path) -> Option<Name> {
    Name::read(path.file_stem()?.to_str()?)
}

/// The path of one in the bin without its extension, nor the time before it.
fn without_time(path: &Path) -> PathBuf {
    path.with_extension("").with_extension("")
}

fn seconds(time: SystemTime) -> u64 {
    let since = time.duration_since(SystemTime::UNIX_EPOCH);
    since.unwrap_or_default().as_secs()
}

fn rename(from: &Path, to: &Path) {
    if let Err(error) = fs::rename(from, to) {
        tracing::warn!("a negative stays where it is: {error}");
    }
}

fn erase(path: &Path) {
    if let Err(error) = fs::remove_file(path) {
        tracing::warn!("a negative is not erased: {error}");
    }
}

/// The first part of a name. It does not say where the photo is.
fn place(photo: &Path) -> String {
    let photo = std::path::absolute(photo).unwrap_or_else(|_| photo.to_path_buf());
    hex(photo.as_os_str().as_encoded_bytes(), 8)
}

fn content(bytes: &[u8]) -> String {
    hex(bytes, 16)
}

/// The start of the fingerprint of `bytes`.
fn hex(bytes: &[u8], length: usize) -> String {
    let digest = Sha256::digest(bytes);
    let digits = digest.iter().take(length);
    digits.map(|byte| format!("{byte:02x}")).collect()
}

/// Makes a folder that only the user can open.
fn make_private_folder(folder: &Path) -> io::Result<()> {
    fs::create_dir_all(folder)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(folder, fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

/// A new file that only the user can read. One of the same name is replaced.
pub fn private_file(path: &Path) -> io::Result<File> {
    let _ = fs::remove_file(path);
    let mut options = File::options();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::negative::tests::drawn;
    use crate::preferences::tests::Folder;

    fn photo(folder: &Folder, name: &str, bytes: &[u8]) -> PathBuf {
        let path = folder.0.join(name);
        fs::write(&path, bytes).unwrap();
        path
    }

    fn drawer(folder: &Folder) -> Drawer {
        Drawer::new(folder.0.join("data").join("negatives"))
    }

    fn files(drawer: &Drawer) -> Vec<PathBuf> {
        let mut files: Vec<_> = drawer.entries().map(|entry| entry.path()).collect();
        files.sort();
        files
    }

    fn is_found(drawer: &Drawer, photo: &Path) -> bool {
        let bytes = fs::read(photo).unwrap();
        matches!(drawer.find(photo, &bytes), Found::Negative(_))
    }

    #[test]
    fn a_photo_finds_its_negative_by_its_bytes_wherever_it_is() {
        let folder = Folder::new("drawer-find");
        let drawer = drawer(&folder);
        let (first, second) = (
            photo(&folder, "a.png", b"one"),
            photo(&folder, "b.png", b"two"),
        );
        drawer.keep(&first, &drawn()).unwrap();
        assert!(is_found(&drawer, &first) && !is_found(&drawer, &second));
        assert!(matches!(drawer.find(&second, b"two"), Found::Nothing));

        let moved = folder.0.join("c.png");
        fs::rename(&first, &moved).unwrap();
        assert!(is_found(&drawer, &moved));

        // Another program has written over it.
        let changed = photo(&folder, "a.png", b"three");
        assert!(matches!(drawer.find(&changed, b"three"), Found::Changed));
    }

    #[test]
    fn nothing_is_kept_of_a_capture_without_a_drawing() {
        let folder = Folder::new("drawer-plain");
        let drawer = drawer(&folder);
        let path = photo(&folder, "a.png", b"one");
        let plain = Document::new(std::sync::Arc::new(image::RgbaImage::new(9, 9)), 1.0);
        drawer.keep(&path, &plain).unwrap();
        assert!(!drawer.folder.exists());
    }

    #[cfg(unix)]
    #[test]
    fn only_the_user_can_read_what_is_kept() {
        use std::os::unix::fs::PermissionsExt;
        let folder = Folder::new("drawer-mode");
        let drawer = drawer(&folder);
        // A folder that was made with other rights is closed again.
        fs::create_dir_all(&drawer.folder).unwrap();
        fs::set_permissions(&drawer.folder, fs::Permissions::from_mode(0o755)).unwrap();
        drawer
            .keep(&photo(&folder, "a.png", b"one"), &drawn())
            .unwrap();
        let mode = |path: &Path| path.metadata().unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&drawer.folder), 0o700);
        assert_eq!(mode(&files(&drawer)[0]), 0o600);
    }

    /// A program that is stopped, or a full disk, in the middle of a write.
    #[test]
    fn a_write_that_is_cut_leaves_the_photo_and_the_older_negatives() {
        let folder = Folder::new("drawer-cut");
        let drawer = drawer(&folder);
        let first = photo(&folder, "a.png", b"one");
        drawer.keep(&first, &drawn()).unwrap();
        let second = photo(&folder, "b.png", b"two");
        let part = drawer.folder.join("abc-def.77.part");
        fs::write(&part, &to_bytes(&seal(&drawn())).unwrap()[..100]).unwrap();

        assert!(is_found(&drawer, &first) && !is_found(&drawer, &second));
        assert_eq!(fs::read(&second).unwrap(), b"two");
        assert_eq!(drawer.size().0, 1);
        // Another program could still be writing it.
        drawer.tidy(SystemTime::now());
        assert!(part.exists());
        drawer.tidy(SystemTime::now() + ABANDONED * 2);
        assert!(!part.exists() && is_found(&drawer, &first));

        // A negative that is cut opens the photo as it is.
        let path = &files(&drawer)[0];
        let bytes = fs::read(path).unwrap();
        for length in [0, 40, bytes.len() / 2, bytes.len() - 20] {
            fs::write(path, &bytes[..length]).unwrap();
            assert!(matches!(drawer.find(&first, b"one"), Found::Damaged));
        }
    }

    #[test]
    fn the_old_ones_go_then_the_oldest_until_the_rest_fits() {
        let folder = Folder::new("drawer-tidy");
        let drawer = drawer(&folder);
        let now = SystemTime::now();
        let day = Duration::from_secs(86_400);
        let photos: Vec<_> = [40, 29, 3, 2, 1]
            .into_iter()
            .map(|days| {
                let path = photo(&folder, &format!("{days}.png"), &[days as u8; 9]);
                drawer.keep(&path, &drawn()).unwrap();
                let name = files(&drawer)
                    .into_iter()
                    .find(|file| file.to_string_lossy().contains(&place(&path)));
                let file = File::options().write(true).open(name.unwrap()).unwrap();
                file.set_modified(now - day * days).unwrap();
                path
            })
            .collect();
        let left = |drawer: &Drawer| -> Vec<_> {
            photos.iter().map(|path| is_found(drawer, path)).collect()
        };
        drawer.tidy(now);
        assert_eq!(left(&drawer), [false, true, true, true, true]);
        let (count, bytes) = drawer.size();
        assert_eq!(count, 4);
        drawer.tidy_to(now, bytes - 1);
        assert_eq!(left(&drawer), [false, false, true, true, true]);
        drawer.tidy_to(now, bytes / 4 * 2);
        assert_eq!(left(&drawer), [false, false, false, true, true]);
        drawer.erase_all();
        assert_eq!(drawer.size(), (0, 0));
    }

    #[test]
    fn a_negative_waits_a_day_for_its_photo_in_the_bin() {
        let folder = Folder::new("drawer-bin");
        let drawer = drawer(&folder);
        let (first, second) = (
            photo(&folder, "a.png", b"one"),
            photo(&folder, "b.png", b"two"),
        );
        for path in [&first, &second] {
            drawer.keep(path, &drawn()).unwrap();
        }
        let mark = drawer.mark(&first);
        let (now, hour) = (SystemTime::now(), Duration::from_secs(3_600));
        drawer.set_aside_at(&mark, now);
        assert_eq!(drawer.size().0, 1);
        // Every window that starts does this: a capture, a photo that is opened.
        drawer.tidy(now + hour);
        drawer.bring_back(&mark);
        assert!(drawer.size().0 == 2 && is_found(&drawer, &first));

        drawer.set_aside_at(&mark, now);
        drawer.tidy(now + hour * 25);
        drawer.bring_back(&mark);
        assert!(!is_found(&drawer, &first) && is_found(&drawer, &second));
        drawer.forget(&drawer.mark(&second));
        assert!(files(&drawer).is_empty());
    }

    /// The name of a photo changes, or its folder. Its negative still goes with
    /// it: it shows what a mask was laid on since.
    #[test]
    fn a_photo_that_was_renamed_takes_its_negative_along() {
        let folder = Folder::new("drawer-renamed");
        let drawer = drawer(&folder);
        let saved = photo(&folder, "a.png", b"one");
        drawer.keep(&saved, &drawn()).unwrap();
        let renamed = folder.0.join("b.png");
        fs::rename(&saved, &renamed).unwrap();

        let mark = drawer.mark(&renamed);
        drawer.set_aside(&mark);
        assert_eq!(drawer.size().0, 0);
        // Another program has put it back from the bin.
        assert!(is_found(&drawer, &renamed) && drawer.size().0 == 1);
        drawer.set_aside(&mark);
        drawer.forget(&mark);
        assert!(files(&drawer).is_empty());
    }

    #[test]
    fn a_photo_with_everything_in_its_pixels_is_known() {
        use crate::engine::document::object::{Cover, Ink, Mask, Shape};
        let folder = Folder::new("drawer-flat");
        let drawer = drawer(&folder);
        let path = photo(&folder, "a.png", b"one");
        let mut document = drawn();
        let mask = Mask::new(document.frame().to_rectangle(), Cover::Block);
        document.add(Shape::Mask(mask), Ink::default());
        drawer.keep(&path, &document).unwrap();
        assert!(matches!(drawer.find(&path, b"one"), Found::Flat));
        assert!(drawer.size().0 == 0 && !drawer.has(b"one"));
        let file = &files(&drawer)[0];
        assert_eq!(file.metadata().unwrap().len(), 0, "nothing of the picture");
    }

    #[test]
    fn a_newer_negative_is_left_alone() {
        let folder = Folder::new("drawer-newer");
        let drawer = drawer(&folder);
        let path = photo(&folder, "a.png", b"one");
        drawer.keep(&path, &drawn()).unwrap();
        let file = &files(&drawer)[0];
        let mut bytes = b"{\"version\":2,\"paint\":\"wet\"}\n".to_vec();
        bytes.extend(b"something else");
        fs::write(file, bytes).unwrap();
        assert!(matches!(drawer.find(&path, b"one"), Found::Newer));
        assert!(file.exists());
    }
}
