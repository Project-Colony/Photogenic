//! Where the windows are, asked from Hyprland through its socket.
//!
//! What it sends changes from one version to the next. A window that cannot be
//! read is left out, and without any answer the region and the screen can
//! still be chosen.

use super::wayland::Shot;
use crate::engine::geometry::Frame;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::cmp::Reverse;
use std::io::{self, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::Duration;

const LIMIT: Duration = Duration::from_millis(500);

#[derive(Debug, Deserialize)]
struct Monitor {
    name: String,
    #[serde(default)]
    focused: bool,
    #[serde(rename = "activeWorkspace")]
    active: Workspace,
    /// Without a name when none is shown.
    #[serde(rename = "specialWorkspace", default)]
    special: Workspace,
}

#[derive(Debug, Default, PartialEq, Deserialize)]
struct Workspace {
    #[serde(default)]
    name: String,
}

#[derive(Debug, Deserialize)]
struct Window {
    at: [i32; 2],
    size: [i32; 2],
    workspace: Workspace,
    #[serde(default = "yes")]
    mapped: bool,
    /// A closed tab of a group.
    #[serde(default)]
    hidden: bool,
    /// Since 0.57: false for a window that is fully transparent.
    #[serde(default = "yes")]
    visible: bool,
    #[serde(default)]
    floating: bool,
    #[serde(default)]
    pinned: bool,
    #[serde(default)]
    fullscreen: Value,
    #[serde(rename = "allowedOverFullscreen", default)]
    over_fullscreen: bool,
    #[serde(rename = "focusHistoryID", default)]
    focus_age: Option<i64>,
}

fn yes() -> bool {
    true
}

impl Window {
    fn is_fullscreen(&self) -> bool {
        // A number since 0.42, true or false before.
        match &self.fullscreen {
            Value::Bool(fullscreen) => *fullscreen,
            Value::Number(mode) => mode.as_i64() != Some(0),
            _ => false,
        }
    }

    /// From the lowest to the highest. Hyprland lists the windows of one layer
    /// in their drawing order.
    fn layer(&self) -> u8 {
        match () {
            () if self.over_fullscreen => 4,
            () if self.is_fullscreen() => 3,
            () if self.pinned => 2,
            () if self.floating => 1,
            () => 0,
        }
    }
}

#[derive(Debug)]
pub struct Desktop {
    monitors: Vec<Monitor>,
    windows: Vec<Window>,
}

/// `None` outside Hyprland, or when it does not answer.
pub fn desktop() -> Option<Desktop> {
    let runtime = PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?);
    let instance = std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE")?;
    let socket = runtime.join("hypr").join(instance).join(".socket.sock");
    match ask(&socket) {
        Ok(desktop) => Some(desktop),
        Err(error) => {
            tracing::warn!("Hyprland does not say where the windows are: {error}");
            None
        }
    }
}

fn ask(socket: &Path) -> io::Result<Desktop> {
    Ok(Desktop {
        monitors: readable(&request(socket, "j/monitors")?)?,
        windows: readable(&request(socket, "j/clients")?)?,
    })
}

fn request(socket: &Path, command: &str) -> io::Result<String> {
    let mut stream = UnixStream::connect(socket)?;
    stream.set_read_timeout(Some(LIMIT))?;
    stream.set_write_timeout(Some(LIMIT))?;
    stream.write_all(command.as_bytes())?;
    let mut answer = String::new();
    stream.read_to_string(&mut answer)?;
    Ok(answer)
}

/// The items that can be read. One that cannot does not lose the others.
fn readable<T: DeserializeOwned>(json: &str) -> io::Result<Vec<T>> {
    let items: Vec<Value> = serde_json::from_str(json)?;
    Ok(items
        .into_iter()
        .filter_map(|item| serde_json::from_value(item).ok())
        .collect())
}

impl Desktop {
    pub fn focused_screen(&self) -> Option<&str> {
        self.monitors
            .iter()
            .find(|monitor| monitor.focused)
            .map(|monitor| monitor.name.as_str())
    }

    fn is_special(&self, window: &Window) -> bool {
        self.monitors
            .iter()
            .any(|monitor| !monitor.special.name.is_empty() && window.workspace == monitor.special)
    }

    fn is_shown(&self, window: &Window) -> bool {
        let is_open = window.mapped && !window.hidden && window.visible;
        let is_here = window.pinned
            || self.is_special(window)
            || self
                .monitors
                .iter()
                .any(|monitor| window.workspace == monitor.active);
        is_open && is_here
    }

    /// The windows that `shot` shows, from the highest to the lowest, and the
    /// one that has the keyboard. A floating window can be on two screens.
    pub fn windows_on(&self, shot: &Shot) -> (Vec<Frame>, Option<Frame>) {
        let mut shown: Vec<_> = self
            .windows
            .iter()
            .rev()
            .filter(|window| self.is_shown(window))
            .map(|window| (window, shot.frame_of(window.at, window.size)))
            .filter(|(_, frame)| !frame.is_empty())
            .collect();
        // Stable: inside a layer, the order of Hyprland stays.
        shown.sort_by_key(|(window, _)| Reverse((self.is_special(window), window.layer())));

        // Nothing under a full-screen window can be seen.
        if let Some(cover) = shown.iter().position(|(window, _)| window.is_fullscreen()) {
            shown.truncate(cover + 1);
        }
        let active = shown
            .iter()
            .find(|(window, _)| window.focus_age == Some(0))
            .map(|(_, frame)| *frame);
        (shown.into_iter().map(|(_, frame)| frame).collect(), active)
    }
}

#[cfg(test)]
mod tests;
