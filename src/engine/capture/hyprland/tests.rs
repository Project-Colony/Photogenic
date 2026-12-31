use super::*;
use crate::engine::geometry::Frame;
use crate::preferences::tests::Folder;
use image::RgbaImage;
use serde_json::json;
use std::os::unix::net::UnixListener;

/// Two screens side by side, with the fields that Hyprland 0.57.2 sends.
fn monitors(special: &str) -> Value {
    json!([
        {"id": 0, "name": "DP-1", "width": 2560, "height": 1440, "x": 0, "y": 0,
         "activeWorkspace": {"address": "55a", "id": 1, "type": "regular", "name": "1"},
         "specialWorkspace": {"address": "", "type": "", "name": special},
         "scale": 1.0, "transform": 0, "focused": false},
        {"id": 1, "name": "DP-2", "width": 2560, "height": 1440, "x": 2560, "y": 0,
         "activeWorkspace": {"address": "55b", "id": 4, "type": "regular", "name": "4"},
         "specialWorkspace": {"address": "", "type": "", "name": ""},
         "scale": 1.0, "transform": 0, "focused": true}
    ])
}

/// A window of 100 points, `x` from the left, with what `more` changes.
fn window(x: i32, workspace: &str, more: Value) -> Value {
    let mut window = json!({
        "address": "0x55aa", "mapped": true, "hidden": false, "visible": true,
        "acceptsInput": true, "at": [x, 0], "size": [100, 100],
        "workspace": {"address": "55a", "type": "regular", "name": workspace},
        "floating": false, "monitor": 0, "class": "kitty", "title": "a \"title\"",
        "pinned": false, "fullscreen": 0, "fullscreenClient": 0,
        "allowedOverFullscreen": false, "grouped": [], "focusHistoryID": 3,
        "stableId": "18000001"
    });
    for (key, value) in more.as_object().unwrap() {
        window[key] = value.clone();
    }
    window
}

fn desktop(special: &str, windows: Vec<Value>) -> Desktop {
    Desktop {
        monitors: readable(&monitors(special).to_string()).unwrap(),
        windows: readable(&Value::from(windows).to_string()).unwrap(),
    }
}

fn shot(name: &str, x: i32) -> Shot {
    Shot {
        name: name.to_string(),
        picture: RgbaImage::new(2560, 1440),
        x,
        y: 0,
        width: 2560,
        height: 1440,
        is_turned: false,
    }
}

fn frames(windows: &[Shown]) -> Vec<Frame> {
    windows.iter().map(|window| window.frame).collect()
}

/// The left edge of each window on the first screen, from the highest.
fn lefts(desktop: &Desktop) -> Vec<u32> {
    let (windows, _) = desktop.windows_on(&shot("DP-1", 0));
    windows.iter().map(|window| window.frame.x).collect()
}

#[test]
fn only_the_windows_that_can_be_seen_are_there_the_highest_first() {
    let desktop = desktop(
        "",
        vec![
            window(10, "1", json!({"floating": true})),
            window(20, "1", json!({"floating": true, "focusHistoryID": 0})),
            window(30, "1", json!({})),
            window(40, "2", json!({})),
            window(50, "special:notes", json!({})),
            window(60, "1", json!({"hidden": true})),
            window(70, "1", json!({"mapped": false})),
            window(80, "1", json!({"visible": false})),
            window(90, "2", json!({"pinned": true, "floating": true})),
        ],
    );
    assert_eq!(lefts(&desktop), [90, 20, 10, 30]);
    let (windows, active) = desktop.windows_on(&shot("DP-1", 0));
    assert_eq!(active, Some(1));
    let kitty = Shown {
        frame: Frame::new(20, 0, 100, 100),
        program: "kitty".to_string(),
        address: "0x55aa".to_string(),
        identifier: "18000001".to_string(),
    };
    assert_eq!(windows[1], kitty);
}

