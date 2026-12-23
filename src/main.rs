#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod app;
mod capture_lock;
mod engine;
#[cfg(all(test, target_os = "linux"))]
#[path = "../tests/fake_desktop/mod.rs"]
mod fake_desktop;
mod i18n;
mod logging;
mod preferences;
mod quick;
mod screens;
mod shortcuts;
mod trouble;
mod ui;

use engine::capture::{self, Capture, CaptureError};
use i18n::t_with;
use std::cell::RefCell;
use std::ffi::OsString;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

/// The program's name: a proper noun, the same in every language, and the
/// folder its files live in.
pub const NAME: &str = "Photogenic";

/// The commands, as they are typed.
pub const REGION: &str = "region";
pub const WINDOW: &str = "window";
pub const SCREEN: &str = "screen";
pub const COPY: &str = "--copy";

/// Set by a Photogenic that starts another one for a capture: its own window
/// has to leave the screen first.
pub const LATER: &str = "PHOTOGENIC_CAPTURE_LATER";
/// About twice the time a compositor takes to fade a window out.
const LEAVING: Duration = Duration::from_millis(450);

/// What the command line asks for.
#[derive(Debug, PartialEq)]
enum Cli {
    Home,
    File(PathBuf),
    StandardInput,
    /// A capture that goes to the editor.
    Capture(quick::Target),
    /// A region that is copied and saved without the editor.
    QuickRegion,
    /// A capture that is copied and saved without any window.
    Quick(quick::Target),
    /// Photogenic started by itself to keep a copy, see `engine::clipboard`.
    #[cfg(target_os = "linux")]
    KeepCopy,
    Version,
    Help,
    Unknown(String),
}

/// What the window opens with.
pub enum Start {
    Home,
    File(PathBuf),
    StandardInput,
    Region {
        capture: Result<Capture, CaptureError>,
        is_quick: bool,
    },
    Window(Result<Capture, CaptureError>),
    Screen(Result<Capture, CaptureError>),
}

/// Reads the arguments after the program name. The first one that cannot be
/// used is the one to report.
fn parse_args(args: impl Iterator<Item = OsString>) -> Cli {
    use quick::Target;
    let given: Vec<_> = args.collect();
    let words: Vec<_> = given.iter().map(|arg| arg.to_string_lossy()).collect();
    let words: Vec<_> = words.iter().map(|word| &**word).collect();
    match words[..] {
        [] => Cli::Home,
        ["-V" | "--version", ..] => Cli::Version,
        ["-h" | "--help", ..] => Cli::Help,
        ["-"] => Cli::StandardInput,
        [REGION] => Cli::Capture(Target::Region),
        [WINDOW] => Cli::Capture(Target::Window),
        [SCREEN] => Cli::Capture(Target::Screen),
        [REGION, COPY] => Cli::QuickRegion,
        [WINDOW, COPY] => Cli::Quick(Target::Window),
        [SCREEN, COPY] => Cli::Quick(Target::Screen),
        #[cfg(target_os = "linux")]
        [engine::clipboard::KEEPER] => Cli::KeepCopy,
        [REGION | WINDOW | SCREEN, COPY, other, ..] | [REGION | WINDOW | SCREEN, other, ..] => {
            Cli::Unknown(other.to_string())
        }
        // A file whose name starts with a dash: "photogenic -- -a.png".
        ["--", _] => Cli::File(PathBuf::from(&given[1])),
        [option, ..] if option.starts_with('-') || option.is_empty() => {
            Cli::Unknown(option.to_string())
        }
        [_] => Cli::File(PathBuf::from(&given[0])),
        [_, other, ..] => Cli::Unknown(other.to_string()),
    }
}

/// Exactly `<binary> X.Y.Z`: the release workflow smoke-tests it.
const VERSION_LINE: &str = concat!(env!("CARGO_PKG_NAME"), " ", env!("CARGO_PKG_VERSION"));

