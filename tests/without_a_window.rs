//! The real program on a fake desktop: `--copy`, and the copy that stays.
#![cfg(target_os = "linux")]

mod fake_desktop;

use fake_desktop::{Clipboard, DISPLAY, FakeDesktop, FakeScreen};
use image::{Rgba, RgbaImage};
use std::fs;
use std::io::{Read, Write};
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::thread;
use std::time::{Duration, Instant};
use wayland_server::protocol::wl_output::Transform;

/// A folder for one test, removed when it ends.
struct Folder(PathBuf);

impl Folder {
    fn new(test: &str) -> Self {
        let path = std::env::temp_dir().join(format!("pg-{test}-{}", std::process::id()));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    /// The files that the program saved, in order.
    fn saved(&self) -> Vec<PathBuf> {
        let mut files: Vec<_> = fs::read_dir(self.0.join("Pictures/Photogenic"))
            .map(|entries| entries.map(|entry| entry.unwrap().path()).collect())
            .unwrap_or_default();
        files.sort();
        files
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Runs the program with nothing of the desktop of the user.
fn photogenic(folder: &Folder, runtime: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_photogenic"))
        .args(args)
        .env_clear()
        .env("HOME", &folder.0)
        .env("XDG_RUNTIME_DIR", runtime)
        .env("WAYLAND_DISPLAY", DISPLAY)
        .env("HYPRLAND_INSTANCE_SIGNATURE", "test")
        .env("LANG", "en_US.UTF-8")
        .output()
        .unwrap()
}

fn picture(width: u32, height: u32) -> RgbaImage {
    RgbaImage::from_fn(width, height, |x, y| {
        Rgba([(x * 7) as u8, (y * 5) as u8, (x ^ y) as u8, 255])
    })
}

fn screen(name: &'static str, x: i32, frame: RgbaImage) -> FakeScreen {
    FakeScreen {
        name,
        transform: Transform::Normal,
        x,
        y: 0,
        width: frame.width() as i32,
        height: frame.height() as i32,
        frame,
        is_stuck: false,
    }
}

fn stuck(name: &'static str, x: i32) -> FakeScreen {
    FakeScreen {
        is_stuck: true,
        ..screen(name, x, picture(64, 64))
    }
}

/// Answers as Hyprland would, for as long as the test lasts.
fn hyprland(runtime: &Path) {
    let folder = runtime.join("hypr").join("test");
    fs::create_dir_all(&folder).unwrap();
    let listener = UnixListener::bind(folder.join(".socket.sock")).unwrap();
    thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut request = [0; 32];
            let length = stream.read(&mut request).unwrap();
            let answer = match &request[..length] {
                b"j/monitors" => {
                    r#"[{"name": "DP-1", "focused": false, "activeWorkspace": {"name": "1"}},
                        {"name": "DP-2", "focused": true, "activeWorkspace": {"name": "2"}}]"#
                }
                b"j/clients" => {
                    r#"[{"at": [310, 20], "size": [100, 50], "workspace": {"name": "2"},
                         "focusHistoryID": 0}]"#
                }
                _ => "unknown request",
            };
            stream.write_all(answer.as_bytes()).unwrap();
        }
    });
}

#[test]
fn a_screen_is_copied_and_saved_and_the_copy_outlives_the_program() {
    let folder = Folder::new("screen");
    let shown = picture(320, 200);
    let desktop = FakeDesktop::start(
        &folder.0,
        vec![screen("DP-1", 0, shown.clone())],
        Clipboard::Empty,
    );

    let done = photogenic(&folder, &desktop.runtime, &["screen", "--copy"]);
    assert!(done.status.success(), "{done:?}");
    assert!(done.stdout.is_empty(), "{done:?}");

    let files = folder.saved();
    assert_eq!(files.len(), 1);
    assert!(image::open(&files[0]).unwrap().into_rgba8() == shown);

    // The program has ended. Its copy is there, and more than once.
    let file = fs::read(&files[0]).unwrap();
    for _ in 0..2 {
        assert!(desktop.pasted("image/png").as_ref() == Some(&file));
    }

    // A second capture replaces the copy and leaves the first file alone.
    let again = photogenic(&folder, &desktop.runtime, &["screen", "--copy"]);
    assert!(again.status.success());
    assert_eq!(folder.saved().len(), 2);
    assert!(desktop.pasted("image/png").is_some());
}

/// The process that keeps the copy must not stay once it is of no use.
#[test]
fn the_keeper_ends_when_something_else_is_copied() {
    let folder = Folder::new("keeper");
    let desktop = FakeDesktop::start(
        &folder.0,
        vec![screen("DP-1", 0, picture(64, 64))],
        Clipboard::Empty,
    );
    photogenic(&folder, &desktop.runtime, &["screen", "--copy"]);
    assert_eq!(keepers(&folder), 1);

    desktop.replace_clipboard();
    let start = Instant::now();
    while keepers(&folder) > 0 {
        assert!(start.elapsed() < Duration::from_secs(5), "still running");
        thread::sleep(Duration::from_millis(10));
    }
}

