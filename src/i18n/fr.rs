//! French. Same keys as en.rs, written as French rather than translated word
//! for word. A no-break space keeps each colon on the line of the word before
//! it.

pub(super) const STRINGS: &[(&str, &str)] = &[
    // Command line
    (
        "usage",
        "Utilisation\u{a0}: {bin} [COMMANDE [OPTION]... | IMAGE]\n\n\
         Sans commande, {name} pose toutes vos captures sur une table.\n\n\
         Commandes\u{a0}:\n\
         \x20 region            Fige les écrans et laisse choisir ce qu’il faut capturer\n\
         \x20 window            Capture la fenêtre active (Hyprland)\n\
         \x20 screen            Capture l’écran actif\n\
         \x20 again             Capture au même endroit que la dernière fois\n\
         \x20 scroll            Capture une zone que vous faites défiler. Relancée, elle termine\n\
         \x20 IMAGE             Ouvre un fichier PNG, JPEG ou WebP\n\
         \x20 -                 Ouvre l’image envoyée sur l’entrée standard\n\n\
         Comment la capture est faite\u{a0}:\n\
         \x20 --delay SECONDES  Attend d’abord de 1 à 60 secondes\n\
         \x20 --cursor          Montre le pointeur de la souris dans l’image\n\
         \x20 --alone           Avec window\u{a0}: sans ce qui la couvre, telle qu’elle est maintenant\n\
         \x20 --transparent     Avec --alone\u{a0}: garde la transparence de la fenêtre\n\n\
         Où elle va. Avec une de ces options, l’éditeur ne s’ouvre pas\u{a0}:\n\
         \x20 --copy            La copie, et l’enregistre selon les Préférences\n\
         \x20 --output FICHIER  L’enregistre sous ce nom, qui ne doit pas encore exister\n\
         \x20 --stdout          Écrit le PNG sur la sortie standard\n\n\
         Autres options\u{a0}:\n\
         \x20 --json            Affiche ce qui a été fait\u{a0}: fichier, taille, écran, programme.\n\
         \x20                   Seule, elle ouvre quand même l’éditeur\n\
         \x20 -h, --help        Affiche cette aide et quitte\n\
         \x20 -V, --version     Affiche la version et quitte\n\n\
         Code de sortie\u{a0}: 0 terminé, 1 échec, 2 mauvais usage, 3 annulé.",
    ),
    ("see_help", "Toutes les commandes\u{a0}: {bin} --help"),
    ("unknown_argument", "Argument inconnu\u{a0}: {arg}"),
    (
        "capture_in_progress",
        "Une autre capture est en cours. Un compte à rebours s’arrête, une page qui défile se termine là.",
    ),
    (
        "pipe_failed",
        "Le programme qui a demandé l’image ne l’a pas lue. {reason}",
    ),
    (
        "output_taken",
        "{path} existe déjà. Photogenic ne remplace jamais un fichier\u{a0}: choisissez un autre nom, ou déplacez celui-ci.",
    ),
    (
        "delay_needs_seconds",
        "--delay a besoin d’un nombre de secondes, de 1 à 60.",
    ),
    (
        "output_needs_a_file",
        "--output a besoin du nom d’un fichier, par exemple\u{a0}: --output capture.png",
    ),
    ("option_needs", "{a} ne va qu’avec {b}."),
    ("options_against", "{a} et {b} ne vont pas ensemble."),
    // The window
    ("size", "{width} x {height}"),
    ("zoom", "{percent}\u{a0}%"),
    ("zoom_real", "Taille réelle"),
    ("zoom_fit", "Image entière"),
    (
        "no_window",
        "La fenêtre ne peut pas s’ouvrir\u{a0}: {reason}",
    ),
    (
        "no_desktop",
        "Il n’y a pas de bureau ici, donc la fenêtre ne peut pas s’ouvrir.",
    ),
    ("opening", "Ouverture de l’image…"),
    ("copied", "Copié"),
    ("colour_copied", "{colour} copié"),
    ("file_copied", "Fichier copié\u{a0}: {path}"),
    ("saved_to", "Enregistré dans {path}"),
    (
        "save_elsewhere",
        "Vous pouvez l’enregistrer ailleurs avec {keys}.",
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
        "cause_no_folder",
        "Ce dossier n’existe pas. Vérifiez son nom, ou créez-le d’abord.",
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
    ("photo_change", "Ouvrir et modifier"),
    ("photo_or_keep", ", ou P pour la garder à l’écran"),
    ("photo_unfinished", "Travail non terminé"),
    ("photo_resume", "Le reprendre"),
    ("photos_all", "Toutes les photos"),
    ("photo_one", "{count} photo, {size}"),
    ("photos", "{count} photos, {size}"),
    ("photo_keep", "Garder à l’écran, ou l’en retirer"),
    ("photo_bin", "Mettre à la corbeille"),
    ("table_search", "Chercher une date ou un nom"),
    ("table_search_keys", "ou tapez directement"),
    ("table_search_example", "12/11, novembre, firefox"),
    (
        "table_nothing_found",
        "aucune photo à cette date ou de ce nom",
    ),
    ("table_found", "{place} sur {count}"),
    ("table_let_go", "Ne rien choisir"),
    (
        "table_unreadable",
        "La liste des photos n’a pas pu être lue. Fermez cette fenêtre et rouvrez-la.",
    ),
    ("files_copied", "{count} fichiers copiés"),
    (
        "work_not_finished",
        "Ce travail n’est pas terminé, il n’a donc pas encore de fichier. Ouvrez-le, puis enregistrez-le.",
    ),
    (
        "work_newer",
        "Ce travail vient d’une version plus récente de Photogenic. Ouvrez-le avec celle-là.",
    ),
    (
        "work_damaged",
        "Ce travail non terminé est abîmé et ne s’ouvre pas. Il a été retiré.",
    ),
    (
        "negative_changed",
        "Un autre programme a modifié cette photo depuis vos annotations. Elles font maintenant partie de l’image.",
    ),
    (
        "negative_partly",
        "Une partie de vos annotations est maintenant dans l’image elle-même, car un masque ou le recadrage la coupait. Le reste se modifie encore.",
    ),
    (
        "negative_flat",
        "Vos annotations sont dans l’image elle-même, car un masque ou le recadrage les coupait. Elles ne se modifient plus.",
    ),
    (
        "negative_newer",
        "Cette photo a été annotée avec une version plus récente de Photogenic. Ici, les annotations font partie de l’image.",
    ),
    (
        "negative_damaged",
        "Vos annotations sur cette photo ne peuvent plus être modifiées\u{a0}: le fichier qui les gardait est abîmé. La photo elle-même est intacte.",
    ),
    // The bin
    ("bin_one", "Mettre cette photo à la corbeille\u{a0}?"),
    ("bin_several", "Mettre {count} photos à la corbeille\u{a0}?"),
    (
        "bin_detail_one",
        "{size}. La corbeille de votre système la garde jusqu’à ce que vous la vidiez.",
    ),
    (
        "bin_detail",
        "{size} en tout. La corbeille de votre système les garde jusqu’à ce que vous la vidiez.",
    ),
    (
        "bin_work",
        "Un travail non terminé n’a pas de fichier, la corbeille ne peut donc pas le garder\u{a0}: il sera effacé.",
    ),
    ("bin_keep", "Garder"),
    ("binned_one", "À la corbeille."),
    ("binned", "{count} photos à la corbeille."),
    ("binned_undo", "{keys} pour annuler."),
    ("back_one", "La photo est revenue."),
    ("back", "{count} photos sont revenues."),
    (
        "put_back_elsewhere",
        "Sur ce système, les photos reviennent depuis la corbeille elle-même\u{a0}: ouvrez-la et choisissez Restaurer.",
    ),
    (
        "bin_failed",
        "{path} n’a pas pu aller à la corbeille. {reason}",
    ),
    (
        "put_back_failed",
        "{path} n’a pas pu revenir à sa place. {reason}",
    ),
    (
        "cause_no_bin",
        "Son disque n’a pas de corbeille. Si vous ne voulez vraiment plus du fichier, supprimez-le avec votre gestionnaire de fichiers.",
    ),
    ("and_more", "et {count} de plus"),
    // An earlier photo without the mask
    (
        "first_title",
        "La première photo montre encore ce que vous avez masqué",
    ),
    (
        "first_copy_title",
        "Une copie sans le masque existe peut-être encore",
    ),
    (
        "first_copy_only",
        "Vous avez copié l’image avant de la masquer. Un historique du presse-papiers a pu garder cette copie. Photogenic n’y touche pas.",
    ),
    (
        "first_waits",
        "La première photo est toujours à sa place. Photogenic vous le redemandera quand vous terminerez.",
    ),
    (
        "first_file",
        "Ce fichier a été enregistré avant le masque, et tout le monde peut le lire\u{a0}:",
    ),
    (
        "first_files",
        "Ces fichiers ont été enregistrés avant le masque, et tout le monde peut les lire\u{a0}:",
    ),
    (
        "first_history",
        "Si vous avez un historique du presse-papiers, regardez-y aussi\u{a0}: il a pu garder une copie plus ancienne. Photogenic n’y touche pas.",
    ),
    (
        "first_copied",
        "Vous avez aussi copié l’image avant de la masquer. Un historique du presse-papiers a pu garder cette copie. Photogenic n’y touche pas.",
    ),
    ("first_bin_done", "Terminer, et jeter la première"),
    ("first_keep_done", "Terminer, et garder la première"),
    ("first_bin", "Jeter la première"),
    ("first_keep", "Garder la première"),
    (
        "firsts_title",
        "Les premières photos montrent encore ce que vous avez masqué",
    ),
    ("firsts_bin_done", "Terminer, et jeter les premières"),
    ("firsts_keep_done", "Terminer, et garder les premières"),
    ("firsts_bin", "Jeter les premières"),
    ("firsts_keep", "Garder les premières"),
    ("first_done", "Terminer"),
    ("first_close", "Continuer"),
    // Kept on the screen
    (
        "pin_shown",
        "À l’écran. La molette change sa taille, un clic du milieu la retire.",
    ),
    (
        "pin_shown_behind",
        "À l’écran, sous cette fenêtre. Vous la verrez une fois celle-ci fermée.",
    ),
    (
        "pin_shown_several",
        "À l’écran. La molette change la taille d’une photo, un clic du milieu la retire.",
    ),
    (
        "pin_shown_behind_several",
        "À l’écran, sous cette fenêtre. Vous les verrez une fois celle-ci fermée.",
    ),
    ("pin_taken_away", "Retirée de l’écran."),
    ("pin_taken_away_several", "Retirées de l’écran."),
    (
        "pin_full",
        "Au plus {most} photos restent à l’écran. Choisissez-en moins, ou retirez-en d’abord.",
    ),
    (
        "pin_not_here",
        "Ce bureau n’a pas de place pour une photo au-dessus des fenêtres. Cela marche sur Hyprland, Sway et niri.",
    ),
    (
        "pin_unreadable",
        "Cette photo ne s’ouvre plus. Vérifiez que son fichier est toujours là.",
    ),
    (
        "pin_unreadable_one",
        "Une de ces photos ne s’ouvre plus. Vérifiez que son fichier est toujours là.",
    ),
    (
        "pin_failed",
        "La photo n’a pas pu être montrée à l’écran. Réessayez.",
    ),
    // Sent as a photo
    ("ending_photo", "Envoyer comme photo…"),
    ("photo_caption", "Une légende, ou rien"),
    ("photo_send", "Copier et terminer"),
    (
        "photo_sent_and_saved",
        "Entrée copie cette photo, et l’enregistre à côté de l’image simple.",
    ),
    (
        "photo_sent",
        "Entrée copie cette photo. Rien n’est enregistré.",
    ),
    // Dates and sizes
    ("month_1", "janvier"),
    ("month_2", "février"),
    ("month_3", "mars"),
    ("month_4", "avril"),
    ("month_5", "mai"),
    ("month_6", "juin"),
    ("month_7", "juillet"),
    ("month_8", "août"),
    ("month_9", "septembre"),
    ("month_10", "octobre"),
    ("month_11", "novembre"),
    ("month_12", "décembre"),
    ("weekday_1", "lundi"),
    ("weekday_2", "mardi"),
    ("weekday_3", "mercredi"),
    ("weekday_4", "jeudi"),
    ("weekday_5", "vendredi"),
    ("weekday_6", "samedi"),
    ("weekday_7", "dimanche"),
    ("unit_kilo", "{value} Ko"),
    ("unit_mega", "{value} Mo"),
    ("unit_giga", "{value} Go"),
    // Keys, as they are written on a keyboard
    ("key_enter", "Entrée"),
    ("key_alt_enter", "Alt+Entrée"),
    ("key_g", "G"),
    ("key_p", "P"),
    ("key_p_on_photo", "P sur une photo"),
    ("key_n", "N"),
    ("key_f", "F"),
    ("key_pages", "Page haut, bas"),
    ("key_ends", "Début, Fin"),
    ("key_pages_ends", "Pages, Début, Fin"),
    ("key_type", "Lettres, chiffres"),
    ("key_escape", "Échap"),
    ("key_space", "Espace"),
    ("key_delete", "Suppr"),
    ("key_shift", "Maj"),
    ("key_digits", "0 - 9"),
    ("key_alt", "Alt"),
    ("key_tab", "Tab"),
    ("key_arrows", "Flèches"),
    ("key_wheel", "molette"),
    ("key_middle", "Bouton du milieu"),
    ("key_right_click", "Clic droit"),
    ("key_double_click", "Double clic"),
    ("key_click", "Clic"),
    ("key_a_click", "clic"),
    ("key_same", "La même touche"),
    ("key_badge", "Tirer d’un numéro"),
    ("key_click_badge", "Clic dessus"),
    ("key_wheel_over", "Molette dessus"),
    ("key_order", "Page haut/bas"),
    ("key_page_up", "Page haut"),
    ("key_page_down", "Page bas"),
    ("key_up", "Haut"),
    ("key_down", "Bas"),
    ("key_plus_minus", "plus, moins"),
    ("key_f1", "F1"),
    ("key_thickness", "Maj+Page haut/bas"),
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
    ("key_shift_w", "Maj+W"),
    ("key_z", "Z"),
    // The bar
    ("tool_move", "Déplacer"),
    ("tool_arrow", "Flèche"),
    ("tool_rectangle", "Rectangle"),
    ("tool_text", "Texte"),
    ("tool_number", "Numéro"),
    ("tool_mask", "Masquer"),
    ("tool_crop", "Recadrer"),
    ("tool_more", "Appuyer encore\u{a0}: variantes"),
    ("arrow_both", "Flèche à deux pointes"),
    ("arrow_line", "Ligne"),
    ("area_full", "Rectangle plein"),
    ("area_ellipse", "Ellipse"),
    ("area_highlight", "Surligneur"),
    (
        "area_highlight_white",
        "Surligneur (jaune à la place du blanc)",
    ),
    ("area_spotlight", "Projecteur\u{a0}: le reste est assombri"),
    ("area_call_out", "Détail agrandi"),
    ("text_outline", "Texte avec contour"),
    ("text_plain", "Texte simple"),
    ("text_pill", "Texte sur fond de couleur"),
    (
        "count_digits",
        "1, 2, 3\u{a0}: un numéro retiré ne laisse pas de trou",
    ),
    ("count_small", "a, b, c"),
    ("count_capital", "A, B, C"),
    ("count_fixed", "Fixes\u{a0}: chacun garde son numéro"),
    ("mask_squares", "Carrés inventés"),
    ("mask_block", "Bloc de couleur"),
    ("crop_band", "Couper une bande"),
    (
        "tear_shown",
        "Une ligne déchirée montre la coupure\u{a0}: la cacher",
    ),
    ("tear_hidden", "Montrer la coupure par une ligne déchirée"),
    ("cut_rows", "{count} px de moins en hauteur"),
    ("cut_columns", "{count} px de moins en largeur"),
    (
        "cut_how",
        "Glissez à travers l’image\u{a0}: ce que vous parcourez s’en va et les deux moitiés se rejoignent. Un clic sur une jointure remet la bande.",
    ),
    ("number_less", "Numéro plus petit"),
    ("number_more", "Numéro plus grand"),
    ("copy_smaller", "Copie plus petite"),
    ("copy_larger", "Copie plus grande"),
    ("times", "x {times}"),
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
    (
        "done_copies_and_saves_back",
        "Copier, enregistrer et revenir aux photos. Clic droit pour plus",
    ),
    (
        "done_copies_back",
        "Copier et revenir aux photos. Clic droit pour plus",
    ),
    ("done_keeps_the_crop", "Garder ce recadrage, puis continuer"),
    ("ending_copy", "Copier sans fermer"),
    ("ending_copy_file", "Copier comme un fichier"),
    ("ending_save", "Enregistrer sans fermer"),
    ("ending_save_as", "Enregistrer sous…"),
    // Choosing a region
    ("choice_drag", "Glisser"),
    ("choice_region", "une zone"),
    ("choice_click", "Clic"),
    ("choice_window", "une fenêtre"),
    (
        "choice_click_to_end",
        "La fenêtre vient de s’ouvrir et a relâché le bouton. Cliquez où la zone se termine.",
    ),
    ("choice_alone", "cette fenêtre seule"),
    ("choice_later", "dans 3 secondes"),
    ("scroll_title", "Défilement"),
    ("scroll_what", "choisissez ce qui va défiler"),
    ("scroll_on", "une page à faire défiler"),
    ("scroll_off", "une capture ordinaire"),
    ("scroll_start", "Faites défiler la page, à votre rythme."),
    (
        "scroll_going",
        "Continuez jusqu’au bout. Repasser sur une partie n’ajoute rien.",
    ),
    (
        "scroll_lost",
        "Trop vite. Revenez un peu en arrière, puis continuez.",
    ),
    (
        "scroll_gap",
        "Il manque un morceau. Repassez dessus pour combler le trou.",
    ),
    ("scroll_done", "Terminer"),
    ("scroll_cancel", "Annuler"),
    (
        "scroll_sure",
        "Abandonner cette page\u{a0}? Rien n’en est enregistré.",
    ),
    ("scroll_drop", "Abandonner"),
    ("scroll_keep", "Continuer"),
    ("scroll_begin", "Commencer"),
    ("scroll_alone_title", "Cette zone remplit l’écran"),
    (
        "scroll_alone",
        "Rien ne peut s’afficher à côté. Faites défiler la page, puis appuyez sur une touche de capture de Photogenic pour terminer. Cette commande le fait aussi\u{a0}: {command}",
    ),
    (
        "scroll_one_screen",
        "Ce qui défile doit être sur un seul écran. Choisissez de nouveau.",
    ),
    (
        "scroll_too_small",
        "C’est trop petit pour suivre une page. Choisissez une zone plus grande.",
    ),
    (
        "scroll_turned",
        "Cet écran est pivoté, Photogenic ne sait pas y suivre une page. Choisissez un autre écran, ou appuyez sur S pour une capture ordinaire.",
    ),
    (
        "scroll_has_gaps",
        "Les bandes rayées sont des morceaux de la page passés trop vite. Ce qu’elles séparent n’est pas toujours dans l’ordre.",
    ),
    ("scroll_cut_them", "L’outil Recadrer peut les couper."),
    (
        "scroll_full",
        "L’image a atteint la plus grande taille, 40\u{a0}000 pixels ou 200 millions en tout\u{a0}: la capture s’est arrêtée.",
    ),
    (
        "scroll_cut_short",
        "L’écran ne répond plus. Voici la page jusque-là.",
    ),
    ("choice_screen", "tout l’écran"),
    ("choice_again", "la même que la dernière fois"),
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
    ("countdown_stop", "Échap ou clic ici pour arrêter"),
    (
        "alone_is_now",
        "Cette fenêtre a été capturée maintenant, et non quand la touche a été pressée.",
    ),
    (
        "alone_no_window",
        "Pointez d’abord une fenêtre, ou éclairez-en une avec Tab.",
    ),
    (
        "again_changed",
        "L’écran de la dernière capture n’est plus là, ou a une autre résolution. Choisissez ce qu’il faut capturer.",
    ),
    (
        "again_none",
        "Il n’y a pas encore de dernière capture. Choisissez ce qu’il faut capturer.",
    ),
    (
        "size_refused",
        "Tapez une taille jusqu’à {width}x{height}, ou des proportions comme 16:9. Laissez vide pour une taille libre.",
    ),
    ("size_field", "Taper une taille"),
    (
        "choice_other_scale",
        "Une zone ne peut pas continuer sur un écran d’une autre échelle\u{a0}: un des deux côtés serait flou.",
    ),
    // Leaving unfinished work
    ("question_close", "Fermer sans rien garder\u{a0}?"),
    (
        "question_replace",
        "Ouvrir une autre image sans garder celle-ci\u{a0}?",
    ),
    (
        "question_table",
        "Revenir aux photos sans rien garder\u{a0}?",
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
    ("question_table_anyway", "Revenir sans garder"),
    ("question_back", "Continuer à dessiner"),
    // Help
    ("help_title", "Touches"),
    ("help_draw", "Dessiner"),
    ("help_select", "Modifier"),
    ("help_end", "Terminer"),
    ("help_view", "Voir"),
    ("help_program", "Fenêtre"),
    ("help_choice", "Choisir ce qu’il faut capturer"),
    ("help_adjust", "Ajuster la zone"),
    ("help_take", "Prendre autre chose"),
    ("help_menu", "le menu de l’image et de l’objet"),
    ("help_close", "fermer"),
    ("help_keys", "les touches"),
    ("help_zoom_middle", "agrandir, réduire"),
    ("help_choice_arrows", "montrer et déplacer un pointeur"),
    (
        "help_choice_space",
        "poser un coin de la zone, puis l’autre",
    ),
    ("help_choice_tab", "la fenêtre suivante"),
    ("help_choice_far", "la même chose, dix pixels à la fois"),
    ("help_cross", "Sans souris"),
    (
        "help_choice_later",
        "choisir de nouveau dans 3 secondes, pour ouvrir un menu avant",
    ),
    ("help_choice_again", "la zone de la dernière capture"),
    (
        "help_choice_scroll",
        "capturer une page que vous faites défiler, puis choisir où elle est",
    ),
    ("help_pages", "parcourir une longue image"),
    ("help_choice_colour", "copier la couleur sous le pointeur"),
    ("help_choice_size", "taper une taille, 1280x720 ou 16:9"),
    (
        "help_choice_carry",
        "pendant le geste, déplacer toute la zone",
    ),
    ("help_choice_alt", "ne pas coller aux bords des fenêtres"),
    ("help_choice_shift", "un carré"),
    ("help_choice_glass", "la même, avec sa transparence"),
    (
        "help_choice_alone",
        "cette fenêtre seule, sans ce qui la couvre, telle qu’elle est maintenant",
    ),
    ("menu_undo", "Annuler"),
    ("menu_redo", "Rétablir"),
    ("menu_duplicate", "Dupliquer"),
    ("menu_forward", "Mettre devant"),
    ("menu_back", "Mettre derrière"),
    ("menu_delete", "Effacer"),
    ("help_tools", "les outils de la barre"),
    (
        "help_variants",
        "les variantes de l’outil. Puis la touche ou les flèches",
    ),
    ("help_alt", "un rectangle depuis son milieu"),
    (
        "help_double_click",
        "reprendre un texte, retourner une flèche",
    ),
    ("help_badge", "une flèche qui lui reste attachée"),
    ("help_click_badge", "continuer sa série"),
    (
        "help_wheel",
        "la valeur d’un numéro, la taille d’un détail agrandi",
    ),
    (
        "help_select_more",
        "avec l’outil Déplacer, choisir plusieurs objets",
    ),
    ("help_select_all", "tout choisir"),
    ("help_duplicate", "dupliquer"),
    ("help_order", "mettre devant, mettre derrière"),
    ("help_done", "terminer\u{a0}: copier, enregistrer et fermer"),
    (
        "help_as_photo",
        "terminer, dans un cadre blanc avec une légende",
    ),
    ("help_find", "Trouver"),
    ("help_choose", "Choisir"),
    ("help_photos", "Photos"),
    ("help_table_arrows", "aller de photo en photo"),
    ("help_table_pages", "l’écran de photos suivant"),
    ("help_table_ends", "la plus récente, la plus ancienne"),
    (
        "help_table_type",
        "aller à une date ou à une partie d’un nom\u{a0}: 12/11, firefox",
    ),
    (
        "help_table_search",
        "la même chose, aussi quand une photo est choisie",
    ),
    ("help_table_space", "choisir la photo, ou non"),
    (
        "help_table_more",
        "en choisir une de plus, ou toutes jusque-là",
    ),
    ("help_table_extend", "choisir les suivantes"),
    (
        "help_table_escape",
        "ne rien choisir, puis revenir ou fermer",
    ),
    ("help_table_open", "ouvrir"),
    (
        "help_table_copy",
        "copier l’image, ou les fichiers s’il y en a plusieurs",
    ),
    ("help_table_copy_files", "copier les fichiers"),
    ("help_table_back", "remettre ce qui est allé à la corbeille"),
    ("help_table_bin", "mettre à la corbeille"),
    ("help_capture", "faire une capture"),
    ("help_keep", "garder à l’écran, ou en retirer"),
    ("help_album", "toutes les photos"),
    ("help_open", "ouvrir une image"),
    ("help_paste", "coller une image"),
    ("help_preferences", "les préférences"),
    ("help_copy", "copier sans fermer"),
    ("help_copy_file", "enregistrer, puis copier le fichier"),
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
        "flèche rectiligne, carré, nouvelle série de numéros, flèches du clavier plus rapides",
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
        "En photos dans le coin de la fenêtre, et toutes au lancement. À désactiver si vous partagez votre écran.",
    ),
    (
        "captures_program_desc",
        "Le nom du fichier se termine par le programme capturé, par exemple photogenic-2026-12-23-101500-firefox.png. Le titre de la fenêtre n’est jamais utilisé.",
    ),
    (
        "captures_program",
        "Nommer les fichiers d’après le programme",
    ),
    (
        "drawing_edges",
        "Bord fin autour de ce qui ne se verrait pas",
    ),
    (
        "drawing_edges_desc",
        "Une flèche blanche sur une page blanche reçoit un bord sombre, une forme sur sa propre couleur aussi.",
    ),
    (
        "drawing_tears",
        "Ligne déchirée là où une bande a été coupée",
    ),
    (
        "drawing_tears_desc",
        "Qui voit l’image sait qu’il manque quelque chose à cet endroit.",
    ),
    ("others_title", "Autres dossiers sur la table"),
    (
        "others_desc",
        "Leurs images apparaissent avec les vôtres, là où elles sont. Photogenic ne touche à un dossier que si vous mettez une photo à la corbeille.",
    ),
    ("others_add", "Ajouter un dossier"),
    ("others_remove", "Retirer de la table"),
    (
        "others_known",
        "Ce dossier est déjà sur la table\u{a0}: {path}",
    ),
    ("negatives_title", "Photos encore modifiables"),
    (
        "negatives_keep",
        "Garder ce que vous dessinez sur une photo",
    ),
    (
        "negatives_keep_desc",
        "Ses flèches, ses textes et ses numéros se modifient encore pendant 30 jours. Les masques et le recadrage sont définitifs. Au plus 500 Mo, dans un dossier que les autres comptes de l’ordinateur ne peuvent pas ouvrir.",
    ),
    ("negatives_none", "Aucune pour l’instant."),
    ("negatives_size", "{count} pour l’instant, {size}."),
    ("negatives_erase", "Tout effacer"),
    (
        "negatives_erase_question",
        "Ce que vous avez dessiné sur vos photos ne se modifiera plus. Les photos elles-mêmes restent.",
    ),
    ("negatives_erase_now", "Effacer"),
    (
        "negatives_erased",
        "Effacé. Les photos elles-mêmes n’ont pas changé.",
    ),
    (
        "negatives_not_erased",
        "Une partie n’a pas pu être effacée. Le détail est dans le journal, voir Préférences, À propos.",
    ),
    ("preferences_cat_keys", "Touches"),
    (
        "shortcuts_desc",
        "Les touches de capture de votre bureau, et celles de l’éditeur.",
    ),
    ("shortcuts_capture", "Touches de capture"),
    (
        "shortcuts_capture_desc",
        "Impr écran capture une zone. Avec Maj, la zone est copiée sans l’éditeur, avec Ctrl c’est tout l’écran, avec les deux le même endroit que la dernière fois. Avec Alt et Maj, une page que vous faites défiler est capturée en entier\u{a0}: les mêmes touches la terminent.",
    ),
    (
        "shortcuts_capture_window",
        "Avec Alt, c’est la fenêtre active.",
    ),
    (
        "shortcuts_rule",
        "La dernière ligne coupe les animations de Hyprland pour Photogenic. Sans elle, l’écran figé apparaît peu à peu, et une photo gardée à l’écran glisse derrière la main.",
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
        "Cette image est trop grande. Photogenic ouvre des fichiers jusqu’à 256 Mo, 200 millions de pixels et 40\u{a0}000 pixels de côté.",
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
        "capture_no_window_alone",
        "Ce bureau ne donne pas l’image d’une fenêtre seule. Cela marche sur Hyprland.",
    ),
    (
        "capture_window_gone",
        "Cette fenêtre n’est plus là. Choisissez-en une autre.",
    ),
    (
        "capture_protected",
        "Cette fenêtre demande à ne pas être capturée (no_screen_share dans les règles de Hyprland), Photogenic n’y touche donc pas. Retirez la règle si vous voulez une image de cette fenêtre.",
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
    ("notification_folder", "Ouvrir le dossier"),
    ("notification_annotate", "Annoter"),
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