fn usage() -> String {
    t_with("usage", &[("bin", env!("CARGO_PKG_NAME")), ("name", NAME)])
}

fn main() -> ExitCode {
    // The system's language until the preferences are read: --help uses it.
    i18n::set_locale(i18n::system_locale());

    // Before the log, the preferences and the window, so these work without a
    // display and leave nothing on the disk.
    let cli = parse_args(std::env::args_os().skip(1));
    #[cfg(windows)]
    if matches!(cli, Cli::Version | Cli::Help | Cli::Unknown(_)) {
        attach_parent_console();
    }
    let start = match cli {
        Cli::Home => Start::Home,
        Cli::File(path) => Start::File(path),
        Cli::StandardInput => Start::StandardInput,
        Cli::Capture(target) => return capture(target, false),
        Cli::QuickRegion => return capture(quick::Target::Region, true),
        #[cfg(target_os = "linux")]
        Cli::KeepCopy => {
            // The one who asked has read the reason on standard output.
            return match engine::clipboard::keep(std::io::stdin(), std::io::stdout()) {
                Ok(()) => ExitCode::SUCCESS,
                Err(_) => ExitCode::FAILURE,
            };
        }
        Cli::Quick(target) => {
            logging::init();
            return quick::run(target);
        }
        Cli::Version => {
            println!("{VERSION_LINE}");
            return ExitCode::SUCCESS;
        }
        Cli::Help => {
            println!("{VERSION_LINE}\n\n{}", usage());
            return ExitCode::SUCCESS;
        }
        Cli::Unknown(arg) => {
            eprintln!(
                "{}\n\n{}",
                t_with("unknown_argument", &[("arg", &arg)]),
                usage()
            );
            return ExitCode::from(2);
        }
    };
    logging::init();
    open_window(start, None)
}

/// Freezes the screens, then shows them in a window that covers one.
fn capture(target: quick::Target, is_quick: bool) -> ExitCode {
    let Some(lock) = capture_lock::take() else {
        // Another one is already waiting for a choice.
        return ExitCode::SUCCESS;
    };
    logging::init();
    if std::env::var_os(LATER).is_some() {
        std::thread::sleep(LEAVING);
    }
    let with_pointer = preferences::file_path()
        .and_then(|path| preferences::load(&path).ok())
        .is_some_and(|prefs| prefs.captures.with_pointer);
    let capture = capture::take(with_pointer);
    let start = match target {
        quick::Target::Region => Start::Region { capture, is_quick },
        quick::Target::Window => Start::Window(capture),
        quick::Target::Screen => Start::Screen(capture),
    };
    open_window(start, Some(lock))
}

fn open_window(start: Start, lock: Option<capture_lock::CaptureLock>) -> ExitCode {
    without_opengl();
    tracing::info!("{VERSION_LINE}");

    // A capture covers the screen it comes from. A picture opened otherwise is
    // in a window like any other, which can be moved and closed.
    let covers = matches!(
        &start,
        Start::Region { capture: Ok(_), .. } | Start::Window(Ok(_)) | Start::Screen(Ok(_))
    );
    let settings = iced::window::Settings {
        size: ui::look::DRAWN_FOR,
        min_size: Some(ui::look::SMALLEST),
        fullscreen: covers,
        decorations: !covers,
        #[cfg(target_os = "linux")]
        platform_specific: iced::window::settings::PlatformSpecific {
            application_id: env!("CARGO_PKG_NAME").to_string(),
            ..Default::default()
        },
        ..iced::window::Settings::default()
    };
    // iced asks for the first state once, through a function it could call
    // again.
    let first = RefCell::new(Some((start, lock)));
    let last_words = app::LastWords::default();
    let told = last_words.clone();
    let boot = move || {
        let (start, lock) = first.take().unwrap_or((Start::Home, None));
        app::App::boot(start, lock, last_words.clone())
    };

    // The Colony fonts: JetBrainsMono Nerd Font for the interface and its
    // glyphs, OpenDyslexic for the accessibility swap, Font Awesome.
    let result = colony_ui::fonts::BYTES
        .into_iter()
        .fold(
            iced::application(boot, app::App::update, app::App::view),
            |application, font| application.font(font),
        )
        .title(NAME)
        .window(settings)
        // The window asks first when there is work to lose.
        .exit_on_close_request(false)
        // The symbols and the corners are shapes.
        .antialiasing(true)
        .theme(app::App::theme)
        .subscription(app::App::subscription)
        .default_font(colony_ui::ui_font())
        .run();

    // Once the window is gone, or it would cover the screen for as long as the
    // desktop takes to show it.
    if let Some(words) = told.lock().ok().and_then(|mut told| told.take()) {
        quick::notify(&words);
    }
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            tracing::error!("cannot open the window: {error}");
            eprintln!("{}", t_with("no_window", &[("reason", &error.to_string())]));
            ExitCode::FAILURE
        }
    }
}