/// The processes of this test that keep a copy, known by their home folder.
fn keepers(folder: &Folder) -> usize {
    let home = format!("HOME={}\0", folder.0.display());
    fs::read_dir("/proc")
        .unwrap()
        .filter_map(|entry| fs::read(entry.ok()?.path().join("environ")).ok())
        .filter(|variables| String::from_utf8_lossy(variables).contains(&home))
        .count()
}

#[test]
fn the_window_in_use_is_cut_out_of_the_screen_in_use() {
    let folder = Folder::new("window");
    let second = picture(400, 300);
    let desktop = FakeDesktop::start(
        &folder.0,
        vec![
            screen("DP-1", 0, RgbaImage::new(300, 300)),
            screen("DP-2", 300, second.clone()),
        ],
        Clipboard::Empty,
    );

    let refused = photogenic(&folder, &desktop.runtime, &["window", "--copy"]);
    assert_eq!(refused.status.code(), Some(1));
    let reason = String::from_utf8(refused.stderr).unwrap();
    assert!(
        reason.contains("does not say where its windows are"),
        "{reason}"
    );
    assert!(folder.saved().is_empty());

    hyprland(&desktop.runtime);
    let done = photogenic(&folder, &desktop.runtime, &["window", "--copy"]);
    assert!(done.status.success(), "{done:?}");
    let expected = image::imageops::crop_imm(&second, 10, 20, 100, 50).to_image();
    assert!(image::open(&folder.saved()[0]).unwrap().into_rgba8() == expected);
}

/// Hyprland turns the frame of a rotated screen itself, other compositors do
/// not, and none says which.
#[test]
fn a_rotated_screen_is_upright_on_every_desktop() {
    let upright = picture(100, 160);
    let mut as_the_panel_shows_it = image::DynamicImage::from(upright.clone());
    as_the_panel_shows_it.apply_orientation(image::metadata::Orientation::Rotate270);

    for frame in [upright.clone(), as_the_panel_shows_it.into_rgba8()] {
        let folder = Folder::new("rotated");
        let rotated = FakeScreen {
            transform: Transform::_90,
            width: 100,
            height: 160,
            ..screen("DP-1", 0, frame)
        };
        let desktop = FakeDesktop::start(&folder.0, vec![rotated], Clipboard::Empty);
        let done = photogenic(&folder, &desktop.runtime, &["screen", "--copy"]);
        assert!(done.status.success(), "{done:?}");
        assert!(image::open(&folder.saved()[0]).unwrap().into_rgba8() == upright);
    }
}

#[test]
fn a_desktop_that_never_answers_is_given_up() {
    let folder = Folder::new("stuck");
    let desktop = FakeDesktop::start(&folder.0, vec![stuck("DP-1", 0)], Clipboard::Empty);
    let start = Instant::now();
    let failed = photogenic(&folder, &desktop.runtime, &["screen", "--copy"]);
    assert_eq!(failed.status.code(), Some(1));
    assert!(start.elapsed() < Duration::from_secs(10));
    let reason = String::from_utf8(failed.stderr).unwrap();
    assert!(reason.contains("in time"), "{reason}");
}

/// A monitor that sleeps gives no picture. The one in use does, and it is the
/// one that is wanted.
#[test]
fn a_screen_that_never_answers_does_not_take_the_others_away() {
    let folder = Folder::new("asleep");
    let shown = picture(420, 300);
    let desktop = FakeDesktop::start(
        &folder.0,
        vec![stuck("DP-1", 0), screen("DP-2", 300, shown.clone())],
        Clipboard::Empty,
    );
    // Without knowing which screen is in use, then knowing it.
    for count in 1..=2 {
        let start = Instant::now();
        let done = photogenic(&folder, &desktop.runtime, &["screen", "--copy"]);
        assert!(done.status.success(), "{done:?}");
        assert!(start.elapsed() < Duration::from_secs(2), "it waited");
        let files = folder.saved();
        assert_eq!(files.len(), count);
        assert!(image::open(&files[count - 1]).unwrap().into_rgba8() == shown);
        if count == 1 {
            hyprland(&desktop.runtime);
        }
    }
}

/// The other way round: a picture of another screen than the one in use would
/// be a surprise.
#[test]
fn the_screen_in_use_that_does_not_answer_is_an_error() {
    let folder = Folder::new("in-use");
    let desktop = FakeDesktop::start(
        &folder.0,
        vec![screen("DP-1", 0, picture(64, 64)), stuck("DP-2", 300)],
        Clipboard::Empty,
    );
    hyprland(&desktop.runtime);
    let failed = photogenic(&folder, &desktop.runtime, &["screen", "--copy"]);
    assert_eq!(failed.status.code(), Some(1));
    assert!(folder.saved().is_empty());
}

#[test]
fn without_a_desktop_the_reason_is_given() {
    let folder = Folder::new("none");
    let failed = photogenic(&folder, &folder.0, &["screen", "--copy"]);
    assert_eq!(failed.status.code(), Some(1));
    let reason = String::from_utf8(failed.stderr).unwrap();
    assert!(reason.contains("no Wayland desktop"), "{reason}");
}
