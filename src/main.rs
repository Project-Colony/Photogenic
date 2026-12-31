#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod app;
mod capture_lock;
mod cli;
mod countdown;
mod dates;
mod engine;
#[cfg(all(test, target_os = "linux"))]
#[path = "../tests/fake_desktop/mod.rs"]
mod fake_desktop;
mod i18n;
mod icon;
#[cfg_attr(
    not(target_os = "linux"),
    allow(dead_code, reason = "nothing is laid over the screens there")
)]
mod layer;
mod logging;
mod notification;
mod on_screen;
mod preferences;
mod programs;
mod quick;
mod report;
mod screens;
#[cfg_attr(
    not(target_os = "linux"),
    allow(dead_code, reason = "no region can be chosen there")
)]
mod scrolling;
#[cfg(target_os = "linux")]
mod shared_memory;
mod shortcuts;
mod trace;
mod trouble;
mod ui;
mod veil;

use app::Session;
use cli::{Cli, Request};
use countdown::Countdown;
use engine::capture::{self, Capture, CaptureError};
use engine::last_frame::{self, LastFrame};
use engine::span::Taken;
use i18n::{t, t_with};
use iced::Size;
use quick::Shot;
use report::{Ended, Outcome};
use std::cell::RefCell;
use std::path::PathBuf;
use std::process::ExitCode;
use std::thread::JoinHandle;
use std::time::Duration;
use veil::Veil;

/// The program's name: a proper noun, the same in every language, and the
/// folder its files live in.
pub const NAME: &str = "Photogenic";

/// Set by a Photogenic that starts another one for a capture: its own window
/// has to leave the screen first.
pub const LATER: &str = "PHOTOGENIC_CAPTURE_LATER";
/// About twice the time a compositor takes to fade a window out.
const LEAVING: Duration = Duration::from_millis(450);

/// What the window opens with.
pub enum Start {
    Home,
    File(PathBuf),
    StandardInput,
    /// The part of the screens that was asked for.
    Taken(Box<Taken>),
    /// The user chooses. The sentence says why, when something else was asked.
    Choice(Capture, Option<String>),
    /// There is no capture.
    Failed(CaptureError),
}

/// Exactly `<binary> X.Y.Z`: the release workflow smoke-tests it.
const VERSION_LINE: &str = concat!(env!("CARGO_PKG_NAME"), " ", env!("CARGO_PKG_VERSION"));

fn usage() -> String {
    t_with("usage", &[("bin", env!("CARGO_PKG_NAME")), ("name", NAME)])
}

fn main() -> ExitCode {
    trace::start();
    without_opengl();
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    with_few_pools();
    // The system's language until the preferences are read: --help uses it.
    i18n::set_locale(i18n::system_locale());

    // Before the log, the preferences and the window, so these work without a
    // display and leave nothing on the disk.
    let cli = cli::parse(std::env::args_os().skip(1));
    #[cfg(windows)]
    if matches!(cli, Cli::Version | Cli::Help | Cli::Wrong(_)) {
        attach_parent_console();
    }
    let start = match cli {
        Cli::Home => Start::Home,
        Cli::File(path) => Start::File(path),
        Cli::StandardInput => Start::StandardInput,
        Cli::Capture(request) => {
            let wants_json = request.json;
            return capture(request).answer(wants_json);
        }
        #[cfg(target_os = "linux")]
        Cli::KeepCopy => {
            return status(engine::clipboard::keep(std::io::stdin(), std::io::stdout()));
        }
        #[cfg(target_os = "linux")]
        Cli::KeepOnScreen => {
            return status(on_screen::run(std::io::stdin(), std::io::stdout()));
        }
        Cli::Version => return report::print(VERSION_LINE),
        Cli::Help => return report::print(&format!("{VERSION_LINE}\n\n{}", usage())),
        Cli::Wrong(sentence) => {
            let bin = env!("CARGO_PKG_NAME");
            eprintln!("{sentence}\n{}", t_with("see_help", &[("bin", bin)]));
            return Ended::WrongUse.answer(false);
        }
    };
    logging::init();
    match open_window(start, Session::default()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(ended) => ended.answer(false),
    }
}

/// For a process that has already given its reason to the one who asked.
#[cfg(target_os = "linux")]
fn status(ended: std::io::Result<()>) -> ExitCode {
    match ended {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::FAILURE,
    }
}

