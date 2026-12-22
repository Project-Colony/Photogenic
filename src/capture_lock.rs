//! One choice of a region at a time. The capture key pressed twice would
//! otherwise freeze the screen with the first Photogenic on it.

use std::fs::{File, TryLockError};
use std::path::{Path, PathBuf};

/// The system lets go of the lock when the program ends, even by a crash.
pub struct CaptureLock {
    _file: Option<File>,
}

/// `None` when another Photogenic is choosing. Without a folder for the lock,
/// nothing prevents a second one.
pub fn take() -> Option<CaptureLock> {
    take_in(folder().as_deref())
}

fn folder() -> Option<PathBuf> {
    if cfg!(target_os = "linux") {
        std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from)
    } else {
        Some(std::env::temp_dir())
    }
}

pub fn take_in(folder: Option<&Path>) -> Option<CaptureLock> {
    let file = folder.and_then(|folder| File::create(folder.join("photogenic-capture.lock")).ok());
    let Some(file) = file else {
        return Some(CaptureLock { _file: None });
    };
    match file.try_lock() {
        Err(TryLockError::WouldBlock) => None,
        // A folder without locks is not a reason to refuse a capture.
        Ok(()) | Err(TryLockError::Error(_)) => Some(CaptureLock { _file: Some(file) }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::preferences::tests::Folder;

    #[test]
    fn a_second_capture_waits_for_the_end_of_the_first() {
        let folder = Folder::new("lock");
        let first = take_in(Some(&folder.0));
        assert!(first.is_some());
        assert!(take_in(Some(&folder.0)).is_none());
        drop(first);
        assert!(take_in(Some(&folder.0)).is_some());
        assert!(take_in(None).is_some());
    }
}
