//! English, the canonical strings. A new key starts here, then goes to fr.rs.

pub(super) const STRINGS: &[(&str, &str)] = &[
    // Command line
    (
        "usage",
        "Usage: {bin} [COMMAND | OPTION]\n\n\
         Without a command, {name} opens its window.\n\n\
         Commands:\n\
         \x20 screen --copy  Copy and save the screen in use\n\
         \x20 window --copy  Copy and save the window in use (Hyprland)\n\n\
         Options:\n\
         \x20 -h, --help     Print this help and exit\n\
         \x20 -V, --version  Print the version and exit",
    ),
    ("unknown_argument", "Unknown argument: {arg}"),
    // Sidebar
    ("nav_sections", "Sections"),
    ("nav_home", "Home"),
    (
        "nav_hint",
        "Click {name} to open Preferences, Esc to close it",
    ),
    // Home
    ("home_empty", "Nothing here yet."),
    (
        "home_empty_desc",
        "This version of {name} is an empty base: only Preferences works.",
    ),
    // Preferences, beyond the shared Colony labels
    ("preferences_section_language", "Language"),
    (
        "preferences_language_desc",
        "The language of the interface. A change applies at once.",
    ),
    ("preferences_language", "Interface language"),
    (
        "preferences_language_auto_desc",
        "Automatic follows the language of your system.",
    ),
    ("preferences_language_auto", "Automatic"),
    ("preferences_language_en", "English"),
    ("preferences_language_fr", "Français"),
    (
        "preferences_about_desc",
        "An empty base so far: only Preferences works.",
    ),
    ("preferences_about_version", "Version {version}"),
    ("preferences_about_license", "License: GPL-3.0-or-later"),
    ("preferences_about_source", "Source code: {url}"),
    ("preferences_about_file", "Preferences file: {path}"),
    ("preferences_about_log", "Log file: {path}"),
    (
        "preferences_about_no_folder",
        "none, this system has no folder for it",
    ),
    (
        "preferences_save_failed",
        "Cannot save preferences: {error}",
    ),
    (
        "preferences_load_failed",
        "Cannot read the saved preferences, so the defaults are in use: {error}",
    ),
    // Colours
    ("colour_white", "White"),
    // Opening a picture
    ("open_unreadable", "This picture cannot be read: {reason}"),
    (
        "open_nothing_piped",
        "No picture came through standard input. Send one, for example: grim - | photogenic -",
    ),
    (
        "open_too_large",
        "This picture is too large. The limits are 256 MB and 200 million pixels.",
    ),
    (
        "open_not_a_picture",
        "This is not a picture that Photogenic can open. It reads PNG, JPEG and WebP.",
    ),
    (
        "open_damaged",
        "This picture is damaged and cannot be opened.",
    ),
    // Capturing the screen
    (
        "capture_not_on_this_system",
        "Photogenic does not take pictures of the screen on this system yet. You can open or paste a picture and annotate it.",
    ),
    (
        "capture_no_wayland",
        "There is no Wayland desktop here, so there is no screen to capture. You can open or paste a picture and annotate it.",
    ),
    (
        "capture_not_on_this_desktop",
        "This desktop does not let Photogenic read the screen. It works on Hyprland, Sway and niri. Here, take the picture with the tool of your desktop, then open or paste it.",
    ),
    (
        "capture_timed_out",
        "The desktop did not send the picture of the screen in time. Try again.",
    ),
    (
        "capture_refused",
        "The desktop refused the capture: {reason}",
    ),
    // Copying, pasting and saving
    (
        "copy_not_on_this_desktop",
        "This desktop does not let Photogenic copy a picture. Save it instead.",
    ),
    (
        "copy_timed_out",
        "The picture could not be copied: the desktop did not answer.",
    ),
    ("copy_failed", "The picture could not be copied: {reason}"),
    (
        "paste_no_picture",
        "There is no picture to paste. Copy a picture, or a picture file, first.",
    ),
    (
        "paste_not_on_this_desktop",
        "This desktop does not let Photogenic read the clipboard. Save the picture as a file, then open it.",
    ),
    (
        "paste_timed_out",
        "The program that holds the copied picture did not answer.",
    ),
    ("paste_failed", "The picture could not be pasted: {reason}"),
    (
        "save_failed",
        "The picture could not be saved to {path}: {reason}",
    ),
    // Captures without the editor
    ("quick_done", "Copied, and saved to {path}"),
    (
        "quick_no_window",
        "There is no window in use on the screen. To capture the whole screen: photogenic screen --copy",
    ),
    (
        "quick_unknown_windows",
        "This desktop does not say where its windows are, so a window cannot be captured. It works on Hyprland. To capture the whole screen: photogenic screen --copy",
    ),
    (
        "save_no_folder",
        "This system has no folder for the pictures, so the capture was not saved.",
    ),
];
