//! The real program on a fake desktop: `--copy`, and the copy that stays.
#![cfg(target_os = "linux")]

mod fake_desktop;

use fake_desktop::{Clipboard, DISPLAY, Event, FakeDesktop, FakeScreen};
use image::{Rgba, RgbaImage};
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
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
    command(folder, runtime, args).output().unwrap()
}

fn command(folder: &Folder, runtime: &Path, args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_photogenic"));
    command
        .args(args)
        .env_clear()
        .env("HOME", &folder.0)
        .env("XDG_RUNTIME_DIR", runtime)
        .env("WAYLAND_DISPLAY", DISPLAY)
        .env("HYPRLAND_INSTANCE_SIGNATURE", "test")
        .env("LANG", "en_US.UTF-8");
    command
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
                         "focusHistoryID": 0, "class": "kitty", "title": "a secret"}]"#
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

/// Asks for photos on the screen, and reads the answer.
fn on_the_screen(folder: &Folder, runtime: &Path, photos: &[PathBuf]) -> (Child, String) {
    let mut shower = command(folder, runtime, &["keep-on-screen"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let photos: Vec<_> = photos
        .iter()
        .map(|photo| format!(r#"{{"path":"{}","caption":"14:07"}}"#, photo.display()))
        .collect();
    let mut input = shower.stdin.take().unwrap();
    writeln!(
        input,
        r#"{{"switch":{{"photos":[{}],"dyslexia":false}}}}"#,
        photos.join(",")
    )
    .unwrap();
    let mut answer = String::new();
    let output = shower.stdout.take().unwrap();
    BufReader::new(output).read_line(&mut answer).unwrap();
    (shower, answer.trim().trim_matches('"').to_string())
}

/// One process shows them all, and ends with the last one.
#[test]
fn photos_stay_on_the_screen_until_they_are_asked_for_again() {
    let folder = Folder::new("on-screen");
    let desktop = FakeDesktop::start(
        &folder.0,
        vec![screen("DP-1", 0, picture(800, 600))],
        Clipboard::Empty,
    );
    let photo = |name: String, width, height| {
        let path = folder.0.join(name);
        picture(width, height).save(&path).unwrap();
        path
    };
    let many: Vec<_> = (0..9)
        .map(|rank| photo(format!("{rank}.png"), 200 + rank, 100))
        .collect();
    let ask = |photos: &[PathBuf]| on_the_screen(&folder, &desktop.runtime, photos);
    let count = |event: fn(&Event) -> bool| {
        let state = desktop.state.lock().unwrap();
        state.events.iter().filter(|seen| event(seen)).count()
    };
    let waits = |what: &str, is_true: &dyn Fn() -> bool| {
        let start = Instant::now();
        while !is_true() {
            assert!(start.elapsed() < Duration::from_secs(10), "{what}");
            thread::sleep(Duration::from_millis(10));
        }
    };
    let is_lifted = |event: &Event| *event == Event::Lifted;

    // A whole folder by mistake: nothing is shown, and nobody stays.
    let (mut none, answer) = ask(&many);
    assert_eq!(answer, "Full");
    assert!(none.wait().unwrap().success());

    let (mut first, answer) = ask(&many[..1]);
    assert_eq!(answer, "Shown");
    // The picture, its frame of 1.2 times 9 points, and the space around.
    let framed = Event::Laid(200 + 2 * 21, 100 + 2 * 10 + 11 + 35);
    waits("the photo", &|| {
        desktop.state.lock().unwrap().events.contains(&framed)
    });
    // One of these is there already: the others come beside it.
    let (mut second, answer) = ask(&many[..5]);
    assert_eq!(answer, "Shown");
    assert!(second.wait().unwrap().success(), "the first one shows them");
    assert!(first.try_wait().unwrap().is_none());
    assert_eq!(count(is_lifted), 0);
    assert_eq!(ask(&many[4..]).1, "Full");

    // The missing one is said, and the other one is there.
    let missing = folder.0.join("missing.png");
    assert_eq!(ask(&[missing, many[5].clone()]).1, "Unreadable");
    // All of these are there.
    assert_eq!(ask(&many[1..6]).1, "TakenAway");
    waits("five photos away", &|| count(is_lifted) == 5);
    assert!(first.try_wait().unwrap().is_none());
    assert_eq!(ask(&many[..1]).1, "TakenAway");
    assert!(first.wait().unwrap().success());

    // Another one starts again, and one without a desktop says so.
    let (mut third, answer) = ask(&many[..1]);
    assert_eq!(answer, "Shown");
    third.kill().unwrap();
    third.wait().unwrap();
    let nowhere = folder.0.join("nowhere");
    fs::create_dir(&nowhere).unwrap();
    let (mut none, answer) = on_the_screen(&folder, &nowhere, &many[..1]);
    assert_eq!(answer, "NotHere");
    assert!(none.wait().unwrap().success());
}

/// The process stays for hours: it keeps what it shows, and not the whole files.
#[test]
fn large_photos_on_the_screen_do_not_stay_in_memory() {
    let folder = Folder::new("on-screen-large");
    let desktop = FakeDesktop::start(
        &folder.0,
        vec![screen("DP-1", 0, picture(1920, 1080))],
        Clipboard::Empty,
    );
    let large = picture(3840, 2160);
    let photos: Vec<_> = (0..8)
        .map(|rank| folder.0.join(format!("{rank}.png")))
        .collect();
    large.save(&photos[0]).unwrap();
    for photo in &photos[1..] {
        fs::copy(&photos[0], photo).unwrap();
    }
    let (mut wall, answer) = on_the_screen(&folder, &desktop.runtime, &photos);
    assert_eq!(answer, "Shown");
    thread::sleep(Duration::from_millis(500));
    let status = fs::read_to_string(format!("/proc/{}/status", wall.id())).unwrap();
    let line = status.lines().find(|line| line.starts_with("VmRSS"));
    let kilobytes = line.and_then(|line| line.split_whitespace().nth(1));
    let megabytes = kilobytes.unwrap().parse::<u64>().unwrap() / 1024;
    // The eight files take 253 MB once they are read.
    assert!(megabytes < 200, "{megabytes} MB");
    println!("eight photos on the screen take {megabytes} MB");
    wall.kill().unwrap();
    wall.wait().unwrap();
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

/// The window cannot open either. More than once: the program ends here while the
/// driver of the graphics card is still being loaded.
#[test]
fn without_a_desktop_a_window_says_why_and_the_program_ends_well() {
    let folder = Folder::new("no-window");
    let shown = |args: &[&str], display: &str| {
        let mut command = command(&folder, &folder.0, args);
        let failed = command.env("WAYLAND_DISPLAY", display).output().unwrap();
        let reason = String::from_utf8(failed.stderr).unwrap();
        assert_eq!(failed.status.code(), Some(1), "{args:?} {reason}");
        assert!(reason.contains("There is no desktop here"), "{reason}");
        assert!(!reason.contains("panicked"), "{reason}");
    };
    for _ in 0..8 {
        shown(&["region"], "");
    }
    shown(&[], "");
    shown(&["picture.png"], DISPLAY);
}

/// What a script reads: the picture or the report on standard output, and
/// nothing else there.
#[test]
fn a_script_gets_its_file_its_picture_or_its_report() {
    let folder = Folder::new("script");
    let shown = picture(420, 300);
    let desktop = FakeDesktop::start(
        &folder.0,
        vec![
            screen("DP-1", 0, picture(64, 64)),
            screen("DP-2", 300, shown.clone()),
        ],
        Clipboard::Empty,
    );
    hyprland(&desktop.runtime);
    let run = |args: &[&str]| photogenic(&folder, &desktop.runtime, args);

    let file = folder.0.join("a b.png");
    let name = file.to_str().unwrap();
    let done = run(&["window", "--output", name, "--json"]);
    assert_eq!(done.status.code(), Some(0), "{done:?}");
    let report = String::from_utf8(done.stdout).unwrap();
    assert_eq!(
        report,
        format!(
            "{{\"path\":\"{name}\",\"copied\":false,\"width\":100,\"height\":50,\
             \"monitor\":\"DP-2\",\"program\":\"kitty\"}}\n"
        )
    );
    let expected = image::imageops::crop_imm(&shown, 10, 20, 100, 50).to_image();
    assert!(image::open(&file).unwrap().into_rgba8() == expected);
    assert!(folder.saved().is_empty(), "only where it was asked");
    assert!(desktop.pasted("image/png").is_none(), "nothing is copied");

    // The name is taken now. The file of the script stays as it is.
    let before = fs::read(&file).unwrap();
    let taken = run(&["screen", "--output", name]);
    assert_eq!(taken.status.code(), Some(1));
    assert!(
        String::from_utf8(taken.stderr)
            .unwrap()
            .contains("already exists")
    );
    assert_eq!(fs::read(&file).unwrap(), before);

    // The same place again, without the window there.
    let piped = run(&["again", "--stdout"]);
    assert_eq!(piped.status.code(), Some(0), "{piped:?}");
    assert!(image::load_from_memory(&piped.stdout).unwrap().into_rgba8() == expected);

    let wrong = run(&["again", "--stdout", "--json"]);
    assert_eq!(wrong.status.code(), Some(2));
    assert!(wrong.stdout.is_empty());
}

/// A reader that leaves early is not a failure of the capture, and no reason
/// for the words of a crash.
#[test]
fn a_report_that_nobody_reads_changes_nothing() {
    let folder = Folder::new("unread");
    let desktop = FakeDesktop::start(
        &folder.0,
        vec![screen("DP-1", 0, picture(64, 64))],
        Clipboard::Empty,
    );
    let file = folder.0.join("a.png");
    let capture = ["screen", "--json", "--output", file.to_str().unwrap()];
    for args in [&capture[..], &["--help"], &["--version"]] {
        let (reader, writer) = std::io::pipe().unwrap();
        drop(reader);
        let mut command = command(&folder, &desktop.runtime, args);
        let done = command.stdout(writer).output().unwrap();
        assert_eq!(done.status.code(), Some(0), "{args:?}: {done:?}");
        let said = String::from_utf8_lossy(&done.stderr);
        assert!(!said.contains("panicked"), "{args:?}: {said}");
    }
    assert!(file.is_file());
}

/// Three quick captures are three files, even when the first one waits for a
/// slow disk: here, for a program that does not read its picture.
#[test]
fn a_capture_that_is_being_written_does_not_refuse_the_next_one() {
    let folder = Folder::new("quick");
    // More than a pipe holds.
    let noise = RgbaImage::from_fn(700, 500, |x, y| {
        let mixed = (x * 7919 + y * 104_729).wrapping_mul(2_654_435_761);
        let [red, green, blue, _] = mixed.to_be_bytes();
        Rgba([red, green, blue, 255])
    });
    let desktop = FakeDesktop::start(&folder.0, vec![screen("DP-1", 0, noise)], Clipboard::Empty);
    let mut slow = command(&folder, &desktop.runtime, &["screen", "--stdout"]);
    let mut slow = slow.stdout(std::process::Stdio::piped()).spawn().unwrap();
    let mut first = [0; 8];
    slow.stdout
        .as_mut()
        .unwrap()
        .read_exact(&mut first)
        .unwrap();
    assert!(slow.try_wait().unwrap().is_none(), "it still writes");

    let next = photogenic(&folder, &desktop.runtime, &["screen", "--copy"]);
    assert_eq!(next.status.code(), Some(0), "{next:?}");
    assert_eq!(folder.saved().len(), 1);
    drop(slow.stdout.take());
    assert_eq!(slow.wait().unwrap().code(), Some(1));
}

/// Before anybody draws a region for nothing.
#[test]
fn a_file_in_a_folder_that_does_not_exist_is_refused_at_once() {
    let folder = Folder::new("no-folder");
    let desktop = FakeDesktop::start(
        &folder.0,
        vec![screen("DP-1", 0, picture(64, 64))],
        Clipboard::Empty,
    );
    let file = folder.0.join("captrues/a.png");
    let args = ["region", "--output", file.to_str().unwrap()];
    let refused = photogenic(&folder, &desktop.runtime, &args);
    assert_eq!(refused.status.code(), Some(1));
    let reason = String::from_utf8(refused.stderr).unwrap();
    assert!(reason.contains("folder does not exist"), "{reason}");
    assert!(desktop.state.lock().unwrap().events.is_empty());
}

/// The corners of the countdown are over the desktop. They must have left it
/// before the capture, or they would be in the picture.
#[test]
fn the_countdown_is_gone_before_the_capture() {
    let folder = Folder::new("delay");
    let shown = picture(420, 300);
    let desktop = FakeDesktop::start(
        &folder.0,
        vec![screen("DP-1", 0, shown.clone())],
        Clipboard::Empty,
    );
    let file = folder.0.join("later.png");
    let args = ["screen", "--delay", "1", "--output", file.to_str().unwrap()];
    let start = Instant::now();
    let done = photogenic(&folder, &desktop.runtime, &args);
    assert_eq!(done.status.code(), Some(0), "{done:?}");
    assert!(start.elapsed() >= Duration::from_secs(1));
    assert!(image::open(&file).unwrap().into_rgba8() == shown);
    // The last picture of the surface is a single empty pixel, for a desktop
    // that makes its surfaces fade out.
    let mut events = desktop.state.lock().unwrap().events.clone();
    events.dedup();
    assert_eq!(
        events,
        [
            Event::Laid(420, 300),
            Event::Laid(1, 1),
            Event::Lifted,
            Event::Captured
        ]
    );
}

#[test]
fn the_same_key_stops_the_countdown() {
    let folder = Folder::new("stop");
    let desktop = FakeDesktop::start(
        &folder.0,
        vec![screen("DP-1", 0, picture(420, 300))],
        Clipboard::Empty,
    );
    let args = ["screen", "--delay", "60", "--copy"];
    let mut waiting = command(&folder, &desktop.runtime, &args);
    let mut waiting = waiting.spawn().unwrap();
    let start = Instant::now();
    while desktop.state.lock().unwrap().events.is_empty() {
        assert!(start.elapsed() < Duration::from_secs(5), "no countdown");
        thread::sleep(Duration::from_millis(10));
    }
    let second = photogenic(&folder, &desktop.runtime, &["region"]);
    assert_eq!(second.status.code(), Some(3), "{second:?}");
    assert_eq!(waiting.wait().unwrap().code(), Some(3));
    assert!(start.elapsed() < Duration::from_secs(10));
    let state = desktop.state.lock().unwrap();
    assert!(!state.events.contains(&Event::Captured));
}
