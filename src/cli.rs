//! What the command line asks for.

use crate::i18n::{t, t_with};
use std::ffi::{OsStr, OsString};
use std::ops::RangeInclusive;
use std::path::PathBuf;
use std::time::Duration;

/// The commands and the options, as they are typed.
pub const REGION: &str = "region";
pub const WINDOW: &str = "window";
pub const SCREEN: &str = "screen";
pub const AGAIN: &str = "again";
pub const SCROLL: &str = "scroll";
pub const COPY: &str = "--copy";
const OUTPUT: &str = "--output";
const STDOUT: &str = "--stdout";
const JSON: &str = "--json";
const DELAY: &str = "--delay";
const CURSOR: &str = "--cursor";
const ALONE: &str = "--alone";
const TRANSPARENT: &str = "--transparent";

/// In seconds.
const DELAYS: RangeInclusive<u64> = 1..=60;
/// What the key gives, without a number to type.
pub const USUAL_DELAY: Duration = Duration::from_secs(3);

#[derive(Debug, PartialEq)]
pub enum Cli {
    Home,
    File(PathBuf),
    StandardInput,
    Capture(Request),
    /// Photogenic started by itself to keep a copy, see `engine::clipboard`.
    #[cfg(target_os = "linux")]
    KeepCopy,
    /// The same to show photos on the screen, see `on_screen`.
    #[cfg(target_os = "linux")]
    KeepOnScreen,
    Version,
    Help,
    /// The sentence that says what cannot be used.
    Wrong(String),
}

/// A capture, and what becomes of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub what: What,
    pub delay: Option<Duration>,
    /// The mouse pointer is in the picture, whatever Preferences say.
    pub with_pointer: bool,
    pub ending: Ending,
    /// Says what was done on standard output, for a script.
    pub json: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum What {
    /// Always chosen in the window.
    Region,
    /// The one that has the keyboard, as it is on the screen.
    Window,
    /// The same without what covers it.
    WindowAlone { transparent: bool },
    /// The screen that has the keyboard.
    Screen,
    /// The frame of the last capture.
    Again,
    /// What the user scrolls in a region, which is chosen in the window.
    Scroll,
}

