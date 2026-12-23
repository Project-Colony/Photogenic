//! The lines that bind the capture keys, for the desktop in use. Photogenic
//! shows them and changes no configuration by itself.

use crate::cli::{AGAIN, COPY, REGION, SCREEN, SCROLL, WINDOW};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Desktop {
    HyprlandLua,
    /// Its older configuration file.
    HyprlandConf,
    Sway,
    Niri,
    Other,
}

impl Desktop {
    pub fn current() -> Self {
        let is_set = |name| std::env::var_os(name).is_some();
        if is_set("HYPRLAND_INSTANCE_SIGNATURE") {
            let old = dirs::config_dir().is_some_and(|config| {
                let folder = config.join("hypr");
                folder.join("hyprland.conf").exists() && !folder.join("hyprland.lua").exists()
            });
            if old {
                Self::HyprlandConf
            } else {
                Self::HyprlandLua
            }
        } else if is_set("SWAYSOCK") {
            Self::Sway
        } else if is_set("NIRI_SOCKET") {
            Self::Niri
        } else {
            Self::Other
        }
    }

    /// Hyprland alone says where its windows are.
    pub fn knows_windows(self) -> bool {
        matches!(self, Self::HyprlandLua | Self::HyprlandConf)
    }

    /// The file that holds the keys, as the user would write its name.
    pub fn configuration(self) -> Option<&'static str> {
        match self {
            Self::HyprlandLua => Some("~/.config/hypr/hyprland.lua"),
            Self::HyprlandConf => Some("~/.config/hypr/hyprland.conf"),
            Self::Sway => Some("~/.config/sway/config"),
            Self::Niri => Some("~/.config/niri/config.kdl"),
            Self::Other => None,
        }
    }
}

/// This program, wherever it is: Colony installs it outside of `PATH`.
pub fn program() -> PathBuf {
    std::env::current_exe().map_or_else(|_| env!("CARGO_PKG_NAME").into(), without_mark)
}

/// Linux marks the address of a running program whose file was replaced, by an
/// update for one. The new file is at the same address.
fn without_mark(program: PathBuf) -> PathBuf {
    program
        .to_str()
        .and_then(|path| path.strip_suffix(" (deleted)"))
        .map(PathBuf::from)
        .unwrap_or(program)
}

/// The same as one word for a shell, for the commands that a message shows.
pub fn program_in_shell() -> String {
    quoted(&program().to_string_lossy())
}

/// What puts Photogenic on the key alone, out of `lines`.
pub fn first(lines: &str) -> String {
    let count = if lines.contains("unbind") { 2 } else { 1 };
    let first: Vec<_> = lines.lines().take(count).collect();
    first.join("\n")
}

/// The keys, and what each starts: Print with nothing, Shift, Alt, Ctrl, Ctrl and
/// Shift, or Alt and Shift.
fn bindings(desktop: Desktop) -> impl Iterator<Item = (&'static str, String)> {
    [
        ("", REGION.to_string()),
        ("SHIFT", format!("{REGION} {COPY}")),
        ("ALT", WINDOW.to_string()),
        ("CTRL", SCREEN.to_string()),
        ("CTRL SHIFT", AGAIN.to_string()),
        ("ALT SHIFT", SCROLL.to_string()),
    ]
    .into_iter()
    .filter(move |(_, command)| command != WINDOW || desktop.knows_windows())
}

pub fn lines_for(desktop: Desktop, program: &Path) -> String {
    let program = program.to_string_lossy();
    let in_shell = quoted(&program);
    let bind = |(key, command): (&str, String)| match desktop {
        // Hyprland runs every line of a key, and other tools bind these ones
        // too: without "unbind", two of them would start.
        Desktop::HyprlandLua => {
            let key = if key.is_empty() {
                "Print".to_string()
            } else {
                format!("{} + Print", key.replace(' ', " + "))
            };
            let line = in_text(&format!("{in_shell} {command}"));
            format!("hl.unbind(\"{key}\")\nhl.bind(\"{key}\", hl.dsp.exec_cmd(\"{line}\"))")
        }
        // "#" starts a comment there, even inside a command.
        Desktop::HyprlandConf => {
            let line = format!("{in_shell} {command}").replace('#', "##");
            format!("unbind = {key}, Print\nbind = {key}, Print, exec, {line}")
        }
        Desktop::Sway => {
            let key = match key {
                "" => "Print",
                "SHIFT" => "Shift+Print",
                "ALT" => "Mod1+Print",
                "CTRL" => "Ctrl+Print",
                "ALT SHIFT" => "Mod1+Shift+Print",
                _ => "Ctrl+Shift+Print",
            };
            format!("bindsym {key} exec {in_shell} {command}")
        }
        Desktop::Niri => {
            let key = match key {
                "" => "Print",
                "SHIFT" => "Shift+Print",
                "ALT" => "Alt+Print",
                "CTRL" => "Ctrl+Print",
                "ALT SHIFT" => "Alt+Shift+Print",
                _ => "Ctrl+Shift+Print",
            };
            let words: Vec<_> = command
                .split(' ')
                .map(|word| format!("\"{word}\""))
                .collect();
            let program = in_text(&program);
            format!("{key} {{ spawn \"{program}\" {}; }}", words.join(" "))
        }
        Desktop::Other => format!("{in_shell} {command}"),
    };
    let lines: Vec<_> = bindings(desktop).map(bind).chain(rule(desktop)).collect();
    lines.join("\n")
}

