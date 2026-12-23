//! What the user chose, and where it is kept. The page is in
//! `src/screens/preferences.rs`.

use crate::NAME;
use crate::engine::document::object::Ink;
use crate::engine::document::variants::Variants;
use crate::engine::editor::Tool;
use crate::engine::save;
use crate::i18n::{self, Locale};
use colony_ui::paths;
use colony_ui::preferences::StandardPreferences;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize};
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// Everything Preferences can change. The Colony keys sit at the top level of
/// the file, under the names every Colony program writes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Prefs {
    #[serde(flatten)]
    pub standard: StandardPreferences,
    #[serde(default, deserialize_with = "lenient")]
    pub language: Language,
    #[serde(default, deserialize_with = "lenient")]
    pub captures: Captures,
    /// The last tool, colour and thickness, for the next capture.
    #[serde(default, deserialize_with = "lenient")]
    pub tool: Tool,
    #[serde(default, deserialize_with = "lenient")]
    pub ink: Ink,
    /// The last variant of each tool.
    #[serde(default, deserialize_with = "lenient")]
    pub variants: Variants,
    /// A shape gets a thin edge where its colour would be lost.
    #[serde(default = "on", deserialize_with = "on_unless_off")]
    pub edges: bool,
    /// A torn line shows where a band was cut out.
    #[serde(default = "on", deserialize_with = "on_unless_off")]
    pub tears: bool,
    /// The card of the first launch was closed.
    #[serde(default, deserialize_with = "lenient")]
    pub welcomed: bool,
    /// The first picture has told where undo, help and the way out are.
    #[serde(default, deserialize_with = "lenient")]
    pub knows_menu: bool,
}

/// How a capture is made, and what becomes of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Captures {
    /// Where they are saved. `None` is `Pictures/Photogenic`.
    #[serde(deserialize_with = "lenient")]
    pub folder: Option<PathBuf>,
    /// The other folders whose pictures are on the table. They are only read.
    #[serde(deserialize_with = "lenient")]
    pub others: Vec<PathBuf>,
    /// "Done" also saves a file.
    #[serde(deserialize_with = "on_unless_off")]
    pub keep_files: bool,
    /// The mouse pointer is in the picture.
    #[serde(deserialize_with = "lenient")]
    pub with_pointer: bool,
    /// The last ones lie in the corner of the window.
    #[serde(deserialize_with = "on_unless_off")]
    pub show_last: bool,
    /// The name of the program that was captured is in the name of the file.
    #[serde(deserialize_with = "lenient")]
    pub name_program: bool,
    /// What was drawn on a photo is kept apart, to change it later.
    #[serde(deserialize_with = "on_unless_off")]
    pub keep_negatives: bool,
}

impl Default for Captures {
    fn default() -> Self {
        Self {
            folder: None,
            others: Vec::new(),
            keep_files: true,
            with_pointer: false,
            show_last: true,
            name_program: false,
            keep_negatives: true,
        }
    }
}

impl Captures {
    pub fn folder(&self) -> Option<PathBuf> {
        self.folder.clone().or_else(save::default_folder)
    }

    /// The folders whose pictures are on the table.
    pub fn folders(&self) -> Vec<PathBuf> {
        self.folder()
            .into_iter()
            .chain(self.others.clone())
            .collect()
    }
}

impl Default for Prefs {
    /// The theme of the design, EVE, until the user picks another one.
    fn default() -> Self {
        Self {
            standard: StandardPreferences {
                selected_theme: "stellar_blade".to_string(),
                selected_variant: "eve".to_string(),
                ..StandardPreferences::default()
            },
            language: Language::default(),
            captures: Captures::default(),
            tool: Tool::default(),
            ink: Ink::default(),
            variants: Variants::default(),
            edges: true,
            tears: true,
            welcomed: false,
            knows_menu: false,
        }
    }
}

impl Prefs {
    /// Puts every preference into effect: theme, accent, both text sizes,
    /// fonts, motion, then the language.
    pub fn apply(&self) {
        self.standard.apply();
        i18n::set_locale(self.language.locale());
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    /// The system's language, read at each launch.
    #[default]
    Auto,
    En,
    Fr,
}

impl Language {
    pub const ALL: [Self; 3] = [Self::Auto, Self::En, Self::Fr];

    pub fn locale(self) -> Locale {
        match self {
            Self::Auto => i18n::system_locale(),
            Self::En => Locale::En,
            Self::Fr => Locale::Fr,
        }
    }

    pub fn label_key(self) -> &'static str {
        match self {
            Self::Auto => "preferences_language_auto",
            Self::En => "preferences_language_en",
            Self::Fr => "preferences_language_fr",
        }
    }
}

/// A value this build does not know, or of the wrong type, falls back to the
/// default instead of discarding the whole file, as the Colony keys next to it
/// do.
fn lenient<'de, T, D>(deserializer: D) -> Result<T, D::Error>
where
    T: Default + DeserializeOwned,
    D: Deserializer<'de>,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(serde_json::from_value(value).unwrap_or_default())
}

/// The same for what is on by default.
fn on_unless_off<'de, D: Deserializer<'de>>(deserializer: D) -> Result<bool, D::Error> {
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(value != serde_json::Value::Bool(false))
}

fn on() -> bool {
    true
}

/// `<config>/Colony/<Program>/preferences/preferences.json`, found without
/// creating anything. `None` on a system with no configuration folder.
pub fn file_path() -> Option<PathBuf> {
    paths::locate::config_dir(NAME)
        .ok()
        .map(|dir| dir.join("preferences").join("preferences.json"))
}

