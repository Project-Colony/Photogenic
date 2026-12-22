//! French. Same keys as en.rs, written as French rather than translated word
//! for word. A no-break space keeps each colon on the line of the word before
//! it.

pub(super) const STRINGS: &[(&str, &str)] = &[
    // Command line
    (
        "usage",
        "Utilisation\u{a0}: {bin} [COMMANDE | OPTION]\n\n\
         Sans commande, {name} ouvre sa fenêtre.\n\n\
         Commandes\u{a0}:\n\
         \x20 screen --copy  Copie et enregistre l’écran utilisé\n\
         \x20 window --copy  Copie et enregistre la fenêtre utilisée (Hyprland)\n\n\
         Options\u{a0}:\n\
         \x20 -h, --help     Affiche cette aide et quitte\n\
         \x20 -V, --version  Affiche la version et quitte",
    ),
    ("unknown_argument", "Argument inconnu\u{a0}: {arg}"),
    // Sidebar
    ("nav_sections", "Sections"),
    ("nav_home", "Accueil"),
    (
        "nav_hint",
        "Cliquez sur {name} pour ouvrir les préférences, Échap les ferme",
    ),
    // Home
    ("home_empty", "Rien ici pour l’instant."),
    (
        "home_empty_desc",
        "Cette version de {name} est une base vide\u{a0}: seules les préférences fonctionnent.",
    ),
    // Preferences, beyond the shared Colony labels
    ("preferences_section_language", "Langue"),
    (
        "preferences_language_desc",
        "La langue de l’interface. Un changement s’applique aussitôt.",
    ),
    ("preferences_language", "Langue de l’interface"),
    (
        "preferences_language_auto_desc",
        "Automatique suit la langue du système.",
    ),
    ("preferences_language_auto", "Automatique"),
    ("preferences_language_en", "English"),
    ("preferences_language_fr", "Français"),
    (
        "preferences_about_desc",
        "Une base vide pour l’instant\u{a0}: seules les préférences fonctionnent.",
    ),
    ("preferences_about_version", "Version {version}"),
    (
        "preferences_about_license",
        "Licence\u{a0}: GPL-3.0-or-later",
    ),
    ("preferences_about_source", "Code source\u{a0}: {url}"),
    (
        "preferences_about_file",
        "Fichier de préférences\u{a0}: {path}",
    ),
    ("preferences_about_log", "Journal\u{a0}: {path}"),
    (
        "preferences_about_no_folder",
        "aucun, ce système n’a pas de dossier pour lui",
    ),
    (
        "preferences_save_failed",
        "Impossible d’enregistrer les préférences\u{a0}: {error}",
    ),
    (
        "preferences_load_failed",
        "Impossible de lire les préférences enregistrées, les valeurs par défaut sont utilisées\u{a0}: {error}",
    ),
    // Colours
    ("colour_white", "Blanc"),
    // Opening a picture
    (
        "open_unreadable",
        "Impossible de lire cette image\u{a0}: {reason}",
    ),
    (
        "open_nothing_piped",
        "Aucune image n’est arrivée par l’entrée standard. Envoyez-en une, par exemple\u{a0}: grim - | photogenic -",
    ),
    (
        "open_too_large",
        "Cette image est trop grande. Les limites sont 256 Mo et 200 millions de pixels.",
    ),
    (
        "open_not_a_picture",
        "Photogenic ne sait pas ouvrir ce fichier. Il lit les images PNG, JPEG et WebP.",
    ),
    (
        "open_damaged",
        "Cette image est abîmée et ne peut pas être ouverte.",
    ),
    // Capturing the screen
    (
        "capture_not_on_this_system",
        "Photogenic ne photographie pas encore l’écran sur ce système. Vous pouvez ouvrir ou coller une image pour l’annoter.",
    ),
    (
        "capture_no_wayland",
        "Il n’y a pas de bureau Wayland ici, donc pas d’écran à capturer. Vous pouvez ouvrir ou coller une image pour l’annoter.",
    ),
    (
        "capture_not_on_this_desktop",
        "Ce bureau ne laisse pas Photogenic lire l’écran. Cela marche sur Hyprland, Sway et niri. Ici, prenez l’image avec l’outil de votre bureau, puis ouvrez-la ou collez-la.",
    ),
    (
        "capture_timed_out",
        "Le bureau n’a pas envoyé l’image de l’écran à temps. Réessayez.",
    ),
    (
        "capture_refused",
        "Le bureau a refusé la capture\u{a0}: {reason}",
    ),
    // Copying, pasting and saving
    (
        "copy_not_on_this_desktop",
        "Ce bureau ne laisse pas Photogenic copier une image. Enregistrez-la à la place.",
    ),
    (
        "copy_timed_out",
        "L’image n’a pas pu être copiée\u{a0}: le bureau n’a pas répondu.",
    ),
    (
        "copy_failed",
        "L’image n’a pas pu être copiée\u{a0}: {reason}",
    ),
    (
        "paste_no_picture",
        "Il n’y a pas d’image à coller. Copiez d’abord une image, ou un fichier image.",
    ),
    (
        "paste_not_on_this_desktop",
        "Ce bureau ne laisse pas Photogenic lire le presse-papiers. Enregistrez l’image dans un fichier, puis ouvrez-le.",
    ),
    (
        "paste_timed_out",
        "Le programme qui détient l’image copiée n’a pas répondu.",
    ),
    (
        "paste_failed",
        "L’image n’a pas pu être collée\u{a0}: {reason}",
    ),
    (
        "save_failed",
        "L’image n’a pas pu être enregistrée dans {path}\u{a0}: {reason}",
    ),
    // Captures without the editor
    ("quick_done", "Image copiée, et enregistrée dans {path}"),
    (
        "quick_no_window",
        "Aucune fenêtre n’est utilisée sur l’écran. Pour capturer tout l’écran\u{a0}: photogenic screen --copy",
    ),
    (
        "quick_unknown_windows",
        "Ce bureau ne dit pas où sont ses fenêtres, on ne peut donc pas en capturer une. Cela marche sur Hyprland. Pour capturer tout l’écran\u{a0}: photogenic screen --copy",
    ),
    (
        "save_no_folder",
        "Ce système n’a pas de dossier pour les images, la capture n’a donc pas été enregistrée.",
    ),
];
