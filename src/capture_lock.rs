//! One capture at a time. The capture key pressed twice would otherwise freeze
//! the screen with the first Photogenic on it. During a countdown, the second
//! press stops it.

use std::fs::{File, TryLockError};
use std::path::{Path, PathBuf};

const LOCK: &str = "photogenic-capture.lock";
/// Its presence asks the countdown to stop.
const STOP: &str = "photogenic-capture.stop";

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
    let file = folder.and_then(|folder| File::create(folder.join(LOCK)).ok());
    let Some(file) = file else {
        return Some(CaptureLock { _file: None });
    };
    match file.try_lock() {
        Err(TryLockError::WouldBlock) => None,
        // A folder without locks is not a reason to refuse a capture.
        Ok(()) | Err(TryLockError::Error(_)) => Some(CaptureLock { _file: Some(file) }),
    }
}

/// Asks the Photogenic that counts down to stop. One that already shows its
/// window does not look.
pub fn ask_to_stop() {
    ask_to_stop_in(folder().as_deref());
}

fn ask_to_stop_in(folder: Option<&Path>) {
    let asked = folder.map(|folder| File::create(folder.join(STOP)));
    if let Some(Err(error)) = asked {
        eprintln!("{error}");
    }
}

/// Whether [`ask_to_stop`] was called since the last time.
pub fn is_asked_to_stop() -> bool {
    is_asked_to_stop_in(folder().as_deref())
}

fn is_asked_to_stop_in(folder: Option<&Path>) -> bool {
    folder.is_some_and(|folder| std::fs::remove_file(folder.join(STOP)).is_ok())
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

    #[test]
    fn a_countdown_is_asked_once_to_stop() {
        let folder = Folder::new("stop");
        let asked = || is_asked_to_stop_in(Some(&folder.0));
        assert!(!asked());
        ask_to_stop_in(Some(&folder.0));
        ask_to_stop_in(Some(&folder.0));
        assert!(asked());
        assert!(!asked());
        ask_to_stop_in(None);
        assert!(!is_asked_to_stop_in(None));
    }
}
