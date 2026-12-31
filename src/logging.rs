//! The log: one file in the data directory, and stderr.

use crate::NAME;
use colony_ui::paths;
use std::collections::HashSet;
use std::fs::File;
use std::io::{self, Write};
use std::path::PathBuf;
use std::sync::Mutex;
use tracing_subscriber::EnvFilter;
use tracing_subscriber::fmt::writer::MakeWriterExt;

const FILE: &str = concat!(env!("CARGO_PKG_NAME"), ".log");

/// Where the log is, found without creating anything.
pub fn file_path() -> Option<PathBuf> {
    paths::locate::data_dir(NAME).ok().map(|dir| dir.join(FILE))
}

/// Starts logging, in a file that holds one run and starts empty at each
/// launch. A desktop launch has no terminal, and a Windows build no console,
/// so stderr alone would reach nobody. `RUST_LOG` replaces the default filter.
pub fn init() {
    // iced and wgpu are chatty at info, so only their warnings are kept, and not the
    // ones about what a graphics driver lacks: they come at each launch.
    const USUAL: &str = concat!("warn,wgpu_hal=error,", env!("CARGO_CRATE_NAME"), "=info");
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(USUAL));
    let builder = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_ansi(false);

    let stderr = Mutex::new(Once::new(io::stderr()));
    match paths::data_dir(NAME).and_then(|dir| File::create(dir.join(FILE))) {
        Ok(file) => builder
            .with_writer(Mutex::new(Once::new(file)).and(stderr))
            .init(),
        Err(error) => {
            builder.with_writer(stderr).init();
            tracing::warn!("no log file, stderr only: {error}");
        }
    }
}

/// Writes each line only the first time. The libraries below can say the same thing
/// at each picture of the window, which fills the disk and slows the terminal.
struct Once<W> {
    to: W,
    written: HashSet<Vec<u8>>,
}

/// More different lines than this say nothing more.
const MOST: usize = 1000;

impl<W> Once<W> {
    fn new(to: W) -> Self {
        Self {
            to,
            written: HashSet::new(),
        }
    }
}

impl<W: Write> Write for Once<W> {
    /// `line` is a whole one, which starts with the time.
    fn write(&mut self, line: &[u8]) -> io::Result<usize> {
        let time = line.iter().position(|byte| *byte == b' ').unwrap_or(0);
        if self.written.len() < MOST && self.written.insert(line[time..].to_vec()) {
            self.to.write_all(line)?;
        }
        Ok(line.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.to.flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_that_comes_back_is_written_once() {
        let mut log = Once::new(Vec::new());
        for time in 0..500 {
            log.write_all(format!("{time}Z  WARN wgpu: lost\n").as_bytes())
                .unwrap();
        }
        log.write_all(b"501Z ERROR photogenic: the disk is full\n")
            .unwrap();
        let text = String::from_utf8(log.to).unwrap();
        assert_eq!(text.matches("wgpu").count(), 1);
        assert!(text.ends_with("the disk is full\n"));

        let mut log = Once::new(Vec::new());
        for number in 0..5 * MOST {
            log.write_all(format!("1Z  WARN {number}\n").as_bytes())
                .unwrap();
        }
        assert_eq!(log.to.iter().filter(|byte| **byte == b'\n').count(), MOST);
    }
}