/// Freezes the screens, then ends the work or shows the window that does.
fn capture(request: Request) -> Ended {
    if let Some(problem) = quick::wrong_output(&request) {
        return quick::fail(&request, &problem);
    }
    let Some(lock) = capture_lock::take() else {
        // The other one waits for a choice, or counts down: that one stops.
        capture_lock::ask_to_stop();
        eprintln!("{}", t("capture_in_progress"));
        return Ended::Cancelled;
    };
    logging::init();
    // The defaults are good enough when the file cannot be read.
    let prefs = preferences::file_path()
        .and_then(|path| preferences::load(&path).ok())
        .unwrap_or_default();
    prefs.apply();
    let _warm = (!request.is_straight() || request.what.is_chosen()).then(warm_up);
    trace::mark("the preferences are read");

    if let Some(delay) = request.delay
        && countdown::wait(delay) == Countdown::Stopped
    {
        return Ended::Cancelled;
    }
    if std::env::var_os(LATER).is_some() {
        std::thread::sleep(LEAVING);
    }
    let with_pointer = request.with_pointer || prefs.captures.with_pointer;
    let capture = match capture::take(with_pointer) {
        Ok(capture) => capture,
        Err(problem) if request.is_straight() && !request.what.is_chosen() => {
            return quick::fail(&request, &problem.message());
        }
        Err(problem) => return show(Start::Failed(problem), request, lock, None, None),
    };
    let screen = &capture.screens[0];
    let over = screen.is_taken.then(|| screen.place.size());
    trace::mark("the screens are captured");

    let last = last_frame::file_path().and_then(|path| LastFrame::load(&path));
    let start = match quick::pick(request.what, with_pointer, &capture, last.as_ref()) {
        Shot::Taken(taken) if request.is_straight() => {
            // The pixels are here: a slow disk must not refuse the next one.
            drop(lock);
            return quick::end(&request, &prefs.captures, &taken);
        }
        Shot::Taken(taken) => {
            let veil = Veil::over(&capture, false);
            trace::mark("the frozen screen is shown");
            return show(Start::Taken(taken), request, lock, veil, over);
        }
        Shot::NoWindow(problem) if request.is_straight() => {
            return quick::fail(&request, &quick::no_window(&problem));
        }
        Shot::NoWindow(problem) => Some(problem.message()),
        Shot::Choice(why) => why,
    };
    let veil = Veil::over(&capture, true);
    trace::mark("the frozen screens are shown");
    show(Start::Choice(capture, start), request, lock, veil, over)
}

/// Opens the window for a capture, and tells how it ended.
fn show(
    start: Start,
    request: Request,
    lock: capture_lock::CaptureLock,
    veil: VeilAndItsEvents,
    over: Option<Size>,
) -> Ended {
    let has_failed = matches!(start, Start::Failed(_));
    let outcome = Outcome::default();
    let session = Session {
        request: Some(request),
        lock: Some(lock),
        outcome: outcome.clone(),
        veil,
        over,
        covers: false,
    };
    if let Err(ended) = open_window(start, session) {
        return ended;
    }
    let otherwise = if has_failed {
        Ended::Failed
    } else {
        Ended::Cancelled
    };
    outcome.take().unwrap_or(otherwise)
}

type VeilAndItsEvents = Option<(
    Veil,
    iced::futures::channel::mpsc::UnboundedReceiver<layer::Seen>,
)>;

/// Two slow things that the window needs, done while the desktop makes the
/// capture: the driver of the graphics card is loaded, and the letters of the
/// interface are found on the disk.
fn warm_up() -> WarmUp {
    let driver = std::thread::spawn(|| {
        use iced::wgpu;
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor::from_env_or_default());
        let adapters = instance.enumerate_adapters(wgpu::Backends::VULKAN);
        trace::mark("the graphics driver is loaded");
        // The driver stays loaded as long as somebody uses it.
        std::mem::forget((instance, adapters));
    });
    let fonts = std::thread::spawn(|| {
        let fonts = iced::advanced::graphics::text::font_system();
        let mut fonts = fonts
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        for font in colony_ui::fonts::BYTES {
            fonts.load_font(font.into());
        }
        trace::mark("the fonts are loaded");
    });
    WarmUp(vec![driver, fonts])
}

/// Waited for before the program ends: a driver that is still being loaded then makes
/// it crash, or hang with the capture key locked.
struct WarmUp(Vec<JoinHandle<()>>);