/// Through OpenGL, iced leaves out shapes: the bar would have no symbols. A
/// computer without Vulkan gets iced's software renderer instead.
fn without_opengl() {
    const CHOICE: &str = "WGPU_BACKEND";
    if std::env::var_os(CHOICE).is_none() {
        // SAFETY: the only other threads so far were those of the capture,
        // which have ended or no longer read the environment.
        unsafe { std::env::set_var(CHOICE, "vulkan,metal,dx12") };
    }
}

/// A windowed build starts with no console, so the text of `--version`,
/// `--help` or an error would show nowhere even when a terminal started it.
/// This borrows that terminal's console. Output redirected to a file or a pipe
/// still goes there. Not for a normal launch: a process attached to a console
/// ends with it.
#[cfg(windows)]
fn attach_parent_console() {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn AttachConsole(process_id: u32) -> i32;
    }
    const ATTACH_PARENT_PROCESS: u32 = u32::MAX;

    // SAFETY: AttachConsole takes a process ID and touches nothing in this
    // process's memory. Its only failure, no console to attach to, is ignored
    // on purpose.
    unsafe {
        AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Cli {
        parse_args(args.iter().map(OsString::from))
    }

    #[test]
    fn only_what_is_known_is_accepted() {
        use quick::Target;
        assert_eq!(parse(&[]), Cli::Home);
        assert_eq!(parse(&["--version"]), Cli::Version);
        assert_eq!(parse(&["-V"]), Cli::Version);
        assert_eq!(parse(&["--help"]), Cli::Help);
        assert_eq!(parse(&["-h"]), Cli::Help);
        assert_eq!(parse(&["--nope"]), Cli::Unknown("--nope".into()));
        assert_eq!(parse(&["region"]), Cli::Capture(Target::Region));
        assert_eq!(parse(&["window"]), Cli::Capture(Target::Window));
        assert_eq!(parse(&["screen"]), Cli::Capture(Target::Screen));
        assert_eq!(parse(&["region", "--copy"]), Cli::QuickRegion);
        assert_eq!(parse(&["screen", "--copy"]), Cli::Quick(Target::Screen));
        assert_eq!(parse(&["window", "--copy"]), Cli::Quick(Target::Window));
        assert_eq!(
            parse(&["window", "--copy", "--nope"]),
            Cli::Unknown("--nope".into())
        );
        assert_eq!(parse(&["screen", "2"]), Cli::Unknown("2".into()));
        assert_eq!(parse(&[""]), Cli::Unknown(String::new()));
    }

    #[test]
    fn anything_else_is_one_picture() {
        assert_eq!(parse(&["-"]), Cli::StandardInput);
        assert_eq!(parse(&["a b.png"]), Cli::File("a b.png".into()));
        assert_eq!(parse(&["./screen"]), Cli::File("./screen".into()));
        assert_eq!(parse(&["--", "-a.png"]), Cli::File("-a.png".into()));
        assert_eq!(parse(&["a.png", "b.png"]), Cli::Unknown("b.png".into()));
    }
}
