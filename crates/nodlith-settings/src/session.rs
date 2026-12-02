//! Per-vault interface session: which notes were open, which one was active, each
//! tab's edit/preview mode, and which folders were expanded.
//!
//! Sessions are disposable. They live in the app config directory, keyed by the
//! vault path, and never touch the notes. A missing or unreadable file simply
//! means "no session", so a bad write can never block opening a vault.

use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::{SettingsError, ViewMode, replace_file};

/// Current session schema version.
pub const SESSION_VERSION: u32 = 1;

/// Restoring more than this makes startup slow without helping anyone.
const MAX_TABS: usize = 32;
const MAX_EXPANDED: usize = 512;
const MAX_PATH_LEN: usize = 1024;

/// The interface state restored for one vault.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Session {
    pub version: u32,
    /// Vault-relative note paths, in tab order.
    pub tabs: Vec<String>,
    /// The note that was active, if any.
    pub active: Option<String>,
    /// Per-tab mode, keyed by vault-relative path.
    pub modes: BTreeMap<String, ViewMode>,
    /// Expanded folder paths.
    pub expanded: Vec<String>,
}

impl Session {
    /// Drop entries that could escape the vault or bloat the file, then make the
    /// fields agree with each other.
    #[must_use]
    pub fn normalized(mut self) -> Self {
        self.version = SESSION_VERSION;

        let mut seen = HashSet::new();
        self.tabs = self
            .tabs
            .into_iter()
            .filter(|path| is_relative(path) && seen.insert(path.clone()))
            .take(MAX_TABS)
            .collect();

        self.modes
            .retain(|path, _| self.tabs.iter().any(|tab| tab == path));

        let mut seen_folders = HashSet::new();
        self.expanded = self
            .expanded
            .into_iter()
            .filter(|path| is_relative(path) && seen_folders.insert(path.clone()))
            .take(MAX_EXPANDED)
            .collect();

        self.active = self
            .active
            .filter(|active| self.tabs.iter().any(|tab| tab == active))
            .or_else(|| self.tabs.first().cloned());

        self
    }
}

/// A vault-relative path: no root, no parent traversal, no Windows separators.
fn is_relative(path: &str) -> bool {
    !path.is_empty()
        && path.len() <= MAX_PATH_LEN
        && !path.starts_with('/')
        && !path.contains('\\')
        && !path
            .split('/')
            .any(|segment| segment.is_empty() || segment == "." || segment == "..")
}

/// Reads and writes one vault's session file.
#[derive(Debug, Clone)]
pub struct SessionStore {
    path: PathBuf,
}

impl SessionStore {
    /// Create a store for `sessions/<vault-key>.ron` inside a configuration
    /// directory.
    pub fn in_directory(directory: impl AsRef<Path>, vault: &Path) -> Self {
        Self {
            path: directory
                .as_ref()
                .join("sessions")
                .join(format!("{}.ron", vault_key(vault))),
        }
    }

    /// Create a store for an explicit file path (tests and custom setups).
    pub fn at(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Load the session. A missing file means none was saved; an unreadable one
    /// is treated the same way, because a session is never worth an error dialog.
    pub fn load(&self) -> Result<Option<Session>, SettingsError> {
        let source = match fs::read_to_string(&self.path) {
            Ok(source) => source,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(SettingsError::Io(error)),
        };

        Ok(ron::from_str::<Session>(&source)
            .ok()
            .map(Session::normalized))
    }

    /// Write the session atomically: temporary file, then rename.
    pub fn save(&self, session: &Session) -> Result<(), SettingsError> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }

        let source = ron::ser::to_string_pretty(
            &session.clone().normalized(),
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

    /// Remove the session, if any.
    pub fn clear(&self) -> Result<(), SettingsError> {
        match fs::remove_file(&self.path) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(SettingsError::Io(error)),
        }
    }
}

