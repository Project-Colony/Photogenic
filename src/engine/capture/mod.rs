//! Pictures of the screens, taken before Photogenic shows anything.

#[cfg(target_os = "linux")]
mod focus;
#[cfg(target_os = "linux")]
mod hyprland;
#[cfg(target_os = "linux")]
mod wayland;

use super::geometry::Frame;
use crate::i18n::t;
use image::RgbaImage;
use std::sync::Arc;

/// One monitor, as it was when the capture was asked for.
#[derive(Debug, Clone)]
pub struct Screen {
    /// The name of the connector, "DP-1".
    pub name: String,
    pub picture: Arc<RgbaImage>,
    /// Physical pixels in one point.
    pub scale: f32,
    /// The visible windows, from the highest to the lowest.
    pub windows: Vec<Frame>,
    /// The window that has the keyboard, when it is on this screen.
    pub active_window: Option<Frame>,
}

/// What a desktop answered about its windows.
#[derive(Debug, Clone, Default)]
pub struct Capture {
    /// The one that has the keyboard comes first.
    pub screens: Vec<Screen>,
    /// Whether the desktop says where its windows are. Without it, a click on
    /// a window cannot choose it.
    pub knows_windows: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CaptureError {
    /// Windows and macOS, for now.
    #[cfg(not(target_os = "linux"))]
    NotOnThisSystem,
    /// X11, or no desktop at all.
    NoWayland,
    /// GNOME and KDE do not give their screen to a program this way.
    NotOnThisDesktop,
    /// The desktop did not answer in time.
    TimedOut,
    /// The desktop refused, with its reason.
    Refused(String),
}

impl CaptureError {
    pub fn message(&self) -> String {
        match self {
            #[cfg(not(target_os = "linux"))]
            Self::NotOnThisSystem => t("capture_not_on_this_system").to_string(),
            Self::NoWayland => t("capture_no_wayland").to_string(),
            Self::NotOnThisDesktop => t("capture_not_on_this_desktop").to_string(),
            Self::TimedOut => t("capture_timed_out").to_string(),
            Self::Refused(reason) => {
                tracing::warn!("no capture: {reason}");
                t("capture_refused").to_string()
            }
        }
    }
}

/// Takes a picture of every screen, with the mouse pointer or without. Waits
/// a few seconds at most. A screen that gives nothing is left out, unless it
/// is the one in use.
#[cfg(target_os = "linux")]
pub fn take(with_pointer: bool) -> Result<Capture, CaptureError> {
    // Before the capture, while the windows are where the picture will show
    // them.
    let desktop = hyprland::desktop();
    let focused = match &desktop {
        Some(desktop) => desktop.focused_screen().map(str::to_string),
        None => focus::screen(),
    };
    let mut shots = wayland::take(with_pointer, focused.as_deref())?;
    if let Some(focused) = focused {
        shots.sort_by_key(|shot| shot.name != focused);
    }
    let screens = shots
        .into_iter()
        .map(|shot| {
            let (windows, active_window) = desktop
                .as_ref()
                .map(|desktop| desktop.windows_on(&shot))
                .unwrap_or_default();
            Screen {
                scale: shot.scale(),
                name: shot.name,
                picture: Arc::new(shot.picture),
                windows,
                active_window,
            }
        })
        .collect();
    Ok(Capture {
        screens,
        knows_windows: desktop.is_some(),
    })
}

/// Why no capture can work here, known without making one. `None` when there
/// is hope.
#[cfg(target_os = "linux")]
pub fn why_not() -> Option<CaptureError> {
    wayland::why_not()
}

#[cfg(not(target_os = "linux"))]
pub fn take(_with_pointer: bool) -> Result<Capture, CaptureError> {
    Err(CaptureError::NotOnThisSystem)
}

#[cfg(not(target_os = "linux"))]
pub fn why_not() -> Option<CaptureError> {
    Some(CaptureError::NotOnThisSystem)
}
