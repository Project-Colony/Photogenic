//! Wayland: a copy is not sent anywhere, it is offered by the program that
//! made it, and disappears with it.
//!
//! So Photogenic starts itself again as a small process without a window. It
//! gets the picture through a pipe, offers it, says so, and ends when
//! something else is copied. It must not stay in memory for any other reason,
//! and a terminal that closes must not take it away.
//!
//! It also shows the notification of a capture without a window: a button of
//! the notification needs a program that answers it, and this one is there.

use super::{Announcement, Copy, CopyError, PasteError};
use crate::engine::open;
use crate::{i18n, notification, preferences};
use image::RgbaImage;
use serde::{Deserialize, Serialize};
use std::fmt::Write as _;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{ChildStdin, Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;
use wl_clipboard_rs::copy::{self, MimeSource, MimeType, Options, Source};
use wl_clipboard_rs::paste::{self, ClipboardType, Seat};

/// The argument that makes Photogenic the process that keeps a copy.
pub const KEEPER: &str = "keep-copy";

const LIMIT: Duration = Duration::from_secs(5);
const PNG: &str = "image/png";
const FILES: &str = "text/uri-list";
/// What GNOME, and the file managers that follow it, read before the list.
const GNOME_FILES: &str = "x-special/gnome-copied-files";
const TEXT: &str = "text/plain;charset=utf-8";
/// What the keeper answers. Anything else is an error message.
const OFFERED: &str = "offered";
const NOT_HERE: &str = "not on this desktop";
/// How long a notification can still be answered once something else has been
/// copied.
const LAST_ANSWER: Duration = Duration::from_secs(30);

/// What is offered, and in which order the keeper reads it: the first line of
/// its input is this list, with the length of each part.
#[derive(Serialize, Deserialize)]
struct Offer(Vec<(String, usize)>);

/// A copy that a keeper offers.
pub struct Kept(ChildStdin);

impl Kept {
    /// Has the keeper show a notification. Without this, dropping the copy
    /// closes the pipe and the keeper has nothing to say.
    pub fn announce(mut self, announcement: &Announcement) {
        let said = serde_json::to_vec(announcement)
            .map_err(io::Error::from)
            .and_then(|line| self.0.write_all(&line));
        if let Err(error) = said {
            tracing::warn!("no notification: {error}");
        }
    }
}

fn parts<'a>(what: &Copy<'a>) -> Vec<(&'static str, std::borrow::Cow<'a, [u8]>)> {
    match what {
        Copy::Picture(png) => vec![(PNG, (*png).into())],
        Copy::Text(text) => vec![(TEXT, text.as_bytes().into())],
        Copy::Files { paths, png } => {
            let addresses: Vec<_> = paths.iter().map(|path| address(path)).collect();
            let list: String = addresses.iter().map(|line| format!("{line}\r\n")).collect();
            let lines: Vec<_> = paths
                .iter()
                .map(|path| path.as_os_str().as_bytes())
                .collect();
            let picture = png.map(|png| (PNG, png.into()));
            [
                // First: it also answers for the older names of a text.
                (TEXT, lines.join(&b'\n').into()),
                (FILES, list.into_bytes().into()),
                (
                    GNOME_FILES,
                    format!("copy\n{}", addresses.join("\n"))
                        .into_bytes()
                        .into(),
                ),
            ]
            .into_iter()
            .chain(picture)
            .collect()
        }
    }
}

/// The path as an address: "file:///home/ada/a%20b.png".
fn address(path: &Path) -> String {
    let mut address = String::from("file://");
    for byte in path.as_os_str().as_bytes() {
        if byte.is_ascii_alphanumeric() || b"/-._~".contains(byte) {
            address.push(char::from(*byte));
        } else {
            let _ = write!(address, "%{byte:02X}");
        }
    }
    address
}

/// Copies something that stays available once this program has ended. `Ok`
/// means that the desktop shows it as the current copy.
///
/// After an error by time, the keeper cannot turn up later with an old copy:
/// it ends when it finds nobody to answer to.
pub fn copy(what: &Copy) -> Result<Kept, CopyError> {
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

    let parts = parts(what);
    let list = parts
        .iter()
        .map(|(name, part)| (name.to_string(), part.len()));
    let mut sent =
        serde_json::to_vec(&Offer(list.collect())).map_err(|error| failed(error.into()))?;
    sent.push(b'\n');
    for (_, part) in &parts {
        sent.extend_from_slice(part);
    }

    let id = keeper.id();
    let (sender, receiver) = mpsc::channel();
    // This thread lives as long as the keeper, to read its exit status: an
    // ended process stays in the list of the system until then.
    thread::spawn(move || {
        let written = input.write_all(&sent);
        drop(sent);
        let mut answer = String::new();
        let read = written.and_then(|()| BufReader::new(output).read_line(&mut answer));
        let answer = read.map(|_| (answer.trim().to_string(), input));
        let is_kept = matches!(&answer, Ok((answer, _)) if answer == OFFERED);
        if sender.send(answer).is_err() || !is_kept {
            // Nobody waits any more, or there is nothing to keep.
            let _ = keeper.kill();
        }
        let _ = keeper.wait();
    });

    let (answer, input) = receiver
        .recv_timeout(LIMIT)
        .map_err(|_| CopyError::TimedOut)?
        .map_err(failed)?;
    match answer.as_str() {
        OFFERED => {
            tracing::info!("process {id} keeps the copy");
            verify(parts[0].0).map(|()| Kept(input))
        }
        NOT_HERE => Err(CopyError::NotOnThisDesktop),
        "" => Err(CopyError::Failed("no answer".to_string())),
        reason => Err(CopyError::Failed(reason.to_string())),
    }
}

