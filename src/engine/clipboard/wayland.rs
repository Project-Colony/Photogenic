//! Wayland: a copy is not sent anywhere, it is offered by the program that
//! made it, and disappears with it.
//!
//! So Photogenic starts itself again as a small process without a window. It
//! gets the picture through a pipe, offers it, says so, and ends when
//! something else is copied. It must not stay in memory for any other reason,
//! and a terminal that closes must not take it away.

use super::{CopyError, PasteError};
use crate::engine::open;
use image::RgbaImage;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;
use wl_clipboard_rs::copy::{self, MimeType, Options, Source};
use wl_clipboard_rs::paste::{self, ClipboardType, Seat};

/// The argument that makes Photogenic the process that keeps a copy.
pub const KEEPER: &str = "keep-copy";

const LIMIT: Duration = Duration::from_secs(5);
const PNG: &str = "image/png";
const FILES: &str = "text/uri-list";
/// What the keeper answers. Anything else is an error message.
const OFFERED: &str = "offered";
const NOT_HERE: &str = "not on this desktop";
/// The last bytes of every PNG.
const END: &[u8] = b"IEND\xae\x42\x60\x82";

/// Copies a picture given as PNG. It stays available once this program has
/// ended. `Ok` means that the desktop shows it as the current copy.
///
/// After an error by time, the keeper cannot turn up later with an old copy:
/// it ends when it finds nobody to answer to.
pub fn copy(png: &[u8]) -> Result<(), CopyError> {
    let failed = |error: io::Error| CopyError::Failed(error.to_string());
    // Not the name of the file: an update can have replaced it.
    let mut keeper = Command::new("/proc/self/exe")
        .arg0(env!("CARGO_PKG_NAME"))
        .arg(KEEPER)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        // Its own group, away from the Ctrl+C of a terminal.
        .process_group(0)
        .current_dir("/")
        // Both would keep the busy pointer of the launch on the screen.
        .env_remove("XDG_ACTIVATION_TOKEN")
        .env_remove("DESKTOP_STARTUP_ID")
        .spawn()
        .map_err(failed)?;
    let (Some(mut input), Some(output)) = (keeper.stdin.take(), keeper.stdout.take()) else {
        return Err(CopyError::Failed("no pipe".to_string()));
    };

    let png = png.to_vec();
    let id = keeper.id();
    let (sender, receiver) = mpsc::channel();
    // This thread lives as long as the keeper, to read its exit status: an
    // ended process stays in the list of the system until then.
    thread::spawn(move || {
        let sent = input.write_all(&png);
        drop((input, png));
        let mut answer = String::new();
        let read = sent.and_then(|()| BufReader::new(output).read_line(&mut answer));
        let answer = read.map(|_| answer.trim().to_string());
        let is_kept = matches!(&answer, Ok(answer) if answer == OFFERED);
        if sender.send(answer).is_err() || !is_kept {
            // Nobody waits any more, or there is nothing to keep.
            let _ = keeper.kill();
        }
        let _ = keeper.wait();
    });

    let answer = receiver
        .recv_timeout(LIMIT)
        .map_err(|_| CopyError::TimedOut)?
        .map_err(failed)?;
    match answer.as_str() {
        OFFERED => {
            tracing::info!("process {id} keeps the copy");
            verify()
        }
        NOT_HERE => Err(CopyError::NotOnThisDesktop),
        "" => Err(CopyError::Failed("no answer".to_string())),
        reason => Err(CopyError::Failed(reason.to_string())),
    }
}

/// Wayland never says that a copy was accepted. The proof is to ask what is
/// offered, as a program that pastes would. Several times: the keeper answers
/// just before it hands its offer over.
fn verify() -> Result<(), CopyError> {
    const TRIES: u32 = 12;
    const PAUSE: Duration = Duration::from_millis(40);
    let mut last = CopyError::TimedOut;
    for _ in 0..TRIES {
        let types =
            within_limit(|| paste::get_mime_types(ClipboardType::Regular, Seat::Unspecified))
                .ok_or(CopyError::TimedOut)?;
        last = match types {
            Ok(types) if types.contains(PNG) => return Ok(()),
            Ok(_) => CopyError::Failed("replaced at once".to_string()),
            Err(error) => CopyError::Failed(error.to_string()),
        };
        thread::sleep(PAUSE);
    }
    Err(last)
}