impl Drop for WarmUp {
    fn drop(&mut self) {
        for thread in self.0.drain(..) {
            let _ = thread.join();
        }
    }
}

fn open_window(start: Start, session: Session) -> Result<(), Ended> {
    tracing::info!("{VERSION_LINE}");
    #[cfg(target_os = "linux")]
    if !has_desktop() {
        eprintln!("{}", t("no_desktop"));
        return Err(Ended::Failed);
    }

    // A capture covers the screen it comes from. A picture opened otherwise is
    // in a window like any other, which can be moved and closed.
    let session = Session {
        covers: matches!(&start, Start::Taken(_) | Start::Choice(..)),
        ..session
    };
    // iced asks for the first state once, through a function it could call
    // again.
    let first = RefCell::new(Some((start, session)));
    let boot = move || {
        let (start, session) = first
            .take()
            .unwrap_or_else(|| (Start::Home, Session::default()));
        app::App::boot(start, session)
    };

    // The Colony fonts: JetBrainsMono Nerd Font for the interface and its
    // glyphs, OpenDyslexic for the accessibility swap, Font Awesome.
    let result = colony_ui::fonts::BYTES
        .into_iter()
        .fold(
            // A program with windows of its own accord: one can go on on
            // another screen in a new one.
            iced::daemon(boot, app::App::update, app::App::view_of),
            |daemon, font| daemon.font(font),
        )
        .title(|_: &app::App, _| NAME.to_string())
        // The symbols and the corners are shapes.
        .antialiasing(true)
        .theme(|app: &app::App, _| app.theme())
        .default_font(colony_ui::ui_font())
        .run();
    result.map_err(|error| {
        tracing::error!("cannot open the window: {error}");
        eprintln!("{}", t_with("no_window", &[("reason", &error.to_string())]));
        Ended::Failed
    })
}

/// Without a desktop, as in a text console, iced stops the program with words for who
/// writes programs.
#[cfg(target_os = "linux")]
fn has_desktop() -> bool {
    let is_set = |name| std::env::var_os(name).is_some_and(|value| !value.is_empty());
    if is_set("WAYLAND_SOCKET") {
        // Only one connection can be made with it.
        return true;
    }
    if is_set("WAYLAND_DISPLAY") {
        return wayland_client::Connection::connect_to_env().is_ok();
    }
    is_set("DISPLAY")
}

/// The window of a capture covers its screen. `over` is the size of a screen
/// that a game has: Hyprland takes it back from the game when another window
/// wants it, but not when this window is a dialog, which it knows by its fixed
/// size.
pub fn window_settings(covers: bool, over: Option<Size>) -> iced::window::Settings {
    iced::window::Settings {
        size: over.unwrap_or(ui::look::DRAWN_FOR),
        min_size: Some(over.unwrap_or(ui::look::SMALLEST)),
        max_size: over,
        resizable: over.is_none(),
        fullscreen: covers && over.is_none(),
        decorations: !covers,
        icon: icon::of_the_window(),
        // The window asks first when there is work to lose.
        exit_on_close_request: false,
        #[cfg(target_os = "linux")]
        platform_specific: iced::window::settings::PlatformSpecific {
            application_id: env!("CARGO_PKG_NAME").to_string(),
            ..Default::default()
        },
        ..iced::window::Settings::default()
    }
}

/// Through OpenGL, iced leaves out shapes: the bar would have no symbols. A
/// computer without Vulkan gets iced's software renderer instead.
fn without_opengl() {
    const CHOICE: &str = "WGPU_BACKEND";
    if std::env::var_os(CHOICE).is_none() {
        // SAFETY: called first of all, before there is any other thread.
        unsafe { std::env::set_var(CHOICE, "vulkan,metal,dx12") };
    }
}

/// The C library of Linux gives each thread a pool of memory of its own, and keeps
/// it when the thread ends. A thread reads each picture of the table: their pools
/// were half of what the window took.
#[cfg(all(target_os = "linux", target_env = "gnu"))]
fn with_few_pools() {
    unsafe extern "C" {
        fn mallopt(parameter: i32, value: i32) -> i32;
    }
    const M_ARENA_MAX: i32 = -8;

    // SAFETY: called before there is any other thread. It takes two numbers, and
    // changes nothing when it does not know the first one.
    unsafe {
        mallopt(M_ARENA_MAX, 2);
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
