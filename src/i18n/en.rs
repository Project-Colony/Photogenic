//! English, the canonical strings. A new key starts here, then goes to fr.rs.

pub(super) const STRINGS: &[(&str, &str)] = &[
    // Command line
    (
        "usage",
        "Usage: {bin} [COMMAND | PICTURE | OPTION]\n\n\
         Without a command, {name} opens a window with the last captures.\n\n\
         Commands:\n\
         \x20 region         Freeze the screen and choose what to capture\n\
         \x20 window         Capture the window in use (Hyprland)\n\
         \x20 screen         Capture the screen in use\n\
         \x20 PICTURE        Open a PNG, JPEG or WebP file\n\
         \x20 -              Open the picture sent to standard input\n\n\
         Options:\n\
         \x20 --copy         After a capture command: copy and save, without the editor\n\
         \x20 -h, --help     Print this help and exit\n\
         \x20 -V, --version  Print the version and exit",
    ),
    ("unknown_argument", "Unknown argument: {arg}"),
    // The window
    ("size", "{width} x {height}"),
    ("zoom", "{percent} %"),
    ("zoom_real", "Real size"),
    ("zoom_fit", "Whole picture"),
    ("no_window", "The window cannot open: {reason}"),
    ("opening", "Opening the picture..."),
    ("copied", "Copied"),
    ("saved_to", "Saved to {path}"),
    (
        "finish_failed",
        "The picture could not be finished. Nothing is lost: try again, or save it under another name.",
    ),
    (
        "folder_unreachable",
        "The folder {path} cannot be opened: {reason}",
    ),
    // Keys, as they are written on a keyboard
    ("key_enter", "Enter"),
    ("key_escape", "Esc"),
    ("key_space", "Space"),
    ("key_delete", "Delete"),
    ("key_shift", "Shift"),
    ("key_tab", "Tab"),
    ("key_arrows", "Arrow keys"),
    ("key_wheel", "wheel"),
    ("key_middle", "Middle button"),
    ("key_thickness", "Shift+Page Up/Down"),
    ("key_comma", ","),
    ("key_zero", "0"),
    ("key_one", "1"),
    ("key_c", "C"),
    ("key_m", "M"),
    ("key_o", "O"),
    ("key_s", "S"),
    ("key_v", "V"),
    ("key_z", "Z"),
    // The bar
    ("tool_move", "Move"),
    ("tool_arrow", "Arrow"),
    ("tool_rectangle", "Rectangle"),
    ("tool_text", "Text"),
    ("tool_number", "Number"),
    ("tool_mask", "Mask"),
    ("tool_crop", "Crop"),
    ("colours", "Colour and thickness"),
    (
        "colours_more",
        "press again for the others and the thickness",
    ),
    ("thickness_fine", "Fine"),
    ("thickness_medium", "Medium"),
    ("thickness_thick", "Thick"),
    (
        "done_copies_and_saves",
        "Copy, save and close. Right click for more",
    ),
    ("done_copies", "Copy and close. Right click for more"),
    ("ending_copy", "Copy only"),
    ("ending_save", "Save only"),
    ("ending_save_as", "Save as..."),
    // Choosing a region
    ("choice_drag", "Drag"),
    ("choice_region", "a region"),
    ("choice_click", "Click"),
    ("choice_window", "a window"),
    ("choice_screen", "the whole screen"),
    ("choice_next_screen", "the other screen"),
    ("choice_cancel", "cancel"),
    (
        "choice_no_window",
        "There is no window in use on this screen. Choose what to capture.",
    ),
    (
        "choice_unknown_windows",
        "This desktop does not say where its windows are. Draw a region instead.",
    ),
    // Leaving unfinished work
    ("question_close", "Close without keeping this?"),
    (
        "question_replace",
        "Open another picture without keeping this one?",
    ),
    (
        "question_detail",
        "What you have drawn is neither copied nor saved.",
    ),
    ("question_copy_and_save", "Copy and save"),
    ("question_copy", "Copy"),
    ("question_close_anyway", "Close"),
    ("question_replace_anyway", "Open"),
    ("question_back", "Keep drawing"),
    // Help
    ("help_title", "Keys"),
    ("help_tools", "the tools, in the order of the bar"),
    ("help_done", "done: copy, save and close"),
    ("help_copy", "copy and stay"),
    ("help_save", "save and stay"),
    ("help_save_as", "save under a name"),
    ("help_undo", "undo, without limit"),
    ("help_redo", "redo"),
    ("help_arrows", "move what is selected, or the pointer"),
    ("help_space", "press and release at the pointer"),
    ("help_delete", "delete what is selected"),
    ("help_shift", "straight arrow, square, faster arrow keys"),
    ("help_thickness", "thicker, finer"),
    ("help_zoom", "zoom at the pointer"),
    ("help_fit", "whole picture, real size"),
    ("help_pan", "move a large picture"),
    ("help_hide", "hold to see only the picture"),
    ("help_open", "open or paste a picture"),
    ("help_tab", "go to the next button"),
    ("help_escape", "end a text, deselect, close"),
    ("help_full", "cover the screen or not"),
    // The window without a picture
    ("home_capture", "Capture the screen"),
    ("home_open", "Open a picture"),
    ("home_paste", "Paste a picture"),
    ("welcome_title", "Put Photogenic on the Print key"),
    (
        "welcome_detail",
        "Add these lines to the configuration of your desktop. Photogenic does not change it by itself.",
    ),
    ("welcome_close", "Later"),
    ("welcome_others", "Other keys"),
    ("home_no_photos", "Your captures will lie here"),
    ("welcome_link", "Put Photogenic on the Print key"),
    ("shortcuts_copy", "Copy these lines"),
    ("shortcuts_copied", "Lines copied"),
    // The dialogs of the system
    ("dialog_open", "Open a picture"),
    ("dialog_pictures", "Pictures"),
    ("dialog_save", "Save the picture"),
    ("dialog_folder", "Folder of the captures"),
    // Preferences: captures and keys
    ("preferences_cat_captures", "Captures"),
    ("captures_desc", "What is captured, and where the files go."),
    ("folder_title", "Folder"),
    ("folder_pick", "Choose another"),
    ("folder_show", "Open it"),
    ("folder_usual", "Back to the usual one"),
    ("captures_keep", "Save a file of each capture"),
    (
        "captures_keep_desc",
        "Done copies the picture and writes a new PNG file. Without this, it only copies.",
    ),
    ("captures_pointer", "Show the mouse pointer in captures"),
    (
        "captures_pointer_desc",
        "It becomes part of the picture and cannot be moved.",
    ),
    ("captures_last", "Show the last captures"),
    (
        "captures_last_desc",
        "As photos in the corner of the window. Turn it off if you share your screen.",
    ),
    ("preferences_cat_keys", "Keys"),
    (
        "shortcuts_desc",
        "The capture keys of your desktop, and the keys of the editor.",
    ),
    ("shortcuts_capture", "Capture keys"),
    (
        "shortcuts_capture_desc",
        "Print captures a region. With Shift the region is copied without the editor, with Alt it is the window in use, with Ctrl the whole screen. Add the lines to the configuration of your desktop.",
    ),
    ("shortcuts_editor", "In the editor"),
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
        "Screenshots with an editor for annotations.",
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