/// Wayland never says that a copy was accepted. The proof is to ask what is
/// offered, as a program that pastes would. Several times: the keeper answers
/// just before it hands its offer over.
fn verify(expected: &str) -> Result<(), CopyError> {
    const TRIES: u32 = 12;
    const PAUSE: Duration = Duration::from_millis(40);
    let mut last = CopyError::TimedOut;
    for _ in 0..TRIES {
        let types =
            within_limit(|| paste::get_mime_types(ClipboardType::Regular, Seat::Unspecified))
                .ok_or(CopyError::TimedOut)?;
        last = match types {
            Ok(types) if types.contains(expected) => return Ok(()),
            Ok(_) => CopyError::Failed("replaced at once".to_string()),
            Err(error) => CopyError::Failed(error.to_string()),
        };
        thread::sleep(PAUSE);
    }
    Err(last)
}

/// The other side of [`copy`]: reads what to offer from `input`, offers it,
/// answers on `output`, shows the notification that can follow on `input`, and
/// returns when something else is copied.
pub fn keep(input: impl Read + Send + 'static, mut output: impl Write) -> io::Result<()> {
    let mut input = BufReader::new(input);
    let sources = match sources(&mut input) {
        Ok(sources) => sources,
        Err(error) => {
            writeln!(output, "cut on the way")?;
            return Err(error);
        }
    };

    let picture = sources.iter().find(|(name, _)| name == PNG);
    let png = picture.map_or_else(Vec::new, |(_, png)| png.clone());
    let sources = sources.into_iter().map(|(name, part)| MimeSource {
        source: Source::Bytes(part.into()),
        mime_type: MimeType::Specific(name),
    });
    let mut options = Options::new();
    options.foreground(true);
    let copy = match options.prepare_copy_multi(sources.collect()) {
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

    let (sender, answered) = mpsc::channel::<()>();
    thread::spawn(move || {
        // Dropped at the end of this thread, whatever happens in it.
        let _sender = sender;
        let mut line = Vec::new();
        if input.read_to_end(&mut line).is_ok()
            && let Ok(announcement) = serde_json::from_slice::<Announcement>(&line)
        {
            // The words of the buttons are the only ones of this process.
            let preferences =
                preferences::file_path().and_then(|path| preferences::load(&path).ok());
            if let Some(preferences) = preferences {
                i18n::set_locale(preferences.language.locale());
            }
            notification::show_with_buttons(&announcement, &png);
        }
    });
    let served = copy.serve().map_err(io::Error::other);
    // A notification on the screen with buttons that do nothing would lie.
    let _ = answered.recv_timeout(LAST_ANSWER);
    served
}

/// Reads exactly what was announced: whoever sends it can end in the middle,
/// and a pipe does not say so.
fn sources(input: &mut impl BufRead) -> io::Result<Vec<(String, Vec<u8>)>> {
    let mut list = Vec::new();
    input.read_until(b'\n', &mut list)?;
    let Offer(parts) = serde_json::from_slice(&list)?;
    let read = |(name, length): (String, usize)| {
        let mut part = Vec::new();
        input.by_ref().take(length as u64).read_to_end(&mut part)?;
        if part.len() < length {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        Ok((name, part))
    };
    parts.into_iter().map(read).collect()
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
        let sent = b"[[\"image/png\",3]]\nabc";
        assert!(keep(&sent[..], &mut answer).is_err());
        assert_eq!(answer, format!("{NOT_HERE}\n").as_bytes());
    }

    #[test]
    fn a_picture_cut_on_its_way_is_never_offered() {
        for sent in ["", "[[\"image/png\",", "[[\"image/png\",3]]\nab"] {
            let mut answer = Vec::new();
            assert!(keep(sent.as_bytes(), &mut answer).is_err());
            assert_eq!(answer, b"cut on the way\n");
        }
    }

    #[test]
    fn a_copied_file_is_a_list_a_path_and_a_picture() {
        let paths = [PathBuf::from("/home/ada/Images/été 100%.png")];
        let file = Copy::Files {
            paths: &paths,
            png: Some(b"png"),
        };
        let address = "file:///home/ada/Images/%C3%A9t%C3%A9%20100%25.png";
        let written: Vec<_> = parts(&file)
            .into_iter()
            .map(|(name, part)| (name, String::from_utf8(part.into_owned()).unwrap()))
            .collect();
        assert_eq!(
            written,
            [
                (TEXT, "/home/ada/Images/été 100%.png".to_string()),
                (FILES, format!("{address}\r\n")),
                (GNOME_FILES, format!("copy\n{address}")),
                (PNG, "png".to_string()),
            ]
        );
        assert_eq!(single_file(&written[1].1).as_ref(), Some(&paths[0]));
        // A program that prefers text must not get a path out of a picture.
        assert_eq!(parts(&Copy::Picture(b"png")).len(), 1);

        let paths = ["/a b.png", "/c.png"].map(PathBuf::from);
        let files = Copy::Files {
            paths: &paths,
            png: None,
        };
        let written: Vec<_> = parts(&files)
            .into_iter()
            .map(|(_, part)| String::from_utf8(part.into_owned()).unwrap())
            .collect();
        assert_eq!(
            written,
            [
                "/a b.png\n/c.png",
                "file:///a%20b.png\r\nfile:///c.png\r\n",
                "copy\nfile:///a%20b.png\nfile:///c.png",
            ]
        );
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