/// A stable file name for a vault path. FNV-1a keeps it dependency-free and
/// stable across releases, and a readable slug helps when debugging.
pub(crate) fn vault_key(vault: &Path) -> String {
    let text = vault.to_string_lossy();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in text.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }

    let name = vault
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_default();
    let slug: String = name
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() {
                character
            } else {
                '-'
            }
        })
        .take(32)
        .collect();

    format!("{}-{hash:016x}", slug.trim_matches('-'))
}

#[cfg(test)]
mod tests {
    use super::{MAX_TABS, SESSION_VERSION, Session, SessionStore};
    use crate::ViewMode;
    use std::collections::BTreeMap;
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    fn unique_directory(name: &str) -> PathBuf {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!(
            "nodlith-session-{name}-{}-{id}",
            std::process::id()
        ))
    }

    #[test]
    fn normalization_drops_escaping_paths_and_caps_tabs() {
        let session = Session {
            tabs: vec![
                "notes/a.md".to_string(),
                "notes/a.md".to_string(),
                "/etc/passwd".to_string(),
                "../outside.md".to_string(),
                "notes//empty.md".to_string(),
                "notes/b.md".to_string(),
            ],
            expanded: vec![
                "notes".to_string(),
                "notes".to_string(),
                "/root".to_string(),
            ],
            ..Session::default()
        }
        .normalized();

        assert_eq!(session.tabs, vec!["notes/a.md", "notes/b.md"]);
        assert_eq!(session.expanded, vec!["notes"]);
        assert_eq!(session.version, SESSION_VERSION);
        assert_eq!(session.active.as_deref(), Some("notes/a.md"));
    }

    #[test]
    fn active_and_modes_must_belong_to_open_tabs() {
        let session = Session {
            tabs: vec!["a.md".to_string()],
            active: Some("missing.md".to_string()),
            modes: BTreeMap::from([
                ("a.md".to_string(), ViewMode::Preview),
                ("missing.md".to_string(), ViewMode::Edit),
            ]),
            ..Session::default()
        }
        .normalized();

        assert_eq!(session.active.as_deref(), Some("a.md"));
        assert_eq!(session.modes.len(), 1);
        assert_eq!(session.modes.get("a.md"), Some(&ViewMode::Preview));
    }

    #[test]
    fn too_many_tabs_are_truncated() {
        let tabs = (0..MAX_TABS + 5)
            .map(|index| format!("note-{index}.md"))
            .collect();
        let session = Session {
            tabs,
            ..Session::default()
        }
        .normalized();

        assert_eq!(session.tabs.len(), MAX_TABS);
    }

    #[test]
    fn store_round_trips_and_keeps_vaults_apart() {
        let directory = unique_directory("round-trip");
        let first = SessionStore::in_directory(&directory, PathBuf::from("/vaults/one").as_path());
        let second = SessionStore::in_directory(&directory, PathBuf::from("/vaults/two").as_path());
        assert_ne!(first.path(), second.path());

        let session = Session {
            tabs: vec!["a.md".to_string(), "folder/b.md".to_string()],
            active: Some("folder/b.md".to_string()),
            modes: BTreeMap::from([("folder/b.md".to_string(), ViewMode::Preview)]),
            expanded: vec!["folder".to_string()],
            ..Session::default()
        };
        first.save(&session).expect("save session");
        assert_eq!(
            first.load().expect("load"),
            Some(session.clone().normalized())
        );
        assert_eq!(second.load().expect("load"), None);

        first.clear().expect("clear session");
        assert_eq!(first.load().expect("load"), None);
        let _ = fs::remove_dir_all(directory);
    }

    #[test]
    fn a_corrupt_session_is_ignored() {
        let directory = unique_directory("corrupt");
        fs::create_dir_all(&directory).expect("create directory");
        let path = directory.join("session.ron");
        fs::write(&path, "not a session").expect("write file");
        let store = SessionStore::at(&path);
        assert_eq!(store.load().expect("load"), None);
        let _ = fs::remove_dir_all(directory);
    }
}
