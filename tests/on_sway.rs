//! The real program on a real Sway without a screen. It needs `sway`,
//! `swaybg` and `wl-paste`, so it only runs when it is asked for:
//!
//! `cargo test --test on_sway -- --ignored`
#![cfg(target_os = "linux")]

use image::{Rgba, RgbaImage};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::thread;
use std::time::{Duration, Instant};

const SIZE: (u32, u32) = (640, 400);

/// Sway in a folder of its own, ended with the test.
struct Sway {
    process: Child,
    folder: PathBuf,
    display: String,
    socket: PathBuf,
}

impl Drop for Sway {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
        let _ = fs::remove_dir_all(&self.folder);
    }
}

fn wait_for<T>(what: &str, mut look: impl FnMut() -> Option<T>) -> T {
    let start = Instant::now();
    loop {
        if let Some(found) = look() {
            return found;
        }
        assert!(start.elapsed() < Duration::from_secs(20), "no {what}");
        thread::sleep(Duration::from_millis(50));
    }
}

/// The file of `folder` whose name starts with `start` and is no lock.
fn named(folder: &Path, start: &str) -> Option<PathBuf> {
    let mut files = fs::read_dir(folder).ok()?.flatten().map(|file| file.path());
    files.find(|path| {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        name.starts_with(start) && !name.ends_with(".lock")
    })
}

impl Sway {
    /// `ground` covers the whole desktop.
    fn start(ground: &RgbaImage) -> Self {
        use std::os::unix::fs::PermissionsExt;
        let folder = std::env::temp_dir().join(format!("pg-sway-{}", std::process::id()));
        fs::create_dir_all(folder.join("run")).unwrap();
        let private = fs::Permissions::from_mode(0o700);
        fs::set_permissions(folder.join("run"), private).unwrap();
        let picture = folder.join("ground.png");
        ground.save(&picture).unwrap();
        let config = folder.join("config");
        let (width, height) = SIZE;
        let lines = format!(
            "output HEADLESS-1 mode {width}x{height} position 0 0 scale 1\n\
             output HEADLESS-1 background {} fill\n",
            picture.display()
        );
        fs::write(&config, lines).unwrap();
        let process = Command::new("sway")
            .arg("--config")
            .arg(&config)
            .env_remove("WAYLAND_DISPLAY")
            .env_remove("DISPLAY")
            .env("XDG_RUNTIME_DIR", folder.join("run"))
            .env("WLR_BACKENDS", "headless")
            .env("WLR_LIBINPUT_NO_DEVICES", "1")
            .env("WLR_RENDERER", "pixman")
            .stdout(Stdio::null())
            .spawn()
            .expect("sway is installed");
        let mut sway = Self {
            process,
            display: String::new(),
            socket: PathBuf::new(),
            folder,
        };
        let run = sway.folder.join("run");
        let display = wait_for("display", || named(&run, "wayland-"));
        sway.display = display.file_name().unwrap().to_string_lossy().into_owned();
        sway.socket = wait_for("socket", || named(&run, "sway-ipc."));
        sway
    }

    fn command(&self, program: &str, args: &[&str]) -> Command {
        let mut command = Command::new(program);
        command
            .args(args)
            .env_remove("DISPLAY")
            .env_remove("DBUS_SESSION_BUS_ADDRESS")
            .env("HOME", &self.folder)
            .env("XDG_RUNTIME_DIR", self.folder.join("run"))
            .env("WAYLAND_DISPLAY", &self.display)
            .env("SWAYSOCK", &self.socket)
            .env("LANG", "en_US.UTF-8");
        command
    }

    fn photogenic(&self, args: &[&str]) -> Output {
        let mut command = self.command(env!("CARGO_BIN_EXE_photogenic"), args);
        command.output().unwrap()
    }

    /// The screen, through standard output.
    fn screen(&self, more: &[&str]) -> RgbaImage {
        self.try_screen(more)
            .unwrap_or_else(|done| panic!("{done:?}"))
    }

    fn try_screen(&self, more: &[&str]) -> Result<RgbaImage, Output> {
        let done = self.photogenic(&[&["screen", "--stdout"], more].concat());
        if !done.status.success() {
            return Err(done);
        }
        Ok(image::load_from_memory(&done.stdout).unwrap().into_rgba8())
    }
}

#[test]
#[ignore = "needs sway, swaybg and wl-clipboard"]
fn a_known_screen_is_captured_copied_and_waited_for() {
    let ground = RgbaImage::from_fn(SIZE.0, SIZE.1, |x, y| {
        Rgba([(x * 3) as u8, (y * 5) as u8, (x ^ y) as u8, 255])
    });
    let sway = Sway::start(&ground);
    // The ground comes a moment after the desktop, which can take seconds to answer
    // while it starts.
    wait_for("ground", || {
        let screen = sway.try_screen(&[]).ok()?;
        (screen == ground).then_some(())
    });

    let done = sway.photogenic(&["screen", "--copy", "--json"]);
    assert!(done.status.success(), "{done:?}");
    let report = String::from_utf8(done.stdout).unwrap();
    assert!(report.contains(r#""monitor":"HEADLESS-1""#), "{report}");
    // The program has ended, and another one keeps its copy.
    let mut paste = sway.command("wl-paste", &["--type", "image/png"]);
    let pasted = paste.output().unwrap();
    let pasted = image::load_from_memory(&pasted.stdout).unwrap();
    assert!(pasted.into_rgba8() == ground);

    // The corners of the countdown were over the same desktop.
    assert!(sway.screen(&["--delay", "1"]) == ground);

    // A photo stays on the screen, over the ground, where the hand has put it,
    // until it is taken away.
    let photo = sway.folder.join("photo.png");
    let blue = Rgba([10, 20, 230, 255]);
    RgbaImage::from_pixel(120, 80, blue).save(&photo).unwrap();
    let ask = |request: String| {
        let mut shower = sway.command(env!("CARGO_BIN_EXE_photogenic"), &["keep-on-screen"]);
        let mut shower = shower
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let mut input = shower.stdin.take().unwrap();
        writeln!(input, "{request}").unwrap();
        shower
    };
    let path = photo.display();
    let lay = |x: u32, y: u32| {
        let photo = format!(r#"{{"path":"{path}","caption":""}}"#);
        ask(format!(
            r#"{{"lay":{{"photo":{photo},"dyslexia":false,"at":[{x},{y}]}}}}"#
        ))
    };
    let shows = |x, y| {
        wait_for("photo on the screen", || {
            (*sway.screen(&[]).get_pixel(x, y) == blue).then_some(())
        });
    };
    let mut first = lay(320, 200);
    shows(320, 200);
    assert!(lay(120, 100).wait().unwrap().success());
    shows(120, 100);
    let screen = sway.screen(&[]);
    assert!(screen.get_pixel(320, 200) == ground.get_pixel(320, 200));
    let mut gone = ask(format!(r#"{{"take_away":["{path}"]}}"#));
    assert!(gone.wait().unwrap().success());
    assert!(first.wait().unwrap().success(), "it was the last one");
    assert!(sway.screen(&[]) == ground);

    let unknown = sway.photogenic(&["window", "--copy"]);
    assert_eq!(unknown.status.code(), Some(1), "{unknown:?}");
}
