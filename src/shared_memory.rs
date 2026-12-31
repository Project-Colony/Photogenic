//! Memory that the desktop reads or writes too.

use std::fs::File;
use std::io;
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

/// A file of so many bytes in the folder of the session, which is in memory. It has
/// no name: nothing of the screen can stay behind.
pub fn unnamed_file(bytes: u64) -> io::Result<File> {
    static COUNT: AtomicU32 = AtomicU32::new(0);
    let folder = std::env::var_os("XDG_RUNTIME_DIR").ok_or(io::ErrorKind::NotFound)?;
    let number = COUNT.fetch_add(1, Ordering::Relaxed);
    let path = PathBuf::from(folder).join(format!("photogenic-{}-{number}", std::process::id()));
    let file = File::options()
        .read(true)
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&path)?;
    std::fs::remove_file(&path)?;
    file.set_len(bytes)?;
    Ok(file)
}
