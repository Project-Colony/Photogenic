//! French. Same keys as en.rs, written as French rather than translated word
//! for word. A no-break space keeps each colon on the line of the word before
//! it.

pub(super) const STRINGS: &[(&str, &str)] = &[
    // Command line
    (
        "usage",
        "Utilisation\u{a0}: {bin} [COMMANDE | IMAGE | OPTION]\n\n\
         Sans commande, {name} ouvre une fenêtre avec les dernières captures.\n\n\
         Commandes\u{a0}:\n\
         \x20 region         Fige l’écran et laisse choisir ce qu’il faut capturer\n\
         \x20 window         Capture la fenêtre active (Hyprland)\n\
         \x20 screen         Capture l’écran actif\n\
         \x20 IMAGE          Ouvre un fichier PNG, JPEG ou WebP\n\
         \x20 -              Ouvre l’image envoyée sur l’entrée standard\n\n\
         Options\u{a0}:\n\
         \x20 --copy         Après une commande de capture\u{a0}: copie et enregistre, sans l’éditeur\n\
         \x20 -h, --help     Affiche cette aide et quitte\n\
         \x20 -V, --version  Affiche la version et quitte",
    ),
    ("unknown_argument", "Argument inconnu\u{a0}: {arg}"),
    // The window
    ("size", "{width} x {height}"),
    ("zoom", "{percent}\u{a0}%"),
    ("zoom_real", "Taille réelle"),
    ("zoom_fit", "Image entière"),
    (
        "no_window",
        "La fenêtre ne peut pas s’ouvrir\u{a0}: {reason}",
    ),
    ("opening", "Ouverture de l’image…"),
    ("copied", "Copié"),
    ("saved_to", "Enregistré dans {path}"),
    (
        "save_elsewhere",
        "Vous pouvez l’enregistrer ailleurs avec Ctrl+Maj+S.",
    ),
    (
        "still_finishing",
        "L’image est encore en train d’être copiée ou enregistrée. Fermez de nouveau pour partir sans attendre.",
    ),
    (
        "menu_exists",
        "Clic droit sur l’image\u{a0}: annuler, fermer, et la liste des touches.",
    ),
    (
        "finish_failed",
        "L’image n’a pas pu être terminée. Rien n’est perdu\u{a0}: recommencez, ou enregistrez-la sous un autre nom.",
    ),
    (
        "folder_unreachable",
        "Le dossier {path} ne peut pas être ouvert. {reason}",
    ),
    (
        "folder_not_shown",
        "Aucun programme n’a pu montrer le dossier {path}. Ouvrez-le depuis votre gestionnaire de fichiers.",
    ),
    (
        "cause_full",
        "Le disque est plein. Libérez de la place, puis réessayez.",
    ),
    (
        "cause_refused",
        "Vous n’avez pas le droit d’utiliser cet endroit. Choisissez-en un autre, ou changez ses permissions.",
    ),
    (
        "cause_read_only",
        "Ce disque peut seulement être lu. Choisissez un autre endroit.",
    ),
    (
        "cause_missing",
        "Il n’y a plus rien à cet endroit. Vérifiez que son disque est branché.",
    ),
    (
        "cause_not_a_folder",
        "Un fichier porte le nom du dossier. Renommez-le, ou choisissez un autre endroit.",
    ),
    (
        "cause_name",
        "Le nom est trop long, ou contient un caractère refusé. Choisissez-en un autre.",
    ),
    (
        "cause_unknown",
        "Le système n’a pas donné de raison habituelle. Le détail est dans le journal, voir Préférences, À propos.",
    ),
    ("keys_are_there", "F1\u{a0}: toutes les touches"),
    ("photo_open", "Ouvrir"),
    // Keys, as they are written on a keyboard
    ("key_enter", "Entrée"),
    ("key_escape", "Échap"),
    ("key_space", "Espace"),
    ("key_delete", "Suppr"),
    ("key_shift", "Maj"),
    ("key_tab", "Tab"),
    ("key_arrows", "Flèches"),
    ("key_wheel", "molette"),
    ("key_middle", "Bouton du milieu"),
    ("key_right_click", "Clic droit"),
    ("key_plus_minus", "plus, moins"),
    ("key_f1", "F1"),
    ("key_thickness", "Maj+Page haut/bas"),
    ("key_comma", ","),
    ("key_zero", "0"),
    ("key_one", "1"),
    ("key_c", "C"),
    ("key_m", "M"),
    ("key_o", "O"),
    ("key_s", "S"),
    ("key_v", "V"),
    ("key_w", "W"),
    ("key_z", "Z"),
    // The bar
    ("tool_move", "Déplacer"),
    ("tool_arrow", "Flèche"),
    ("tool_rectangle", "Rectangle"),
    ("tool_text", "Texte"),
    ("tool_number", "Numéro"),
    ("tool_mask", "Masquer"),
    ("tool_crop", "Recadrer"),
    ("text_ends", "Échap ou un clic à côté pour finir"),
    ("colours", "Couleur et épaisseur"),
    (
        "colours_more",
        "en cours. Cliquez pour les autres couleurs et l’épaisseur",
    ),
    ("thickness_fine", "Fin"),
    ("thickness_medium", "Moyen"),
    ("thickness_thick", "Épais"),
    (
        "done_copies_and_saves",
        "Copier, enregistrer et fermer. Clic droit pour plus",
    ),
    ("done_copies", "Copier et fermer. Clic droit pour plus"),
    ("done_keeps_the_crop", "Garder ce recadrage, puis continuer"),
    ("ending_copy", "Copier sans fermer"),
    ("ending_save", "Enregistrer sans fermer"),
    ("ending_save_as", "Enregistrer sous…"),
    // Choosing a region
    ("choice_drag", "Glisser"),
    ("choice_region", "une zone"),
    ("choice_click", "Clic"),
    ("choice_window", "une fenêtre"),
    ("choice_screen", "tout l’écran"),
    ("choice_next_screen", "l’autre écran"),
    ("choice_cancel", "annuler"),
    (
        "choice_no_window",
        "Aucune fenêtre active sur cet écran. Choisissez ce qu’il faut capturer.",
    ),
    (
        "choice_unknown_windows",
        "Ce bureau ne dit pas où sont ses fenêtres. Dessinez plutôt une zone.",
    ),
    // Leaving unfinished work
    ("question_close", "Fermer sans rien garder\u{a0}?"),
    (
        "question_replace",
        "Ouvrir une autre image sans garder celle-ci\u{a0}?",
    ),
    (
        "question_detail",
        "Ce que vous avez dessiné n’est ni copié ni enregistré.",
    ),
    ("question_copy_and_save", "Copier et enregistrer"),
    ("question_copy_save_close", "Copier, enregistrer et fermer"),
    ("question_copy_close", "Copier et fermer"),
    ("question_copy", "Copier"),
    ("question_close_anyway", "Fermer sans garder"),
    ("question_replace_anyway", "Ouvrir sans garder"),
    ("question_back", "Continuer à dessiner"),
    // Help
    ("help_title", "Touches"),
    ("help_draw", "Dessiner"),
    ("help_end", "Terminer"),
    ("help_view", "Voir"),
    ("help_program", "Fenêtre"),
    ("help_choice", "Choisir ce qu’il faut capturer"),
    ("help_menu", "le menu\u{a0}: annuler, effacer, fermer"),
    ("help_close", "fermer"),
    ("help_keys", "les touches"),
    ("help_zoom_middle", "agrandir, réduire"),
    ("help_choice_arrows", "montrer et déplacer un pointeur"),
    (
        "help_choice_space",
        "poser un coin de la zone, puis l’autre",
    ),
    ("help_choice_tab", "la fenêtre suivante"),
    ("menu_undo", "Annuler"),
    ("menu_redo", "Rétablir"),
    ("menu_delete", "Effacer"),
    ("help_tools", "les outils, dans l’ordre de la barre"),
    ("help_done", "terminer\u{a0}: copier, enregistrer et fermer"),
    ("help_copy", "copier sans fermer"),
    ("help_save", "enregistrer sans fermer"),
    ("help_save_as", "enregistrer sous un nom"),
    ("help_undo", "annuler, sans limite"),
    ("help_redo", "rétablir"),
    (
        "help_arrows",
        "déplacer ce qui est choisi, ou montrer et déplacer un pointeur",
    ),
    ("help_space", "cliquer à l’endroit du pointeur du clavier"),
    ("help_delete", "effacer ce qui est choisi"),
    (
        "help_shift",
        "flèche rectiligne, carré, déplacement plus rapide au clavier",
    ),
    ("help_thickness", "plus épais, plus fin"),
    ("help_zoom", "zoomer au pointeur"),
    ("help_fit", "image entière, taille réelle"),
    ("help_pan", "déplacer une grande image"),
    (
        "help_hide",
        "maintenir pour ne voir que l’image, et dessiner partout",
    ),
    ("help_tab", "aller au bouton suivant"),
    ("help_escape", "finir un texte, désélectionner, fermer"),
    ("help_full", "plein écran, ou fenêtre"),
    // The window without a picture
    ("home_capture", "Faire une capture"),
    ("home_open", "Ouvrir une image"),
    ("home_paste", "Coller une image"),
    (
        "welcome_title",
        "Mettre Photogenic sur la touche Impr écran",
    ),
    (
        "welcome_detail",
        "Collez ces lignes à la fin de {path}, puis appuyez sur Impr écran. Photogenic ne modifie pas ce fichier lui-même.",
    ),
    (
        "welcome_detail_sway",
        "Collez ceci à la fin de {path}, rechargez Sway, puis appuyez sur Impr écran. Photogenic ne modifie pas ce fichier lui-même.",
    ),
    (
        "welcome_detail_niri",
        "Collez ceci dans le bloc binds de {path}, à la place de ce qui commence par Print, puis appuyez sur Impr écran. Photogenic ne modifie pas ce fichier lui-même.",
    ),
    (
        "welcome_detail_other",
        "Dans les raccourcis clavier de votre bureau, donnez cette commande à la touche Impr écran.",
    ),
    ("welcome_close", "Plus tard"),
    ("welcome_done", "Terminé"),
    ("welcome_others", "Autres touches"),
    ("home_no_photos", "Vos captures apparaîtront ici"),
    ("welcome_link", "Mettre Photogenic sur la touche Impr écran"),
    ("shortcuts_copy", "Copier ces lignes"),
    ("shortcuts_copied", "Lignes copiées"),
    // The dialogs of the system
    ("dialog_open", "Ouvrir une image"),
    ("dialog_pictures", "Images"),
    ("dialog_save", "Enregistrer l’image"),
    ("dialog_folder", "Dossier des captures"),
    // Preferences: captures and keys
    ("preferences_cat_captures", "Captures"),
    (
        "captures_desc",
        "Ce qui est capturé, et où vont les fichiers.",
    ),
    ("folder_title", "Dossier"),
    ("folder_pick", "Choisir un autre dossier"),
    ("folder_show", "Ouvrir ce dossier"),
    ("folder_usual", "Dossier habituel"),
    ("captures_keep", "Enregistrer un fichier de chaque capture"),
    (
        "captures_keep_desc",
        "Le bouton Terminer copie l’image et crée un fichier PNG. Sinon, elle est seulement copiée.",
    ),
    (
        "captures_pointer",
        "Montrer le pointeur de la souris dans les captures",
    ),
    (
        "captures_pointer_desc",
        "Il fait alors partie de l’image et ne peut pas être déplacé.",
    ),
    ("captures_last", "Montrer les dernières captures"),
    (
        "captures_last_desc",
        "En photos dans le coin de la fenêtre. À désactiver si vous partagez votre écran.",
    ),
    ("preferences_cat_keys", "Touches"),
    (
        "shortcuts_desc",
        "Les touches de capture de votre bureau, et celles de l’éditeur.",
    ),
    ("shortcuts_capture", "Touches de capture"),
    (
        "shortcuts_capture_desc",
        "Impr écran capture une zone. Avec Maj, la zone est copiée sans l’éditeur, avec Ctrl c’est tout l’écran.",
    ),
    (
        "shortcuts_capture_window",
        "Avec Alt, c’est la fenêtre active.",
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
        "Captures d’écran avec un éditeur d’annotations.",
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
        "Les préférences n’ont pas pu être enregistrées. {reason}",
    ),
    (
        "preferences_load_failed",
        "Les préférences enregistrées sont illisibles, celles d’origine sont utilisées. Votre fichier reste tel quel tant que vous ne changez rien ici.",
    ),
    // Colours
    ("colour_white", "Blanc"),
    // Opening a picture
    (
        "open_unreadable",
        "Cette image ne peut pas être lue. {reason}",
    ),
    (
        "open_nothing_piped",
        "Aucune image n’est arrivée par l’entrée standard. Envoyez-en une, par exemple\u{a0}: grim - | {program} -",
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
        "Le bureau a refusé la capture. Réessayez. Le détail est dans le journal, voir Préférences, À propos.",
    ),
    (
        "capture_no_start",
        "La capture n’a pas pu démarrer. Relancez Photogenic depuis votre menu, puis réessayez.",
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
        "L’image n’a pas pu être copiée. Réessayez, ou enregistrez-la.",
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
        "L’image n’a pas pu être collée. Copiez-la de nouveau, ou enregistrez-la dans un fichier et ouvrez-le.",
    ),
    (
        "save_failed",
        "L’image n’a pas pu être enregistrée dans {path}. {reason}",
    ),
    // Captures without the editor
    ("quick_done", "Image copiée, et enregistrée dans {path}"),
    (
        "quick_no_window",
        "Aucune fenêtre active sur l’écran. Pour capturer tout l’écran\u{a0}: {command}",
    ),
    (
        "quick_unknown_windows",
        "Ce bureau ne dit pas où sont ses fenêtres, on ne peut donc pas en capturer une. Cela marche sur Hyprland. Pour capturer tout l’écran\u{a0}: {command}",
    ),
    (
        "save_no_folder",
        "Ce système n’a pas de dossier pour les images, la capture n’a donc pas été enregistrée.",
    ),
];
