//! Persisted desktop settings.
//!
//! Settings are stored as RON in the platform configuration directory and
//! written atomically (temporary file + rename). The crate has no Tauri or UI
//! dependency, so the Tauri shell and its tests can share it.

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

mod recovery;
mod session;

pub use recovery::{RECOVERY_VERSION, Recovery, RecoveryEntry, RecoveryStore};
pub use session::{SESSION_VERSION, Session, SessionStore};

/// Current settings schema version.
///
/// Bumped when a persisted value changes meaning or needs a one-time migration.
/// `Settings::normalized` stamps it on load and save, and migrations only run
/// when the stored file is older.
pub const SETTINGS_VERSION: u32 = 4;

pub const DEFAULT_SIDEBAR_WIDTH: f32 = 260.0;
pub const DEFAULT_INSPECTOR_WIDTH: f32 = 280.0;
pub const MIN_SIDEBAR_WIDTH: f32 = 200.0;
pub const MAX_SIDEBAR_WIDTH: f32 = 380.0;
pub const MIN_INSPECTOR_WIDTH: f32 = 220.0;
pub const MAX_INSPECTOR_WIDTH: f32 = 420.0;

/// Colour theme.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    Dark,
    Light,
    System,
}

/// Whether the app checks for updates automatically.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum UpdateMode {
    #[default]
    Off,
    Auto,
}

/// Interface language.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    Ar,
    En,
}

/// Note display mode.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ViewMode {
    #[default]
    Edit,
    Preview,
}

/// Settings that survive a restart.
///
/// Field names are camelCase on the wire so the TypeScript frontend can use
/// the same shape it already uses for `localStorage`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub version: u32,
    pub theme: Theme,
    pub language: Language,
    pub font_latin: String,
    pub font_arabic: String,
    pub sidebar_open: bool,
    pub sidebar_width: f32,
    pub inspector_open: bool,
    pub inspector_width: f32,
    pub view_mode: ViewMode,
    pub last_vault: Option<String>,
    pub update_mode: UpdateMode,
    /// Seconds between automatic saves of dirty notes; 0 disables autosave.
    pub autosave_seconds: u32,
    pub update_prompted: bool,
    pub last_update_check: Option<u64>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: SETTINGS_VERSION,
            theme: Theme::Dark,
            language: Language::Ar,
            font_latin: "inter".to_string(),
            font_arabic: "cairo".to_string(),
            sidebar_open: true,
            sidebar_width: DEFAULT_SIDEBAR_WIDTH,
            inspector_open: true,
            inspector_width: DEFAULT_INSPECTOR_WIDTH,
            view_mode: ViewMode::Edit,
            last_vault: None,
            update_mode: UpdateMode::Off,
            autosave_seconds: 0,
            update_prompted: false,
            last_update_check: None,
        }
    }
}

impl Settings {
    /// Clamp values that come from disk or the frontend into usable ranges.
    #[must_use]
    pub fn normalized(mut self) -> Self {
        let previous = self.version;
        self.version = SETTINGS_VERSION;
        // Version 2 changed the Arabic default from IBM Plex Sans Arabic to
        // Cairo. Move installs that still hold the old default with them once.
        if previous < 2 && self.font_arabic == "ibm-plex-arabic" {
            self.font_arabic = "cairo".to_string();
        }
        self.autosave_seconds = self.autosave_seconds.min(3600);
        if self.font_latin.trim().is_empty() {
            self.font_latin = Self::default().font_latin;
        }
        if self.font_arabic.trim().is_empty() {
            self.font_arabic = Self::default().font_arabic;
        }
        self.sidebar_width = clamp_width(
            self.sidebar_width,
            MIN_SIDEBAR_WIDTH,
            MAX_SIDEBAR_WIDTH,
            DEFAULT_SIDEBAR_WIDTH,
        );
        self.inspector_width = clamp_width(
            self.inspector_width,
            MIN_INSPECTOR_WIDTH,
            MAX_INSPECTOR_WIDTH,
            DEFAULT_INSPECTOR_WIDTH,
        );
        self
    }
}

fn clamp_width(value: f32, minimum: f32, maximum: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        value.clamp(minimum, maximum)
    } else {
        fallback
    }
}

/// Errors from loading or saving settings.
#[derive(Debug)]
pub enum SettingsError {
    Io(std::io::Error),
    Parse(ron::error::SpannedError),
    Serialize(ron::Error),
}

impl fmt::Display for SettingsError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(formatter, "Cannot access settings: {error}"),
            Self::Parse(error) => write!(formatter, "Settings file is invalid: {error}"),
            Self::Serialize(error) => write!(formatter, "Cannot encode settings: {error}"),
        }
    }
}

impl std::error::Error for SettingsError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            Self::Parse(error) => Some(error),
            Self::Serialize(error) => Some(error),
        }
    }
}

