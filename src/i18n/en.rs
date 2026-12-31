//! English, the canonical strings. A new key starts here, then goes to fr.rs.

pub(super) const STRINGS: &[(&str, &str)] = &[
    // Command line
    (
        "usage",
        "Usage: {bin} [COMMAND [OPTION]... | PICTURE]\n\n\
         Without a command, {name} lays all your captures on a table.\n\n\
         Commands:\n\
         \x20 region           Freeze the screens and choose what to capture\n\
         \x20 window           Capture the active window (Hyprland)\n\
         \x20 screen           Capture the screen in use\n\
         \x20 again            Capture the same place as last time\n\
         \x20 scroll           Capture a region while you scroll it. Again: end it\n\
         \x20 PICTURE          Open a PNG, JPEG or WebP file\n\
         \x20 -                Open the picture sent to standard input\n\n\
         How a capture is made:\n\
         \x20 --delay SECONDS  Wait from 1 to 60 seconds first\n\
         \x20 --cursor         Show the mouse pointer in the picture\n\
         \x20 --alone          With window: without what covers it, as it is now\n\
         \x20 --transparent    With --alone: keep the transparency of the window\n\n\
         Where it goes. With one of these, the editor does not open:\n\
         \x20 --copy           Copy it and save it as Preferences say\n\
         \x20 --output FILE    Save it as this file, which must not exist yet\n\
         \x20 --stdout         Write the PNG to standard output\n\n\
         Other options:\n\
         \x20 --json           Print what was done: file, size, screen, program.\n\
         \x20                  Alone, it still opens the editor\n\
         \x20 -h, --help       Print this help and exit\n\
         \x20 -V, --version    Print the version and exit\n\n\
         Exit status: 0 done, 1 failed, 2 wrong use, 3 cancelled.",
    ),
    ("see_help", "All the commands: {bin} --help"),
    ("unknown_argument", "Unknown argument: {arg}"),
    (
        "capture_in_progress",
        "Another capture is in progress. A countdown stops. A page that scrolls ends there.",
    ),
    (
        "pipe_failed",
        "The program that asked for the picture did not read it. {reason}",
    ),
    (
        "output_taken",
        "{path} already exists. Photogenic never replaces a file: choose another name, or move this one.",
    ),
    (
        "delay_needs_seconds",
        "--delay needs a number of seconds, from 1 to 60.",
    ),
    (
        "output_needs_a_file",
        "--output needs the name of a file, for example: --output capture.png",
    ),
    ("option_needs", "{a} only goes with {b}."),
    ("options_against", "{a} and {b} cannot be used together."),
    // The window
    ("size", "{width} x {height}"),
    ("zoom", "{percent} %"),
    ("zoom_real", "Real size"),
    ("zoom_fit", "Whole picture"),
    ("no_window", "The window cannot open: {reason}"),
    (
        "no_desktop",
        "There is no desktop here, so the window cannot open.",
    ),
    ("opening", "Opening the picture..."),
    ("copied", "Copied"),
    ("colour_copied", "{colour} copied"),
    ("file_copied", "File copied: {path}"),
    ("saved_to", "Saved to {path}"),
    ("save_elsewhere", "You can save it elsewhere with {keys}."),
    (
        "still_finishing",
        "The picture is still being copied or saved. Close again to leave without waiting.",
    ),
    (
        "menu_exists",
        "Right click on the picture: undo, close and the list of the keys.",
    ),
    (
        "finish_failed",
        "The picture could not be finished. Nothing is lost: try again, or save it under another name.",
    ),
    (
        "folder_unreachable",
        "The folder {path} cannot be opened. {reason}",
    ),
    (
        "folder_not_shown",
        "No program could show the folder {path}. Open it from your file manager.",
    ),
    (
        "cause_full",
        "The disk is full. Make some room, then try again.",
    ),
    (
        "cause_refused",
        "You are not allowed to use this place. Choose another one, or change its permissions.",
    ),
    (
        "cause_read_only",
        "This disk can only be read. Choose another place.",
    ),
    (
        "cause_missing",
        "It is no longer there. Check that its disk is connected.",
    ),
    (
        "cause_no_folder",
        "This folder does not exist. Check its name, or make it first.",
    ),
    (
        "cause_not_a_folder",
        "A file has the name of the folder. Rename it, or choose another place.",
    ),
    (
        "cause_name",
        "The name is too long, or has a character that is not accepted. Choose another one.",
    ),
    (
        "cause_unknown",
        "The system gave no usual reason. The details are in the log, see Preferences, About.",
    ),
    ("keys_are_there", "F1: all the keys"),
    ("photo_open", "Open"),
    ("photo_change", "Open and change"),
    ("photo_or_keep", ", or P to keep it on the screen"),
    ("photo_unfinished", "Unfinished work"),
    ("photo_resume", "Go on with it"),
    ("photos_all", "All the photos"),
    ("photo_one", "{count} photo, {size}"),
    ("photos", "{count} photos, {size}"),
    ("photo_keep", "Keep on the screen, or take away"),
    ("photo_bin", "Move to the bin"),
    ("table_search", "Find a date or a name"),
    ("table_search_keys", "or just type"),
    ("table_search_example", "12/11, november, firefox"),
    (
        "table_nothing_found",
        "no photo with this date or this name",
    ),
    ("table_found", "{place} of {count}"),
    ("table_let_go", "Choose nothing"),
    (
        "table_unreadable",
        "The photos could not be listed. Close this window and open it again.",
    ),
    ("files_copied", "{count} files copied"),
    (
        "work_not_finished",
        "This work is not finished, so it has no file yet. Open it, then save it.",
    ),
    (
        "work_newer",
        "A newer version of Photogenic left this work. Open it with that version.",
    ),
    (
        "work_damaged",
        "This unfinished work is damaged and cannot be opened. It has been removed.",
    ),
    (
        "negative_changed",
        "Another program has changed this photo since you drew on it. What you drew is now part of the picture.",
    ),
    (
        "negative_partly",
        "A part of what you drew is now in the picture itself: a mask or the crop cut it. The rest can still be changed.",
    ),
    (
        "negative_flat",
        "What you drew is in the picture itself, because a mask or the crop cut it. It can no longer be changed.",
    ),
    (
        "negative_newer",
        "A newer version of Photogenic drew on this photo. Here, what was drawn is part of the picture.",
    ),
    (
        "negative_damaged",
        "What you drew on this photo can no longer be changed: the file that kept it is damaged. The photo itself is whole.",
    ),
    // The bin
    ("bin_one", "Move this photo to the bin?"),
    ("bin_several", "Move {count} photos to the bin?"),
    (
        "bin_detail_one",
        "{size}. The bin of your system keeps it until you empty it.",
    ),
    (
        "bin_detail",
        "{size} in all. The bin of your system keeps them until you empty it.",
    ),
    (
        "bin_work",
        "Unfinished work has no file, so the bin cannot keep it: it will be erased.",
    ),
    ("bin_keep", "Keep"),
    ("binned_one", "In the bin."),
    ("binned", "{count} photos in the bin."),
    ("binned_undo", "{keys} puts back."),
    ("back_one", "The photo is back."),
    ("back", "{count} photos are back."),
    (
        "put_back_elsewhere",
        "On this system, the photos come back from the bin itself: open it and choose Restore.",
    ),
    (
        "bin_failed",
        "{path} could not be moved to the bin. {reason}",
    ),
    ("put_back_failed", "{path} could not be put back. {reason}"),
    (
        "cause_no_bin",
        "Its disk has no bin. Remove it with your file manager if you are sure.",
    ),
    ("and_more", "and {count} more"),
    // An earlier photo without the mask
    ("first_title", "The first photo still shows what you masked"),
    (
        "first_copy_title",
        "A copy without the mask may still exist",
    ),
    (
        "first_copy_only",
        "You copied the picture before the mask. A clipboard history may have kept that copy. Photogenic does not touch it.",
    ),
    (
        "first_waits",
        "The first photo is still where it was. Photogenic will ask you again when you finish.",
    ),
    (
        "first_file",
        "This file was saved before the mask. Anybody can read it:",
    ),
    (
        "first_files",
        "These files were saved before the mask. Anybody can read them:",
    ),
    (
        "first_history",
        "If you use a clipboard history, look there too: it may have kept an earlier copy. Photogenic does not touch it.",
    ),
    (
        "first_copied",
        "You also copied the picture before the mask. A clipboard history may have kept that copy. Photogenic does not touch it.",
    ),
    ("first_bin_done", "Finish and bin the first one"),
    ("first_keep_done", "Finish and keep the first one"),
    ("first_bin", "Bin the first one"),
    ("first_keep", "Keep the first one"),
    (
        "firsts_title",
        "The first photos still show what you masked",
    ),
    ("firsts_bin_done", "Finish and bin the first ones"),
    ("firsts_keep_done", "Finish and keep the first ones"),
    ("firsts_bin", "Bin the first ones"),
    ("firsts_keep", "Keep the first ones"),
    ("first_done", "Finish"),
    ("first_close", "Go on"),
    // Kept on the screen
    (
        "pin_shown",
        "On the screen. The wheel changes its size, a middle click removes it.",
    ),
    (
        "pin_shown_behind",
        "On the screen, under this window. You will see it once this one is closed.",
    ),
    (
        "pin_shown_several",
        "On the screen. The wheel changes the size of a photo, a middle click removes it.",
    ),
    (
        "pin_shown_behind_several",
        "On the screen, under this window. You will see them once this one is closed.",
    ),
    ("pin_taken_away", "Taken off the screen."),
    ("pin_taken_away_several", "Taken off the screen."),
    (
        "pin_full",
        "At most {most} photos stay on the screen. Choose fewer, or take some away first.",
    ),
    (
        "pin_not_here",
        "This desktop has no place for a photo above the windows. It works on Hyprland, Sway and niri.",
    ),
    (
        "pin_unreadable",
        "This photo can no longer be opened. Check that its file is still there.",
    ),
    (
        "pin_unreadable_one",
        "One of these photos can no longer be opened. Check that its file is still there.",
    ),
    (
        "pin_failed",
        "The photo could not be shown on the screen. Try again.",
    ),
    // Sent as a photo
    ("ending_photo", "Send as a photo..."),
    ("photo_caption", "A line, or nothing"),
    ("photo_send", "Copy and finish"),
    (
        "photo_sent_and_saved",
        "Enter copies this photo. It also saves it next to the plain picture.",
    ),
    ("photo_sent", "Enter copies this photo. Nothing is saved."),
    // Dates and sizes
    ("month_1", "January"),
    ("month_2", "February"),
    ("month_3", "March"),
    ("month_4", "April"),
    ("month_5", "May"),
    ("month_6", "June"),
    ("month_7", "July"),
    ("month_8", "August"),
    ("month_9", "September"),
    ("month_10", "October"),
    ("month_11", "November"),
    ("month_12", "December"),
    ("weekday_1", "Monday"),
    ("weekday_2", "Tuesday"),
    ("weekday_3", "Wednesday"),
    ("weekday_4", "Thursday"),
    ("weekday_5", "Friday"),
    ("weekday_6", "Saturday"),
    ("weekday_7", "Sunday"),
    ("unit_kilo", "{value} kB"),
    ("unit_mega", "{value} MB"),
    ("unit_giga", "{value} GB"),
    // Keys, as they are written on a keyboard
    ("key_enter", "Enter"),
    ("key_alt_enter", "Alt+Enter"),
    ("key_g", "G"),
    ("key_p", "P"),
    ("key_p_on_photo", "P on a photo"),
    ("key_n", "N"),
    ("key_f", "F"),
    ("key_pages", "Page Up, Page Down"),
    ("key_ends", "Home, End"),
    ("key_pages_ends", "Pages, Home, End"),
    ("key_type", "Letters, digits"),
    ("key_escape", "Esc"),
    ("key_space", "Space"),
    ("key_delete", "Delete"),
    ("key_shift", "Shift"),
    ("key_digits", "0 - 9"),
    ("key_alt", "Alt"),
    ("key_tab", "Tab"),
    ("key_arrows", "Arrow keys"),
    ("key_wheel", "wheel"),
    ("key_middle", "Middle button"),
    ("key_right_click", "Right click"),
    ("key_double_click", "Double click"),
    ("key_click", "Click"),
    ("key_a_click", "click"),
    ("key_same", "The same key"),
    ("key_badge", "Drag from a number"),
    ("key_click_badge", "Click on it"),
    ("key_wheel_over", "Wheel over it"),
    ("key_order", "Page Up/Down"),
    ("key_page_up", "Page Up"),
    ("key_page_down", "Page Down"),
    ("key_up", "Up"),
    ("key_down", "Down"),
    ("key_plus_minus", "plus, minus"),
    ("key_f1", "F1"),
    ("key_thickness", "Shift+Page Up/Down"),
    ("key_comma", ","),
    ("key_zero", "0"),
    ("key_one", "1"),
    ("key_a", "A"),
    ("key_c", "C"),
    ("key_d", "D"),
    ("key_m", "M"),
    ("key_o", "O"),
    ("key_r", "R"),
    ("key_s", "S"),
    ("key_v", "V"),
    ("key_w", "W"),
    ("key_shift_w", "Shift+W"),
    ("key_z", "Z"),
    // The bar
    ("tool_move", "Move"),
    ("tool_arrow", "Arrow"),
    ("tool_rectangle", "Rectangle"),
    ("tool_text", "Text"),
    ("tool_number", "Number"),
    ("tool_mask", "Mask"),
    ("tool_crop", "Crop"),
    ("tool_more", "Press again: variants"),
    ("arrow_both", "Arrow with two heads"),
    ("arrow_line", "Line"),
    ("area_full", "Full rectangle"),
    ("area_ellipse", "Ellipse"),
    ("area_highlight", "Marker"),
    ("area_highlight_white", "Marker (yellow instead of white)"),
    ("area_spotlight", "Spotlight: the rest is darker"),
    ("area_call_out", "Enlarged detail"),
    ("text_outline", "Text with an outline"),
    ("text_plain", "Plain text"),
    ("text_pill", "Text on its colour"),
    ("count_digits", "1, 2, 3: a removed number leaves no gap"),
    ("count_small", "a, b, c"),
    ("count_capital", "A, B, C"),
    ("count_fixed", "Fixed: each keeps its number"),
    ("mask_squares", "Invented squares"),
    ("mask_block", "Block of colour"),
    ("crop_band", "Cut a band out"),
    ("tear_shown", "A torn line shows the cut: hide it"),
    ("tear_hidden", "Show the cut with a torn line"),
    ("cut_rows", "{count} px less in height"),
    ("cut_columns", "{count} px less in width"),
    (
        "cut_how",
        "Drag across the picture: what you go over leaves. The two halves join. A click on a join puts the band back.",
    ),
    ("number_less", "Smaller number"),
    ("number_more", "Larger number"),
    ("copy_smaller", "Smaller copy"),
    ("copy_larger", "Larger copy"),
    ("times", "x {times}"),
    ("text_ends", "Esc or a click beside it to finish"),
    ("colours", "Colour and thickness"),
    (
        "colours_more",
        "in use. Click for the other colours and the thickness",
    ),
    ("thickness_fine", "Fine"),
    ("thickness_medium", "Medium"),
    ("thickness_thick", "Thick"),
    (
        "done_copies_and_saves",
        "Copy, save and close. Right click for more",
    ),
    ("done_copies", "Copy and close. Right click for more"),
    (
        "done_copies_and_saves_back",
        "Copy, save and go back to the photos. Right click for more",
    ),
    (
        "done_copies_back",
        "Copy and go back to the photos. Right click for more",
    ),
    ("done_keeps_the_crop", "Keep this crop, then go on"),
    ("ending_copy", "Copy without closing"),
    ("ending_copy_file", "Copy as a file"),
    ("ending_save", "Save without closing"),
    ("ending_save_as", "Save as..."),
    // Choosing a region
    ("choice_drag", "Drag"),
    ("choice_region", "a region"),
    ("choice_click", "Click"),
    ("choice_window", "a window"),
    (
        "choice_click_to_end",
        "The window has just opened and let go of the button. Click where the region ends.",
    ),
    ("choice_alone", "this window alone"),
    ("choice_later", "in 3 seconds"),
    ("scroll_title", "Scrolling"),
    ("scroll_what", "choose the part that scrolls"),
    ("scroll_on", "a page to scroll"),
    ("scroll_off", "an ordinary capture"),
    ("scroll_start", "Scroll the page, at your pace."),
    (
        "scroll_going",
        "Go on to the end. Going over a part again adds nothing.",
    ),
    ("scroll_lost", "Too fast. Go back a little, then go on."),
    (
        "scroll_gap",
        "A part is missing. Go back over it to fill the gap.",
    ),
    ("scroll_done", "Done"),
    ("scroll_cancel", "Cancel"),
    (
        "scroll_sure",
        "Throw this page away? Nothing of it is saved.",
    ),
    ("scroll_drop", "Throw away"),
    ("scroll_keep", "Go on"),
    ("scroll_begin", "Start"),
    ("scroll_alone_title", "This region fills the screen"),
    (
        "scroll_alone",
        "Nothing can be shown beside it. Scroll the page, then press a capture key of Photogenic to end. This command ends it too: {command}",
    ),
    (
        "scroll_one_screen",
        "The part that scrolls has to be on one screen. Choose it again.",
    ),
    (
        "scroll_too_small",
        "This is too small to follow a page. Choose a larger part.",
    ),
    (
        "scroll_turned",
        "This screen is rotated. Photogenic cannot follow a page on it. Choose another screen, or press S for an ordinary capture.",
    ),
    (
        "scroll_has_gaps",
        "The striped bands are parts of the page that went by too fast. What they separate may not be in order.",
    ),
    ("scroll_cut_them", "The Crop tool can cut them out."),
    (
        "scroll_full",
        "The picture has reached the largest size, 40,000 pixels or 200 million in all, so the capture has stopped.",
    ),
    (
        "scroll_cut_short",
        "The screen stopped answering. Here is the page up to there.",
    ),
    ("choice_screen", "the whole screen"),
    ("choice_again", "the same as last time"),
    ("choice_next_screen", "the other screen"),
    ("choice_cancel", "cancel"),
    (
        "choice_no_window",
        "There is no active window on this screen. Choose what to capture.",
    ),
    (
        "choice_unknown_windows",
        "This desktop does not say where its windows are. Draw a region instead.",
    ),
    ("countdown_stop", "Esc, or click here to stop"),
    (
        "alone_is_now",
        "This window was captured now, not when the key was pressed.",
    ),
    (
        "alone_no_window",
        "Point at a window first, or light one with Tab.",
    ),
    (
        "again_changed",
        "The screen of the last capture is gone, or has another resolution. Choose what to capture.",
    ),
    (
        "again_none",
        "There is no last capture yet. Choose what to capture.",
    ),
    (
        "size_refused",
        "Type a size up to {width}x{height}, or proportions such as 16:9. Leave it empty for any size.",
    ),
    ("size_field", "Type a size"),
    (
        "choice_other_scale",
        "A region cannot go on over a screen of another scale: one of the two sides would be blurred.",
    ),
    // Leaving unfinished work
    ("question_close", "Close without keeping this?"),
    (
        "question_replace",
        "Open another picture without keeping this one?",
    ),
    (
        "question_table",
        "Go back to the photos without keeping this?",
    ),
    (
        "question_detail",
        "What you have drawn is neither copied nor saved.",
    ),
    ("question_copy_and_save", "Copy and save"),
    ("question_copy_save_close", "Copy, save and close"),
    ("question_copy_close", "Copy and close"),
    ("question_copy", "Copy"),
    ("question_close_anyway", "Close without keeping"),
    ("question_replace_anyway", "Open without keeping"),
    ("question_table_anyway", "Go back without keeping"),
    ("question_back", "Keep drawing"),
    // Help
    ("help_title", "Keys"),
    ("help_draw", "Drawing"),
    ("help_select", "Changing"),
    ("help_end", "Finishing"),
    ("help_view", "View"),
    ("help_program", "Window"),
    ("help_choice", "Choosing what to capture"),
    ("help_adjust", "Adjusting the region"),
    ("help_take", "Taking something else"),
    ("help_menu", "the menu of the picture and of the object"),
    ("help_close", "close"),
    ("help_keys", "the keys"),
    ("help_zoom_middle", "larger, smaller"),
    (
        "help_choice_arrows",
        "show and move a pointer, one pixel at a time",
    ),
    (
        "help_choice_space",
        "set a corner of the region, then the other (Space too)",
    ),
    ("help_choice_tab", "the next window"),
    ("help_choice_far", "the same, ten pixels at a time"),
    ("help_cross", "Without a mouse"),
    (
        "help_choice_later",
        "choose again in 3 seconds, to open a menu first",
    ),
    ("help_choice_again", "the region of the last capture"),
    (
        "help_choice_scroll",
        "capture a page while you scroll it, then choose where it is",
    ),
    ("help_pages", "go along a long picture"),
    ("help_choice_colour", "copy the colour under the pointer"),
    ("help_choice_size", "type a size, 1280x720 or 16:9"),
    ("help_choice_carry", "during a drag, move the whole region"),
    (
        "help_choice_alt",
        "do not stick to the edges of the windows",
    ),
    ("help_choice_shift", "a square"),
    ("help_choice_glass", "the same, with its transparency"),
    (
        "help_choice_alone",
        "this window alone, without what covers it, as it is now",
    ),
    ("menu_undo", "Undo"),
    ("menu_redo", "Redo"),
    ("menu_duplicate", "Duplicate"),
    ("menu_forward", "Bring forward"),
    ("menu_back", "Send back"),
    ("menu_delete", "Delete"),
    ("help_tools", "the tools of the bar"),
    (
        "help_variants",
        "the variants of the tool. Then the key or the arrow keys",
    ),
    ("help_alt", "a rectangle from its middle"),
    (
        "help_double_click",
        "type a text again, turn an arrow around",
    ),
    ("help_badge", "an arrow that stays tied to it"),
    ("help_click_badge", "go on with its series"),
    (
        "help_wheel",
        "the value of a number, the size of an enlarged detail",
    ),
    (
        "help_select_more",
        "with the Move tool, select several objects",
    ),
    ("help_select_all", "select everything"),
    ("help_duplicate", "duplicate"),
    ("help_order", "bring forward, send back"),
    ("help_done", "done: copy, save and close"),
    ("help_as_photo", "done, in a white frame with a line"),
    ("help_find", "Finding"),
    ("help_choose", "Choosing"),
    ("help_photos", "Photos"),
    ("help_table_arrows", "go from photo to photo"),
    ("help_table_pages", "the next screen of photos"),
    ("help_table_ends", "the newest, the oldest"),
    (
        "help_table_type",
        "go to a date or to a part of a name: 12/11, firefox",
    ),
    ("help_table_search", "the same, also when a photo is chosen"),
    ("help_table_space", "choose the photo, or not"),
    (
        "help_table_more",
        "choose one more, or all of them up to there",
    ),
    ("help_table_extend", "choose the next ones"),
    ("help_table_escape", "choose nothing, then go back or close"),
    ("help_table_open", "open"),
    (
        "help_table_copy",
        "copy the picture, or the files when there are several",
    ),
    ("help_table_copy_files", "copy the files"),
    ("help_table_back", "put back what went to the bin"),
    ("help_table_bin", "move to the bin"),
    ("help_capture", "take a capture"),
    ("help_keep", "keep on the screen, or take away"),
    ("help_album", "all the photos"),
    ("help_open", "open a picture"),
    ("help_paste", "paste a picture"),
    ("help_preferences", "the preferences"),
    ("help_copy", "copy without closing"),
    ("help_copy_file", "save, then copy the file"),
    ("help_save", "save without closing"),
    ("help_save_as", "save under a name"),
    ("help_undo", "undo, without limit"),
    ("help_redo", "redo"),
    (
        "help_arrows",
        "move what is selected, or show and move a pointer",
    ),
    ("help_space", "click where the keyboard pointer is"),
    ("help_delete", "delete what is selected"),
    (
        "help_shift",
        "straight arrow, square, new series of numbers, faster arrow keys",
    ),
    ("help_thickness", "thicker, finer"),
    ("help_zoom", "zoom at the pointer"),
    ("help_fit", "whole picture, real size"),
    ("help_pan", "move a large picture"),
    (
        "help_hide",
        "hold to see only the picture and draw anywhere",
    ),
    ("help_tab", "go to the next button"),
    ("help_escape", "end a text, deselect, close"),
    ("help_full", "full screen on or off"),
    // The window without a picture
    ("home_capture", "Take a capture"),
    ("home_open", "Open a picture"),
    ("home_paste", "Paste a picture"),
    ("welcome_title", "Put Photogenic on the Print Screen key"),
    (
        "welcome_detail",
        "Paste these lines at the end of {path}, then press Print Screen. Photogenic does not change this file by itself.",
    ),
    (
        "welcome_detail_sway",
        "Paste this at the end of {path}, reload Sway, then press Print Screen. Photogenic does not change this file by itself.",
    ),
    (
        "welcome_detail_niri",
        "Paste this into the binds block of {path}, in place of what starts with Print, then press Print Screen. Photogenic does not change this file by itself.",
    ),
    (
        "welcome_detail_other",
        "In the keyboard shortcuts of your desktop, give this command to the Print Screen key.",
    ),
    ("welcome_close", "Later"),
    ("welcome_done", "Done"),
    ("welcome_others", "Other keys"),
    ("home_no_photos", "Your captures will appear here"),
    ("welcome_link", "Put Photogenic on the Print Screen key"),
    ("shortcuts_copy", "Copy these lines"),
    ("shortcuts_copied", "Lines copied"),
    // The dialogs of the system
    ("dialog_open", "Open a picture"),
    ("dialog_pictures", "Pictures"),
    ("dialog_save", "Save the picture"),
    ("dialog_folder", "Folder of the captures"),
    // Preferences: captures and keys
    ("preferences_cat_captures", "Captures"),
    ("captures_desc", "What is captured and where the files go."),
    ("folder_title", "Folder"),
    ("folder_pick", "Choose another folder"),
    ("folder_show", "Open this folder"),
    ("folder_usual", "Usual folder"),
    ("captures_keep", "Save a file of each capture"),
    (
        "captures_keep_desc",
        "The Done button copies the picture and makes a PNG file. Otherwise it only copies.",
    ),
    ("captures_pointer", "Show the mouse pointer in captures"),
    (
        "captures_pointer_desc",
        "It becomes part of the picture and cannot be moved.",
    ),
    ("captures_last", "Show the last captures"),
    (
        "captures_last_desc",
        "As photos in the corner of the window. All of them at launch. Turn it off if you share your screen.",
    ),
    (
        "captures_program_desc",
        "The name of the file ends with the program that was captured, for example photogenic-2026-12-23-101500-firefox.png. The title of the window is never used.",
    ),
    ("captures_program", "Name the files after the program"),
    ("drawing_edges", "Thin edge around what would not be seen"),
    (
        "drawing_edges_desc",
        "A white arrow on a white page gets a dark edge. So does a shape on its own colour.",
    ),
    ("drawing_tears", "Torn line where a band was cut out"),
    (
        "drawing_tears_desc",
        "Whoever sees the picture knows that something is missing there.",
    ),
    ("others_title", "Other folders on the table"),
    (
        "others_desc",
        "Their pictures are shown with yours, where they are. Photogenic only changes a folder when you move a photo to the bin.",
    ),
    ("others_add", "Add a folder"),
    ("others_remove", "Remove from the table"),
    (
        "others_known",
        "This folder is on the table already: {path}",
    ),
    ("negatives_title", "Photos that can still be changed"),
    ("negatives_keep", "Keep what you draw on a photo"),
    (
        "negatives_keep_desc",
        "Its arrows, texts and numbers can be changed again for 30 days. Masks and crops are final. This takes 500 MB at most, in a folder that the other accounts of the computer cannot open.",
    ),
    ("negatives_none", "None for now."),
    ("negatives_size", "{count} for now, {size}."),
    ("negatives_erase", "Erase everything"),
    (
        "negatives_erase_question",
        "Nothing that you drew on your photos will be changeable any more. The photos themselves stay.",
    ),
    ("negatives_erase_now", "Erase"),
    (
        "negatives_erased",
        "Erased. The photos themselves are as they were.",
    ),
    (
        "negatives_not_erased",
        "A part could not be erased. The details are in the log, see Preferences, About.",
    ),
    ("preferences_cat_keys", "Keys"),
    (
        "shortcuts_desc",
        "The capture keys of your desktop and the keys of the editor.",
    ),
    ("shortcuts_capture", "Capture keys"),
    (
        "shortcuts_capture_desc",
        "Print Screen captures a region. With Shift the region is copied without the editor, with Ctrl it is the whole screen, with both the same place as last time. With Alt and Shift, a page that you scroll is captured whole: press the same keys again to end it.",
    ),
    (
        "shortcuts_capture_window",
        "With Alt, it is the active window.",
    ),
    (
        "shortcuts_rule",
        "The last line turns the animations of Hyprland off for Photogenic. Without it, the frozen screen appears little by little. A photo kept on the screen lags behind the hand.",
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
        "The preferences could not be saved. {reason}",
    ),
    (
        "preferences_load_failed",
        "The saved preferences cannot be read, so the usual ones are in use. Your file stays as it is until you change something here.",
    ),
    // Colours
    ("colour_white", "White"),
    // Opening a picture
    ("open_unreadable", "This picture cannot be read. {reason}"),
    (
        "open_nothing_piped",
        "No picture came through standard input. Send one, for example: grim - | {program} -",
    ),
    (
        "open_too_large",
        "This picture is too large. Photogenic opens files up to 256 MB, 200 million pixels and 40,000 pixels on a side.",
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
        "The desktop refused the capture. Try again. The details are in the log, see Preferences, About.",
    ),
    (
        "capture_no_window_alone",
        "This desktop does not give the picture of a window alone. It works on Hyprland.",
    ),
    (
        "capture_window_gone",
        "This window is no longer there. Choose another one.",
    ),
    (
        "capture_protected",
        "This window asks not to be captured (no_screen_share in the rules of Hyprland), so Photogenic leaves it alone. Remove the rule if you want a picture of it.",
    ),
    (
        "capture_no_start",
        "The capture could not start. Launch Photogenic again from your menu, then try again.",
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
    (
        "copy_failed",
        "The picture could not be copied. Try again, or save it.",
    ),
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
    (
        "paste_failed",
        "The picture could not be pasted. Copy it again, or save it as a file and open that.",
    ),
    (
        "save_failed",
        "The picture could not be saved to {path}. {reason}",
    ),
    // Captures without the editor
    ("quick_done", "Copied and saved to {path}"),
    ("notification_folder", "Open the folder"),
    ("notification_annotate", "Annotate"),
    (
        "quick_no_window",
        "There is no active window on the screen. To capture the whole screen: {command}",
    ),
    (
        "quick_unknown_windows",
        "This desktop does not say where its windows are, so a window cannot be captured. It works on Hyprland. To capture the whole screen: {command}",
    ),
    (
        "save_no_folder",
        "This system has no folder for the pictures, so the capture was not saved.",
    ),
];
