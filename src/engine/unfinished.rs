//! Work that is neither copied nor saved yet, for the day the program or the
//! desktop stops in the middle of it.
//!
//! It is in the folder of the session, which is in memory and leaves with it.
//! Without that folder nothing is written: any other place would keep a private
//! picture for longer than the user knows. It is a negative, so what a mask
//! hides is not in it.

use super::document::Document;
use super::negative::{FormError, Sealed, from_bytes, private_file, seal, to_bytes};
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

const START: &str = "photogenic-unfinished-";
const EXTENSION: &str = "work";

/// The folder of the session, if there is one.
pub fn folder() -> Option<PathBuf> {
    let folder = PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?);
    folder.is_dir().then_some(folder)
}

/// The place for the work of this program. While it exists, no other
/// Photogenic takes this work for one that was left behind.
#[derive(Clone)]
pub struct Bench {
    path: PathBuf,
    /// Held by the system until the program ends, even by a crash.
    lock: Arc<Mutex<Option<File>>>,
}

impl Bench {
    pub fn new(folder: &Path) -> io::Result<Self> {
        for number in 0.. {
            let name = format!("{START}{}-{number}.{EXTENSION}", std::process::id());
            let path = folder.join(name);
            match File::create_new(lock_of(&path)) {
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                file => {
                    let file = file?;
                    file.try_lock()?;
                    let lock = Arc::new(Mutex::new(Some(file)));
                    return Ok(Self { path, lock });
                }
            }
        }
        unreachable!("the range has no end")
    }

    /// Writes `document` in place of what was there. Takes a while: call it from
    /// a thread.
    pub fn write(&self, document: &Document) -> io::Result<()> {
        let bytes = to_bytes(&seal(document))?;
        let part = self.path.with_extension("part");
        private_file(&part)?.write_all(&bytes)?;
        // The work can have been finished, or given up, in the meantime.
        let lock = self.lock.lock().unwrap_or_else(PoisonError::into_inner);
        if lock.is_some() {
            fs::rename(&part, &self.path)
        } else {
            fs::remove_file(&part)
        }
    }

    /// The work is copied, saved or given up: nothing of it stays.
    pub fn clear(self) {
        let mut lock = self.lock.lock().unwrap_or_else(PoisonError::into_inner);
        *lock = None;
        discard(&self.path);
    }
}

fn lock_of(work: &Path) -> PathBuf {
    work.with_extension("lock")
}

/// What was left behind in `folder` by a Photogenic that has stopped, the last
/// one first.
pub fn left_behind(folder: &Path) -> Vec<PathBuf> {
    let entries = folder.read_dir().into_iter().flatten();
    let mut works: Vec<_> = entries
        .filter_map(|entry| {
            let path = entry.ok()?.path();
            let is_part = path
                .extension()
                .is_some_and(|extension| extension == "part");
            if is_part && name_of(&path).starts_with(START) && is_nobodys(&path) {
                // Its program has stopped in the middle of a write.
                let _ = fs::remove_file(&path);
            }
            let is_work = is_unfinished(&path) && is_nobodys(&path);
            is_work.then_some((path.metadata().ok()?.modified().ok()?, path))
        })
        .collect();
    works.sort_unstable_by(|a, b| b.cmp(a));
    works.into_iter().map(|(_, path)| path).collect()
}

/// Whether nobody holds the lock of `work` any more.
fn is_nobodys(work: &Path) -> bool {
    match File::open(lock_of(work)) {
        Ok(file) => file.try_lock().is_ok(),
        Err(error) => error.kind() == io::ErrorKind::NotFound,
    }
}

/// Whether `path` is such work, and not a picture.
pub fn is_unfinished(path: &Path) -> bool {
    name_of(path).starts_with(START)
        && path
            .extension()
            .is_some_and(|extension| extension == EXTENSION)
}

fn name_of(path: &Path) -> std::borrow::Cow<'_, str> {
    path.file_name().unwrap_or_default().to_string_lossy()
}

pub fn open(path: &Path) -> Result<Sealed, FormError> {
    let bytes = fs::read(path).map_err(|error| {
        tracing::warn!("the unfinished work cannot be read: {error}");
        FormError::Damaged
    })?;
    from_bytes(&bytes, false)
}

/// Erases work that was left behind.
pub fn discard(path: &Path) {
    for path in [path, &lock_of(path)] {
        if let Err(error) = fs::remove_file(path)
            && error.kind() != io::ErrorKind::NotFound
        {
            tracing::warn!("the unfinished work is not erased: {error}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::negative::tests::drawn;
    use crate::engine::render::flatten;
    use crate::preferences::tests::Folder;

    fn count(folder: &Folder) -> usize {
        folder.0.read_dir().unwrap().count()
    }

    #[test]
    fn work_is_offered_once_its_program_has_stopped() {
        let folder = Folder::new("unfinished");
        let bench = Bench::new(&folder.0).unwrap();
        bench.write(&drawn()).unwrap();
        assert!(left_behind(&folder.0).is_empty(), "it is still going on");

        // The system lets go of the lock of a program that stops.
        drop(bench);
        let works = left_behind(&folder.0);
        assert_eq!(works.len(), 1);
        let work = open(&works[0]).unwrap().document;
        assert!(work.has_unkept_work(), "closing it asks first");
        assert_eq!(
            work.objects().len(),
            drawn().objects().len() - 1,
            "the mask"
        );
        assert_eq!(flatten(&work).dimensions(), flatten(&drawn()).dimensions());

        discard(&works[0]);
        assert_eq!(count(&folder), 0);
    }

    #[test]
    fn finished_work_leaves_nothing_even_when_a_write_comes_late() {
        let folder = Folder::new("unfinished-late");
        let bench = Bench::new(&folder.0).unwrap();
        bench.write(&drawn()).unwrap();
        let late = bench.clone();
        bench.clear();
        late.write(&drawn()).unwrap();
        assert_eq!(count(&folder), 0);
    }

    #[cfg(unix)]
    #[test]
    fn only_the_user_can_read_unfinished_work() {
        use std::os::unix::fs::PermissionsExt;
        let folder = Folder::new("unfinished-mode");
        let bench = Bench::new(&folder.0).unwrap();
        bench.write(&drawn()).unwrap();
        let mode = bench.path.metadata().unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    #[test]
    fn two_windows_have_a_place_each() {
        let folder = Folder::new("unfinished-two");
        let (first, second) = (
            Bench::new(&folder.0).unwrap(),
            Bench::new(&folder.0).unwrap(),
        );
        for bench in [&first, &second] {
            bench.write(&drawn()).unwrap();
        }
        first.clear();
        drop(second);
        assert_eq!(left_behind(&folder.0).len(), 1);
    }
}