impl From<std::io::Error> for SettingsError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<ron::error::SpannedError> for SettingsError {
    fn from(error: ron::error::SpannedError) -> Self {
        Self::Parse(error)
    }
}

impl From<ron::Error> for SettingsError {
    fn from(error: ron::Error) -> Self {
        Self::Serialize(error)
    }
}

/// A settings file location and its load/save operations.
#[derive(Debug, Clone)]
pub struct SettingsStore {
    path: PathBuf,
}

impl SettingsStore {
    /// Create a store for an explicit file path (tests and custom setups).
    pub fn at(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    /// Create a store for `settings.ron` inside a configuration directory.
    pub fn in_directory(directory: impl AsRef<Path>) -> Self {
        Self::at(directory.as_ref().join("settings.ron"))
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Load settings. A missing file means "never configured" and returns
    /// `Ok(None)`; a corrupt file is reported so it is not silently replaced.
    pub fn load(&self) -> Result<Option<Settings>, SettingsError> {
        let source = match fs::read_to_string(&self.path) {
            Ok(source) => source,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(SettingsError::Io(error)),
        };

        let settings: Settings = ron::from_str(&source)?;
        Ok(Some(settings.normalized()))
    }

    /// Copy settings from a legacy store when this store has no file yet.
    /// Returns `true` when a migration happened. An existing file always wins.
    pub fn migrate_from(&self, legacy: &SettingsStore) -> Result<bool, SettingsError> {
        if self.path.exists() {
            return Ok(false);
        }
        match legacy.load()? {
            Some(settings) => {
                self.save(&settings)?;
                Ok(true)
            }
            None => Ok(false),
        }
    }

    /// Save settings atomically via a temporary file and rename.
    pub fn save(&self, settings: &Settings) -> Result<(), SettingsError> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }

        let source = ron::ser::to_string_pretty(
            &settings.clone().normalized(),
            ron::ser::PrettyConfig::default(),
        )?;
        let temporary = self.path.with_extension("ron.tmp");

        if let Err(error) = fs::write(&temporary, source) {
            let _ = fs::remove_file(&temporary);
            return Err(SettingsError::Io(error));
        }

        if let Err(error) = replace_file(&temporary, &self.path) {
            let _ = fs::remove_file(&temporary);
            return Err(SettingsError::Io(error));
        }

        Ok(())
    }
}

#[cfg(windows)]
fn replace_file(source: &Path, destination: &Path) -> std::io::Result<()> {
    if destination.exists() {
        fs::remove_file(destination)?;
    }
    fs::rename(source, destination)
}

