//! The other programs that Photogenic starts: itself, and the file manager.

use std::ffi::OsStr;
use std::io;
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;

/// Opens a folder in the file manager.
pub fn show(folder: &Path) -> io::Result<()> {
    let program = if cfg!(windows) {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    let mut child = quiet(program).arg(folder).spawn()?;
    // Or it would stay as a zombie until this program ends.
    thread::spawn(move || child.wait());
    Ok(())
}

/// Another Photogenic, ready to be started.
pub fn photogenic() -> Command {
    quiet(crate::shortcuts::program())
}

fn quiet(program: impl AsRef<OsStr>) -> Command {
    let mut command = Command::new(program);
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    command
}
