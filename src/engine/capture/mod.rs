//! Pictures of the screens, taken before Photogenic shows anything.

#[cfg(target_os = "linux")]
mod focus;
#[cfg(target_os = "linux")]
mod hyprland;
#[cfg(target_os = "linux")]
mod wayland;

use super::geometry::Frame;
use crate::i18n::t;
#[cfg(target_os = "linux")]
use crate::trace;
use iced::Rectangle;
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
    /// Where it is on the desktop, in points.
    pub place: Rectangle,
    /// The visible windows, from the highest to the lowest.
    pub windows: Vec<Window>,
    /// The one of `windows` that has the keyboard, when it is on this screen.
    pub active: Option<usize>,
    /// A window has the whole screen, a game for one.
    pub is_taken: bool,
    /// It is turned, on its side for one.
    pub is_turned: bool,
}

/// A window that a screen shows.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Window {
    /// The part of the picture of the screen where it is.
    pub frame: Frame,
    /// The name its program gives itself, "firefox". Its title is never read:
    /// it can hold anything.
    pub program: String,
    /// How the desktop calls it, to ask for its picture alone.
    pub address: String,
    pub identifier: String,
}

/// What was on every screen.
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
    /// No window has the keyboard on the screen in use.
    NoActiveWindow,
    /// The desktop does not say where its windows are.
    UnknownWindows,
    /// The window asks not to be captured (`no_screen_share` on Hyprland).
    Protected,
    /// The window was closed in the meantime.
    WindowGone,
    /// This desktop does not give the picture of a window alone.
    NoWindowAlone,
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
            Self::NoActiveWindow => t("choice_no_window").to_string(),
            Self::UnknownWindows => t("choice_unknown_windows").to_string(),
            Self::Protected => t("capture_protected").to_string(),
            Self::WindowGone => t("capture_window_gone").to_string(),
            Self::NoWindowAlone => t("capture_no_window_alone").to_string(),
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
    trace::mark("the desktop has said where its windows are");
    let limit = wayland::limit(desktop.is_some() && hyprland::asks_before_a_capture());
    let mut shots = wayland::take(with_pointer, focused.as_deref(), limit)?;
    if let Some(focused) = focused {
        shots.sort_by_key(|shot| shot.name != focused);
    }
    let screens = shots
        .into_iter()
        .map(|shot| {
            let (windows, active) = desktop
                .as_ref()
                .map(|desktop| desktop.windows_on(&shot))
                .unwrap_or_default();
            let mut screens = desktop.iter();
            let is_taken = screens.any(|desktop| desktop.has_full_screen(&shot));
            Screen {
                scale: shot.scale(),
                place: shot.place(),
                name: shot.name,
                picture: Arc::new(shot.picture),
                windows,
                active,
                is_taken,
                is_turned: shot.is_turned,
            }
        })
        .collect();
    Ok(Capture {
        screens,
        knows_windows: desktop.is_some(),
    })
}

/// The name of every screen and where it is on the desktop, in points. The one in
/// use comes first.
#[cfg(target_os = "linux")]
pub fn screens() -> Vec<(String, Rectangle)> {
    let mut screens = wayland::screens();
    let desktop = hyprland::desktop();
    let focused = match &desktop {
        Some(desktop) => desktop.focused_screen().map(str::to_string),
        None => focus::screen(),
    };
    if let Some(focused) = focused {
        screens.sort_by_key(|(name, _)| *name != focused);
    }
    screens
}

/// The picture of one window without what covers it, as it is now and not when
/// the screens were captured. What can be seen through it stays transparent.
#[cfg(target_os = "linux")]
pub fn window_alone(window: &Window, with_pointer: bool) -> Result<RgbaImage, CaptureError> {
    if hyprland::is_protected(&window.address) {
        return Err(CaptureError::Protected);
    }
    let limit = wayland::limit(hyprland::asks_before_a_capture());
    wayland::window_alone(&window.identifier, with_pointer, limit)
}

/// Why no capture can work here, known without making one. `None` when there
/// is hope.
#[cfg(target_os = "linux")]
pub fn why_not() -> Option<CaptureError> {
    wayland::why_not()
}

/// The same part of a screen again and again.
#[cfg(target_os = "linux")]
pub use wayland::Live;

#[cfg(not(target_os = "linux"))]
pub struct Live;

#[cfg(not(target_os = "linux"))]
impl Live {
    pub fn of(_screen: &str, _frame: Frame) -> Self {
        Self
    }

    pub fn next(&mut self) -> Result<RgbaImage, CaptureError> {
        Err(CaptureError::NotOnThisSystem)
    }
}

#[cfg(not(target_os = "linux"))]
pub fn take(_with_pointer: bool) -> Result<Capture, CaptureError> {
    Err(CaptureError::NotOnThisSystem)
}

#[cfg(not(target_os = "linux"))]
pub fn window_alone(_window: &Window, _with_pointer: bool) -> Result<RgbaImage, CaptureError> {
    Err(CaptureError::NotOnThisSystem)
}

#[cfg(not(target_os = "linux"))]
pub fn why_not() -> Option<CaptureError> {
    Some(CaptureError::NotOnThisSystem)
}