/// The preferences saved at `path`. A missing file is the defaults. A file
/// that cannot be read or parsed is an error for the caller to report; the
/// file itself is left alone until the user changes something.
pub fn load(path: &Path) -> Result<Prefs, String> {
    match fs::read_to_string(path) {
        Ok(json) => serde_json::from_str(&json).map_err(|error| error.to_string()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Prefs::default()),
        Err(error) => Err(error.to_string()),
    }
}

/// Saves `prefs` to `path` without ever leaving a truncated file: the JSON
/// goes to a temporary file in the same folder, reaches the disk, then
/// replaces the old file in one rename.
pub fn save(path: &Path, prefs: &Prefs) -> io::Result<()> {
    let folder = path
        .parent()
        .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidInput))?;
    fs::create_dir_all(folder)?;

    let temporary = path.with_extension("json.tmp");
    let written = (|| {
        let mut file = fs::File::create(&temporary)?;
        file.write_all(&serde_json::to_vec_pretty(prefs)?)?;
        file.sync_all()
    })()
    .and_then(|()| fs::rename(&temporary, path));

    if written.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    written
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::engine::document::area::Kind;
    use crate::engine::document::badge::Count;
    use crate::engine::document::object::Dress;
    use crate::logging;
    use colony_ui::{FontSize, TextSize};

    /// A temporary folder, removed when the test ends.
    pub struct Folder(pub PathBuf);

    impl Folder {
        pub fn new(test: &str) -> Self {
            let path = std::env::temp_dir().join(format!(
                "{}-{test}-{}",
                env!("CARGO_PKG_NAME"),
                std::process::id()
            ));
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn custom() -> Prefs {
        let mut prefs = Prefs {
            language: Language::Fr,
            captures: Captures {
                folder: Some(PathBuf::from("/mnt/Captures")),
                others: vec![PathBuf::from("/mnt/Screenshots")],
                with_pointer: true,
                keep_negatives: false,
                ..Captures::default()
            },
            tool: Tool::Mask,
            variants: Variants {
                area: Kind::CallOut,
                number: Count::Fixed,
                ..Variants::default()
            },
            edges: false,
            tears: false,
            welcomed: true,
            ..Prefs::default()
        };
        prefs.standard.selected_theme = "nord".to_string();
        prefs.standard.selected_variant = "dark".to_string();
        prefs.standard.selected_accent = Some("violet".to_string());
        prefs.standard.font_size = FontSize::Large;
        prefs.standard.text_size_a11y = TextSize::XLarge;
        prefs.standard.dyslexia_font = true;
        prefs
    }

    #[test]
    fn preferences_round_trip_and_leave_no_temporary_file() {
        let folder = Folder::new("prefs-round-trip");
        let path = folder.0.join("preferences").join("preferences.json");

        assert_eq!(load(&path), Ok(Prefs::default()), "no file is the defaults");
        save(&path, &Prefs::default()).unwrap();
        save(&path, &custom()).unwrap();

        assert_eq!(load(&path), Ok(custom()));
        let files: Vec<_> = fs::read_dir(path.parent().unwrap())
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(files, ["preferences.json"]);
    }

    #[test]
    fn a_corrupt_file_is_an_error_and_is_kept() {
        let folder = Folder::new("prefs-corrupt");
        let path = folder.0.join("preferences.json");
        fs::write(&path, "{ not json").unwrap();

        assert!(load(&path).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "{ not json");
    }

    #[test]
    fn a_bad_value_falls_back_and_keeps_the_rest() {
        let folder = Folder::new("prefs-lenient");
        let path = folder.0.join("preferences.json");
        fs::write(
            &path,
            r#"{"language": 42, "selected_theme": "nord", "font_size": "huge", "unknown": true,
                "tool": "laser", "ink": {"colour": "pink"}, "variants": {"text": "pill"},
                "captures": {"with_pointer": true, "folder": "/mnt/Captures", "keep_files": "no",
                             "show_last": false}}"#,
        )
        .unwrap();

        let prefs = load(&path).unwrap();

        assert_eq!(prefs.language, Language::Auto);
        assert_eq!(prefs.standard.selected_theme, "nord");
        assert_eq!(prefs.standard.font_size, FontSize::Default);
        assert_eq!(prefs.tool, Tool::Arrow);
        assert_eq!(prefs.ink, Ink::default());
        // A file of 0.1.0 does not have these.
        assert_eq!(prefs.variants.text, Dress::Pill);
        assert_eq!(prefs.variants.area, Kind::Outline);
        assert!(prefs.edges && prefs.tears);
        let captures = Captures {
            folder: Some(PathBuf::from("/mnt/Captures")),
            keep_files: true,
            with_pointer: true,
            show_last: false,
            // A file of 0.1.0 does not have these.
            others: Vec::new(),
            name_program: false,
            keep_negatives: true,
        };
        assert_eq!(prefs.captures, captures);
    }

    #[test]
    fn files_sit_in_the_colony_layout() {
        let program = Path::new("Colony").join(NAME);
        let log = concat!(env!("CARGO_PKG_NAME"), ".log");

        assert!(
            file_path()
                .unwrap()
                .ends_with(program.join("preferences").join("preferences.json"))
        );
        assert!(logging::file_path().unwrap().ends_with(program.join(log)));
    }
}