/// The other side of [`copy`]: reads the picture from `input`, offers it,
/// answers on `output`, and returns when something else is copied.
pub fn keep(mut input: impl Read, mut output: impl Write) -> io::Result<()> {
    let mut png = Vec::new();
    input.read_to_end(&mut png)?;
    // Whoever sends it can end in the middle, and the pipe does not say so.
    if !png.ends_with(END) {
        writeln!(output, "cut on the way")?;
        return Err(io::ErrorKind::UnexpectedEof.into());
    }

    let mut options = Options::new();
    options.foreground(true);
    let source = Source::Bytes(png.into());
    let copy = match options.prepare_copy(source, MimeType::Specific(PNG.to_string())) {
        Ok(copy) => copy,
        Err(error) => {
            let answer = match &error {
                copy::Error::MissingProtocol { .. } | copy::Error::WaylandConnection(_) => {
                    NOT_HERE.to_string()
                }
                error => error.to_string(),
            };
            writeln!(output, "{answer}")?;
            return Err(io::Error::other(error));
        }
    };
    writeln!(output, "{OFFERED}")?;
    output.flush()?;
    drop(output);
    copy.serve().map_err(io::Error::other)
}

/// The copied picture, or the copied file when it is one.
pub fn paste() -> Result<RgbaImage, PasteError> {
    let bytes = within_limit(copied).ok_or(PasteError::TimedOut)??;
    match bytes {
        Copied::Picture(bytes) => open::decode(&bytes).map_err(PasteError::Open),
        Copied::File(path) => open::file(&path).map_err(PasteError::Open),
    }
}

enum Copied {
    Picture(Vec<u8>),
    File(PathBuf),
}

fn copied() -> Result<Copied, PasteError> {
    // Only the names of the types, so that nothing else than a picture is ever
    // read. A password manager marks its copies there.
    let types =
        paste::get_mime_types(ClipboardType::Regular, Seat::Unspecified).map_err(paste_error)?;
    let picture = [PNG, "image/webp", "image/jpeg"]
        .into_iter()
        .find(|known| types.contains(*known));
    let read = |mime_type| {
        let (pipe, _) = paste::get_contents(
            ClipboardType::Regular,
            Seat::Unspecified,
            paste::MimeType::Specific(mime_type),
        )
        .map_err(paste_error)?;
        open::read(pipe).map_err(PasteError::Open)
    };
    // The files first: some file managers add a small icon of the file.
    if types.contains(FILES) {
        match single_file(&String::from_utf8_lossy(&read(FILES)?)) {
            Some(path) => return Ok(Copied::File(path)),
            None if picture.is_none() => return Err(PasteError::NoPicture),
            None => {}
        }
    }
    read(picture.ok_or(PasteError::NoPicture)?).map(Copied::Picture)
}

fn paste_error(error: paste::Error) -> PasteError {
    match error {
        paste::Error::ClipboardEmpty | paste::Error::NoMimeType => PasteError::NoPicture,
        paste::Error::MissingProtocol { .. } | paste::Error::WaylandConnection(_) => {
            PasteError::NotOnThisDesktop
        }
        error => PasteError::Failed(error.to_string()),
    }
}

/// The path in a list of addresses, when there is exactly one and it is a file
/// of this computer.
fn single_file(list: &str) -> Option<PathBuf> {
    let mut addresses = list
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'));
    let address = addresses.next()?;
    if addresses.next().is_some() {
        return None;
    }
    let path = address.strip_prefix("file://")?;
    // Between the slashes there can be the name of this computer.
    let path = &path[path.find('/')?..];

    let mut bytes = Vec::with_capacity(path.len());
    let mut rest = path.as_bytes();
    while let [first, after @ ..] = rest {
        let escaped = after
            .get(..2)
            .filter(|_| *first == b'%')
            .and_then(|digits| str::from_utf8(digits).ok())
            .and_then(|digits| u8::from_str_radix(digits, 16).ok());
        bytes.push(escaped.unwrap_or(*first));
        rest = &after[if escaped.is_some() { 2 } else { 0 }..];
    }
    use std::os::unix::ffi::OsStringExt;
    Some(std::ffi::OsString::from_vec(bytes).into())
}