#[cfg(not(windows))]
fn replace_file(source: &Path, destination: &Path) -> std::io::Result<()> {
    fs::rename(source, destination)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    fn unique_directory(name: &str) -> PathBuf {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!(
            "nodlith-settings-test-{}-{id}-{name}",
            std::process::id()
        ))
    }

    #[test]
    fn missing_file_returns_none() {
        let directory = unique_directory("missing");
        let store = SettingsStore::in_directory(&directory);
        assert!(store.load().expect("load missing settings").is_none());
        let _ = fs::remove_dir_all(directory);
    }

    #[test]
    fn save_then_load_round_trips() {
        let directory = unique_directory("round-trip");
        let store = SettingsStore::in_directory(&directory);
        let settings = Settings {
            theme: Theme::Light,
            language: Language::En,
            font_latin: "lora".to_string(),
            font_arabic: "cairo".to_string(),
            sidebar_open: false,
            sidebar_width: 320.0,
            inspector_open: false,
            inspector_width: 360.0,
            view_mode: ViewMode::Preview,
            ..Settings::default()
        };

        store.save(&settings).expect("save settings");
        let loaded = store
            .load()
            .expect("load settings")
            .expect("stored settings");

        assert_eq!(loaded, settings);
        let _ = fs::remove_dir_all(directory);
    }

    #[test]
    fn save_creates_parent_directories_and_leaves_no_temporary_file() {
        let directory = unique_directory("nested");
        let store = SettingsStore::in_directory(directory.join("config"));

        store.save(&Settings::default()).expect("save settings");

        assert!(store.path().exists());
        assert!(!store.path().with_extension("ron.tmp").exists());
        let _ = fs::remove_dir_all(directory);
    }

    #[test]
    fn migrates_the_old_arabic_font_default() {
        let migrated = Settings {
            version: 1,
            font_arabic: "ibm-plex-arabic".to_string(),
            ..Settings::default()
        }
        .normalized();
        assert_eq!(migrated.font_arabic, "cairo");
        assert_eq!(migrated.version, SETTINGS_VERSION);

        let chosen = Settings {
            version: SETTINGS_VERSION,
            font_arabic: "ibm-plex-arabic".to_string(),
            ..Settings::default()
        }
        .normalized();
        assert_eq!(chosen.font_arabic, "ibm-plex-arabic");
    }

    #[test]
    fn partial_file_uses_defaults() {
        let directory = unique_directory("partial");
        fs::create_dir_all(&directory).expect("create directory");
        let store = SettingsStore::in_directory(&directory);
        fs::write(store.path(), "(theme: light, inspectorWidth: 360.0)").expect("write file");

        let loaded = store
            .load()
            .expect("load settings")
            .expect("stored settings");
        assert_eq!(loaded.theme, Theme::Light);
        assert_eq!(loaded.inspector_width, 360.0);
        assert_eq!(loaded.language, Language::Ar);
        assert_eq!(loaded.sidebar_width, DEFAULT_SIDEBAR_WIDTH);
        assert!(loaded.last_vault.is_none());
        assert_eq!(loaded.view_mode, ViewMode::Edit);
        let _ = fs::remove_dir_all(directory);
    }

    #[test]
    fn corrupt_file_is_an_error_not_defaults() {
        let directory = unique_directory("corrupt");
        fs::create_dir_all(&directory).expect("create directory");
        let store = SettingsStore::in_directory(&directory);
        fs::write(store.path(), "this is not ron").expect("write file");

        assert!(matches!(store.load(), Err(SettingsError::Parse(_))));
        let _ = fs::remove_dir_all(directory);
    }

    #[test]
    fn widths_are_clamped_and_reset_when_not_finite() {
        let settings = Settings {
            sidebar_width: 10.0,
            inspector_width: f32::NAN,
            ..Settings::default()
        }
        .normalized();

        assert_eq!(settings.sidebar_width, MIN_SIDEBAR_WIDTH);
        assert_eq!(settings.inspector_width, DEFAULT_INSPECTOR_WIDTH);
    }

    #[test]
    fn migrates_legacy_settings_once() {
        let root = unique_directory("migrate");
        let legacy = SettingsStore::in_directory(root.join("com.nodlith.app"));
        let current = SettingsStore::in_directory(root.join("io.nodlith.desktop"));
        let settings = Settings {
            theme: Theme::Light,
            ..Settings::default()
        };
        legacy.save(&settings).expect("save legacy settings");

        assert!(current.migrate_from(&legacy).expect("migrate"));
        assert_eq!(
            current.load().expect("load").expect("settings").theme,
            Theme::Light
        );
        assert!(!current.migrate_from(&legacy).expect("second migrate"));

        let newer = Settings {
            theme: Theme::Dark,
            ..Settings::default()
        };
        legacy.save(&newer).expect("update legacy settings");
        assert!(!current.migrate_from(&legacy).expect("third migrate"));
        assert_eq!(
            current.load().expect("load").expect("settings").theme,
            Theme::Light
        );

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn empty_fonts_fall_back_to_defaults() {
        let settings = Settings {
            font_latin: "  ".to_string(),
            font_arabic: String::new(),
            ..Settings::default()
        }
        .normalized();

        assert_eq!(settings.font_latin, "inter");
        assert_eq!(settings.font_arabic, "cairo");
    }

    #[test]
    fn a_version_three_file_loads_with_current_defaults() {
        let directory = unique_directory("legacy-defaults");
        fs::create_dir_all(&directory).expect("create directory");
        let store = SettingsStore::in_directory(&directory);
        fs::write(store.path(), "(version: 3, theme: light, updateMode: auto)")
            .expect("write file");

        let loaded = store.load().expect("load settings").expect("settings");
        assert_eq!(loaded.theme, Theme::Light);
        assert_eq!(loaded.update_mode, UpdateMode::Auto);
        assert_eq!(loaded.version, SETTINGS_VERSION);
        let _ = fs::remove_dir_all(directory);
    }

    #[test]
    fn theme_preference_round_trips_including_system() {
        for theme in [Theme::Dark, Theme::Light, Theme::System] {
            let encoded = ron::to_string(&theme).expect("serialize theme");
            let decoded: Theme = ron::from_str(&encoded).expect("deserialize theme");
            assert_eq!(decoded, theme);
        }
    }

    #[test]
    fn autosave_defaults_to_off_and_round_trips() {
        assert_eq!(Settings::default().autosave_seconds, 0);

        let directory = unique_directory("autosave");
        fs::create_dir_all(&directory).expect("create directory");
        let store = SettingsStore::in_directory(&directory);
        let settings = Settings {
            autosave_seconds: 30,
            ..Settings::default()
        };
        store.save(&settings).expect("save settings");
        let loaded = store.load().expect("load settings").expect("settings");
        assert_eq!(loaded.autosave_seconds, 30);
        let _ = fs::remove_dir_all(directory);
    }

    #[test]
    fn an_autosave_interval_is_clamped() {
        let clamped = Settings {
            autosave_seconds: 999_999,
            ..Settings::default()
        }
        .normalized();
        assert_eq!(clamped.autosave_seconds, 3600);
    }
}