/// The frozen screen has to be there at once, and a photo on the screen has to
/// follow the hand: Hyprland would do both little by little. Everything works
/// without this line, and nobody could try it in the older file, where a wrong
/// one puts an error on the screen.
fn rule(desktop: Desktop) -> Option<String> {
    let line = "hl.layer_rule({ match = { namespace = \"^photogenic$\" }, no_anim = true })";
    has_rule(desktop).then(|| line.to_string())
}

/// Whether the lines end with the one that is not a key.
pub fn has_rule(desktop: Desktop) -> bool {
    desktop == Desktop::HyprlandLua
}

/// One word for a shell.
fn quoted(word: &str) -> String {
    let is_plain = |letter: char| letter.is_ascii_alphanumeric() || "/._-+".contains(letter);
    if word.chars().all(is_plain) {
        word.to_string()
    } else {
        format!("'{}'", word.replace('\'', r"'\''"))
    }
}

/// Inside the double quotes of a configuration file.
fn in_text(text: &str) -> String {
    text.replace('\\', r"\\").replace('"', "\\\"")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_desktop_gets_its_own_lines() {
        let program = Path::new("/home/ada/.local/share/Colony/photogenic");
        assert_eq!(
            lines_for(Desktop::HyprlandLua, program),
            "hl.unbind(\"Print\")\n\
             hl.bind(\"Print\", hl.dsp.exec_cmd(\"/home/ada/.local/share/Colony/photogenic region\"))\n\
             hl.unbind(\"SHIFT + Print\")\n\
             hl.bind(\"SHIFT + Print\", hl.dsp.exec_cmd(\"/home/ada/.local/share/Colony/photogenic region --copy\"))\n\
             hl.unbind(\"ALT + Print\")\n\
             hl.bind(\"ALT + Print\", hl.dsp.exec_cmd(\"/home/ada/.local/share/Colony/photogenic window\"))\n\
             hl.unbind(\"CTRL + Print\")\n\
             hl.bind(\"CTRL + Print\", hl.dsp.exec_cmd(\"/home/ada/.local/share/Colony/photogenic screen\"))\n\
             hl.unbind(\"CTRL + SHIFT + Print\")\n\
             hl.bind(\"CTRL + SHIFT + Print\", hl.dsp.exec_cmd(\"/home/ada/.local/share/Colony/photogenic again\"))\n\
             hl.unbind(\"ALT + SHIFT + Print\")\n\
             hl.bind(\"ALT + SHIFT + Print\", hl.dsp.exec_cmd(\"/home/ada/.local/share/Colony/photogenic scroll\"))\n\
             hl.layer_rule({ match = { namespace = \"^photogenic$\" }, no_anim = true })"
        );
        for (desktop, end) in [
            (
                Desktop::HyprlandConf,
                "\nunbind = ALT SHIFT, Print\nbind = ALT SHIFT, Print, exec, /p scroll",
            ),
            (Desktop::Sway, "\nbindsym Mod1+Shift+Print exec /p scroll"),
            (
                Desktop::Niri,
                "\nAlt+Shift+Print { spawn \"/p\" \"scroll\"; }",
            ),
            (Desktop::Other, "\n/p scroll"),
        ] {
            let lines = lines_for(desktop, Path::new("/p"));
            assert!(lines.ends_with(end), "{lines}");
        }
        for desktop in [Desktop::Sway, Desktop::Niri, Desktop::Other] {
            let lines = lines_for(desktop, Path::new("/p"));
            assert!(!lines.contains("window"), "it only works on Hyprland");
            assert_eq!(lines.lines().count(), 5);
        }
    }

    #[test]
    fn a_program_replaced_by_an_update_is_still_found() {
        for (told, meant) in [
            ("/apps/photogenic (deleted)", "/apps/photogenic"),
            ("/apps/photogenic", "/apps/photogenic"),
        ] {
            assert_eq!(without_mark(told.into()), PathBuf::from(meant));
        }
    }

    #[test]
    fn the_first_lines_are_enough_for_the_key_alone() {
        let short = |desktop| first(&lines_for(desktop, Path::new("/p")));
        assert_eq!(
            short(Desktop::HyprlandConf),
            "unbind = , Print\nbind = , Print, exec, /p region"
        );
        assert_eq!(short(Desktop::Sway), "bindsym Print exec /p region");
    }

    #[test]
    fn a_folder_with_spaces_and_quotes_is_still_one_word() {
        let program = Path::new("/home/ada/L'app \"une\"/photogenic");
        let line = lines_for(Desktop::HyprlandLua, program);
        assert!(line.contains(r#"exec_cmd("'/home/ada/L'\\''app \"une\"/photogenic' region")"#));
    }
}