/// The program that made a copy can be stuck, and would hold whoever pastes.
fn within_limit<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let _ = sender.send(work());
    });
    receiver.recv_timeout(LIMIT).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake_desktop::{Clipboard, DISPLAY, FakeDesktop};
    use crate::preferences::tests::Folder;

    #[test]
    fn the_address_of_a_copied_file_becomes_its_path() {
        let path = |list| single_file(list).map(|path| path.display().to_string());
        assert_eq!(
            path("file:///home/me/Images/%C3%A9t%C3%A9%20100%25.png\r\n").as_deref(),
            Some("/home/me/Images/été 100%.png")
        );
        assert_eq!(
            path("# copied\nfile://computer/a.png").as_deref(),
            Some("/a.png")
        );
        assert_eq!(
            path("file:///odd%zz%4.png").as_deref(),
            Some("/odd%zz%4.png")
        );
        assert_eq!(path("file:///a.png\nfile:///b.png"), None);
        assert_eq!(path("https://example.org/a.png"), None);
        assert_eq!(path(""), None);
    }

    #[test]
    fn without_a_desktop_the_keeper_says_so_and_ends() {
        let mut answer = Vec::new();
        // The sandbox and the CI have no Wayland display.
        if std::env::var_os("WAYLAND_DISPLAY").is_some() {
            return;
        }
        let png = crate::engine::save::png(&RgbaImage::new(3, 3)).unwrap();
        assert!(keep(&png[..], &mut answer).is_err());
        assert_eq!(answer, format!("{NOT_HERE}\n").as_bytes());
    }

    #[test]
    fn a_picture_cut_on_its_way_is_never_offered() {
        let png = crate::engine::save::png(&RgbaImage::new(30, 30)).unwrap();
        for length in [0, 12, png.len() - 1] {
            let mut answer = Vec::new();
            assert!(keep(&png[..length], &mut answer).is_err());
            assert_eq!(answer, b"cut on the way\n");
        }
    }

    /// Runs [`paste_here`] on a desktop of its own, in another process: the
    /// name of the display is read from the environment.
    fn pasted(test: &str, contents: Vec<(&'static str, Vec<u8>)>) -> String {
        let folder = Folder::new(test);
        let desktop = FakeDesktop::start(&folder.0, Vec::new(), Clipboard::Test(contents));
        let output = Command::new(std::env::current_exe().unwrap())
            .args(["--ignored", "--exact", "--nocapture"])
            .arg("engine::clipboard::system::tests::paste_here")
            .env("XDG_RUNTIME_DIR", &desktop.runtime)
            .env("WAYLAND_DISPLAY", DISPLAY)
            .output()
            .unwrap();
        String::from_utf8(output.stdout).unwrap()
    }

    #[test]
    #[ignore = "started by the tests below, on a fake desktop"]
    fn paste_here() {
        match paste() {
            Ok(picture) => println!("picture of {:?}", picture.dimensions()),
            Err(error) => println!("error {error:?}"),
        }
    }

    #[test]
    fn a_copied_picture_or_picture_file_is_pasted() {
        let folder = Folder::new("paste-file");
        let png = |width| crate::engine::save::png(&RgbaImage::new(width, 10)).unwrap();
        let file = folder.0.join("a b.png");
        std::fs::write(&file, png(30)).unwrap();
        let address = |path: &std::path::Path| {
            format!("file://{}\r\n", path.display())
                .replace(' ', "%20")
                .into_bytes()
        };

        let browser = vec![("text/html", b"<img>".to_vec()), (PNG, png(20))];
        assert!(pasted("paste-1", browser).contains("picture of (20, 10)"));
        // A file manager that adds an icon.
        let files = vec![(PNG, png(20)), (FILES, address(&file))];
        assert!(pasted("paste-2", files).contains("picture of (30, 10)"));

        let text = vec![("text/plain", b"hello".to_vec())];
        assert!(pasted("paste-3", text).contains("error NoPicture"));
        assert!(pasted("paste-4", Vec::new()).contains("error NoPicture"));
        let damaged = vec![(PNG, png(20)[..40].to_vec())];
        assert!(pasted("paste-5", damaged).contains("error Open(Damaged)"));
    }
}