#[test]
fn a_full_screen_window_hides_the_others() {
    let full = json!({"at": [0, 0], "size": [2560, 1440], "fullscreen": 2});
    let windows = vec![
        window(10, "1", json!({"floating": true})),
        window(0, "1", full),
        window(20, "1", json!({"pinned": true})),
        window(
            30,
            "1",
            json!({"allowedOverFullscreen": true, "floating": true}),
        ),
    ];
    let game = desktop("", windows.clone());
    assert_eq!(lefts(&game), [30, 0]);
    assert!(game.has_full_screen(&shot("DP-1", 0)));
    assert!(!game.has_full_screen(&shot("DP-2", 2560)));

    let mut with_special = windows;
    with_special.push(window(40, "special:notes", json!({})));
    assert_eq!(
        lefts(&desktop("special:notes", with_special)),
        [40, 30, 0],
        "the special workspace is above everything"
    );
}

#[test]
fn each_screen_has_its_windows_and_one_can_be_on_both() {
    let desktop = desktop(
        "",
        vec![
            window(10, "1", json!({})),
            window(2570, "4", json!({"focusHistoryID": 0})),
            window(2500, "1", json!({"floating": true})),
        ],
    );
    assert_eq!(desktop.focused_screen(), Some("DP-2"));
    assert_eq!(lefts(&desktop), [2500, 10]);
    let (windows, active) = desktop.windows_on(&shot("DP-2", 2560));
    assert_eq!(
        frames(&windows),
        [Frame::new(0, 0, 40, 100), Frame::new(10, 0, 100, 100)]
    );
    assert_eq!(active, Some(1));
    assert_eq!(desktop.windows_on(&shot("DP-3", 0)).0.len(), 2);
}

/// Another version of Hyprland can drop a field or change its type.
#[test]
fn a_window_that_cannot_be_read_does_not_lose_the_others() {
    let old = json!({"at": [5, 0], "size": [50, 50], "fullscreen": false,
                     "workspace": {"id": 1, "name": "1"}});
    let odd = window(10, "1", json!({"at": "somewhere"}));
    let desktop = desktop("", vec![json!(null), odd, old, window(20, "1", json!({}))]);
    assert_eq!(lefts(&desktop), [20, 5]);

    assert!(readable::<Window>("unknown request").is_err());
    assert!(readable::<Window>("").is_err());
    assert!(readable::<Window>("[]").unwrap().is_empty());
}

#[test]
fn the_socket_is_asked_for_the_screens_then_the_windows() {
    let folder = Folder::new("hyprland");
    let path = folder.0.join("socket");
    let listener = UnixListener::bind(&path).unwrap();
    let server = std::thread::spawn(move || {
        let answers = [
            ("j/monitors", monitors("")),
            ("j/clients", Value::from(vec![window(10, "1", json!({}))])),
        ];
        for (question, answer) in answers {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = [0; 64];
            let length = stream.read(&mut request).unwrap();
            assert_eq!(&request[..length], question.as_bytes());
            stream.write_all(answer.to_string().as_bytes()).unwrap();
        }
        // Accepts and never answers.
        listener.accept().unwrap()
    });
    assert_eq!(lefts(&ask(&path).unwrap()), [10]);

    let start = std::time::Instant::now();
    assert!(ask(&path).is_err());
    assert!(start.elapsed() < LIMIT * 3, "a silent Hyprland is given up");
    server.join().unwrap();
    assert!(ask(&folder.0.join("missing")).is_err());
}

/// The answers of Hyprland 0.57.2, and what an older one says to a question it
/// does not know.
#[test]
fn an_option_or_a_rule_is_on_only_when_hyprland_says_so() {
    for (answer, is_on) in [
        (
            r#"{"option": "ecosystem:enforce_permissions", "bool": true, "set": true }"#,
            true,
        ),
        (
            r#"{"option": "ecosystem:enforce_permissions", "bool": false, "set": true }"#,
            false,
        ),
        (
            r#"{"option": "ecosystem:enforce_permissions", "int": 1, "set": true }"#,
            true,
        ),
        (r#"{"no_screen_share": true}"#, true),
        (r#"{"no_screen_share": false}"#, false),
        ("no such option", false),
        ("window not found", false),
        ("", false),
    ] {
        assert_eq!(says_yes(answer), is_on, "{answer}");
    }
}