impl What {
    /// Whether the user chooses the region.
    pub fn is_chosen(self) -> bool {
        matches!(self, Self::Region | Self::Scroll)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ending {
    Editor,
    /// Without the editor.
    Straight {
        copy: bool,
        to: Place,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Place {
    /// The folder of the captures, unless Preferences say to save nothing.
    Folder,
    /// This file, which must not exist.
    File(PathBuf),
    /// Standard output.
    Pipe,
}

/// Reads the arguments after the program name.
pub fn parse(args: impl Iterator<Item = OsString>) -> Cli {
    let given: Vec<_> = args.collect();
    let words: Vec<_> = given.iter().map(|arg| arg.to_string_lossy()).collect();
    let words: Vec<_> = words.iter().map(|word| &**word).collect();
    let what = |word| {
        [
            (REGION, What::Region),
            (WINDOW, What::Window),
            (SCREEN, What::Screen),
            (AGAIN, What::Again),
            (SCROLL, What::Scroll),
        ]
        .into_iter()
        .find(|(name, _)| *name == word)
        .map(|(_, what)| what)
    };
    match words[..] {
        [] => Cli::Home,
        ["-V" | "--version", ..] => Cli::Version,
        ["-h" | "--help", ..] => Cli::Help,
        ["-"] => Cli::StandardInput,
        #[cfg(target_os = "linux")]
        [crate::engine::clipboard::KEEPER] => Cli::KeepCopy,
        #[cfg(target_os = "linux")]
        [crate::on_screen::SHOWER] => Cli::KeepOnScreen,
        // A file whose name starts with a dash: "photogenic -- -a.png".
        ["--", _] => Cli::File(PathBuf::from(&given[1])),
        [word, ..] if let Some(what) = what(word) => {
            Request::read(what, &given[1..]).map_or_else(Cli::Wrong, Cli::Capture)
        }
        [option, ..] if option.starts_with('-') || option.is_empty() => unknown(option),
        [_] => Cli::File(PathBuf::from(&given[0])),
        [_, other, ..] => unknown(other),
    }
}

/// "--output=FILE" in two. A name of a file can be something else than Unicode,
/// and has to stay as it is.
fn split(arg: &OsStr) -> (&OsStr, Option<&OsStr>) {
    let bytes = arg.as_encoded_bytes();
    let Some(sign) = bytes.iter().position(|byte| *byte == b'=') else {
        return (arg, None);
    };
    // SAFETY: both parts come from `as_encoded_bytes`, cut beside a character
    // of ASCII, which is always a place to cut.
    let part = |bytes| unsafe { OsStr::from_encoded_bytes_unchecked(bytes) };
    (part(&bytes[..sign]), Some(part(&bytes[sign + 1..])))
}

fn unknown(word: &str) -> Cli {
    Cli::Wrong(t_with("unknown_argument", &[("arg", word)]))
}

impl Request {
    pub fn new(what: What) -> Self {
        Self {
            what,
            delay: None,
            with_pointer: false,
            ending: Ending::Editor,
            json: false,
        }
    }

    /// Without the editor at the end.
    pub fn is_straight(&self) -> bool {
        self.ending != Ending::Editor
    }

    /// The first argument that cannot be used is the one to report, then the
    /// options that do not go together.
    fn read(what: What, args: &[OsString]) -> Result<Self, String> {
        let mut request = Self::new(what);
        let (mut copy, mut stdout, mut alone, mut transparent) = (false, false, false, false);
        let mut output = None;
        let mut args = args.iter().map(OsString::as_os_str);
        while let Some(arg) = args.next() {
            let written = arg.to_string_lossy();
            let (option, joined) = split(arg);
            let mut value = || joined.or_else(|| args.next());
            match &*option.to_string_lossy() {
                OUTPUT => {
                    // "--output --copy" has lost its file.
                    let is_file = |file: &&OsStr| {
                        let is_option = file.to_string_lossy().starts_with("--");
                        !file.is_empty() && (joined.is_some() || !is_option)
                    };
                    let file = value()
                        .filter(is_file)
                        .ok_or_else(|| t("output_needs_a_file").to_string())?;
                    // The program can go elsewhere, and the answer names a
                    // file that has to be found from anywhere.
                    output = Some(std::path::absolute(file).unwrap_or_else(|_| file.into()));
                }
                DELAY => {
                    let seconds = value().and_then(OsStr::to_str);
                    let seconds = seconds.and_then(|seconds| seconds.parse().ok());
                    let seconds = seconds.filter(|seconds| DELAYS.contains(seconds));
                    let seconds = seconds.ok_or_else(|| t("delay_needs_seconds").to_string())?;
                    request.delay = Some(Duration::from_secs(seconds));
                }
                _ if joined.is_some() => {
                    return Err(t_with("unknown_argument", &[("arg", &written)]));
                }
                COPY => copy = true,
                STDOUT => stdout = true,
                JSON => request.json = true,
                CURSOR => request.with_pointer = true,
                ALONE => alone = true,
                TRANSPARENT => transparent = true,
                _ => return Err(t_with("unknown_argument", &[("arg", &written)])),
            }
        }

        let against = |a: &str, b: &str| Err(t_with("options_against", &[("a", a), ("b", b)]));
        let without = |a: &str, b: &str| Err(t_with("option_needs", &[("a", a), ("b", b)]));
        // It would be there in every part of the strip.
        if request.with_pointer && what == What::Scroll {
            return against(SCROLL, CURSOR);
        }
        if alone && what != What::Window {
            return without(ALONE, WINDOW);
        }
        if transparent && !alone {
            return without(TRANSPARENT, ALONE);
        }
        if stdout && output.is_some() {
            return against(STDOUT, OUTPUT);
        }
        // Both would write on the same output.
        if stdout && request.json {
            return against(STDOUT, JSON);
        }
        if alone {
            request.what = What::WindowAlone { transparent };
        }
        let to = match output {
            Some(file) => Place::File(file),
            None if stdout => Place::Pipe,
            None => Place::Folder,
        };
        if copy || to != Place::Folder {
            request.ending = Ending::Straight { copy, to };
        }
        Ok(request)
    }

    /// The arguments that ask for the same, to start again.
    #[cfg(any(test, target_os = "linux"))]
    pub fn to_args(&self) -> Vec<OsString> {
        let mut args: Vec<OsString> = Vec::new();
        let mut push = |words: &[&str]| args.extend(words.iter().map(OsString::from));
        match self.what {
            What::Region => push(&[REGION]),
            What::Window => push(&[WINDOW]),
            What::WindowAlone { transparent: false } => push(&[WINDOW, ALONE]),
            What::WindowAlone { transparent: true } => push(&[WINDOW, ALONE, TRANSPARENT]),
            What::Screen => push(&[SCREEN]),
            What::Again => push(&[AGAIN]),
            What::Scroll => push(&[SCROLL]),
        }
        if let Some(delay) = self.delay {
            push(&[DELAY, &delay.as_secs().to_string()]);
        }
        if self.with_pointer {
            push(&[CURSOR]);
        }
        if self.json {
            push(&[JSON]);
        }
        if let Ending::Straight { copy, to } = &self.ending {
            if *copy {
                push(&[COPY]);
            }
            match to {
                Place::Folder => {}
                Place::Pipe => push(&[STDOUT]),
                Place::File(file) => {
                    push(&[OUTPUT]);
                    args.push(file.into());
                }
            }
        }
        args
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::tests::with_globals;

    fn read(args: &[&str]) -> Cli {
        parse(args.iter().map(OsString::from))
    }

    fn request(args: &[&str]) -> Request {
        match read(args) {
            Cli::Capture(request) => request,
            other => panic!("{args:?}: {other:?}"),
        }
    }

    #[test]
    fn a_command_without_an_option_opens_the_editor() {
        for (command, what) in [
            ("region", What::Region),
            ("window", What::Window),
            ("screen", What::Screen),
            ("again", What::Again),
            ("scroll", What::Scroll),
        ] {
            assert_eq!(request(&[command]), Request::new(what));
        }
        assert_eq!(read(&[]), Cli::Home);
        assert_eq!(read(&["--version"]), Cli::Version);
        assert_eq!(read(&["-V"]), Cli::Version);
        assert_eq!(read(&["--help"]), Cli::Help);
        assert_eq!(read(&["-h"]), Cli::Help);
    }

    #[test]
    fn each_option_is_read_and_can_be_written_again() {
        let straight = |copy, to| Ending::Straight { copy, to };
        let file = || Place::File(std::path::absolute("a b.png").unwrap());
        for (args, expected) in [
            (
                &["screen", "--copy"][..],
                Request {
                    ending: straight(true, Place::Folder),
                    ..Request::new(What::Screen)
                },
            ),
            (
                &["again", "--stdout", "--cursor"],
                Request {
                    ending: straight(false, Place::Pipe),
                    with_pointer: true,
                    ..Request::new(What::Again)
                },
            ),
            (
                &["region", "--output", "a b.png", "--json"],
                Request {
                    ending: straight(false, file()),
                    json: true,
                    ..Request::new(What::Region)
                },
            ),
            (
                &["region", "--output=a b.png", "--copy"],
                Request {
                    ending: straight(true, file()),
                    ..Request::new(What::Region)
                },
            ),
            (
                &["window", "--transparent", "--alone", "--delay", "3"],
                Request {
                    delay: Some(Duration::from_secs(3)),
                    ..Request::new(What::WindowAlone { transparent: true })
                },
            ),
            (
                &["scroll", "--copy", "--delay", "3"],
                Request {
                    delay: Some(Duration::from_secs(3)),
                    ending: straight(true, Place::Folder),
                    ..Request::new(What::Scroll)
                },
            ),
            (
                &["screen", "--delay=60", "--json"],
                Request {
                    delay: Some(Duration::from_secs(60)),
                    json: true,
                    ..Request::new(What::Screen)
                },
            ),
        ] {
            let read = request(args);
            assert_eq!(read, expected, "{args:?}");
            assert_eq!(parse(read.to_args().into_iter()), Cli::Capture(expected));
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_file_keeps_a_name_that_is_not_unicode() {
        use std::os::unix::ffi::OsStringExt;
        let name = |start: &str| {
            let mut bytes = start.as_bytes().to_vec();
            bytes.extend(b"/tmp/caf\xe9=1.png");
            OsString::from_vec(bytes)
        };
        let command = || OsString::from("screen");
        let joined = parse([command(), name("--output=")].into_iter());
        let apart = parse([command(), "--output".into(), name("")].into_iter());
        assert_eq!(joined, apart);
        let Cli::Capture(request) = joined else {
            panic!("{joined:?}");
        };
        let to = Place::File(name("").into());
        assert_eq!(request.ending, Ending::Straight { copy: false, to });
    }

    #[test]
    fn what_cannot_be_used_is_said_and_never_left_out() {
        with_globals(|| {
            for (args, words) in [
                (&["--nope"][..], "--nope"),
                (&["screen", "2"], "2"),
                (&["screen", "--copy", "--nope"], "--nope"),
                (&["screen", "--copy=yes"], "--copy=yes"),
                (&["screen", ""], ""),
                (&[""], ""),
                (&["a.png", "b.png"], "b.png"),
                (&["a.png", "--copy"], "--copy"),
                (&["screen", "--output"], "file"),
                (&["screen", "--output="], "file"),
                (&["screen", "--output", "--copy"], "file"),
                (&["screen", "--delay"], "seconds"),
                (&["screen", "--delay", "0"], "seconds"),
                (&["screen", "--delay", "61"], "seconds"),
                (&["screen", "--delay", "-1"], "seconds"),
                (&["screen", "--stdout", "--json"], "--json"),
                (&["screen", "--stdout", "--output", "a"], "--output"),
                (&["screen", "--alone"], "--alone"),
                (&["window", "--transparent"], "--transparent"),
                (&["scroll", "--cursor", "--copy"], "--cursor"),
            ] {
                let Cli::Wrong(sentence) = read(args) else {
                    panic!("{args:?} was accepted");
                };
                assert!(sentence.contains(words), "{args:?}: {sentence}");
            }
        });
    }

    #[test]
    fn anything_else_is_one_picture() {
        assert_eq!(read(&["-"]), Cli::StandardInput);
        assert_eq!(read(&["a b.png"]), Cli::File("a b.png".into()));
        assert_eq!(read(&["./screen"]), Cli::File("./screen".into()));
        assert_eq!(read(&["--", "-a.png"]), Cli::File("-a.png".into()));
    }
}
