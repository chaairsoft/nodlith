//! Unsaved edits kept for crash recovery.
//!
//! The autosave timer reduces exposure, but a crash between saves would still
//! lose work. Every dirty buffer is mirrored to a recovery file in the config
//! directory; the next launch offers to restore or discard it.
//!
//! Recovery files are disposable: a missing or unreadable file means "nothing to
//! restore", never an error dialog.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::session::vault_key;
use crate::{SettingsError, replace_file};

pub const RECOVERY_VERSION: u32 = 1;
const MAX_ENTRIES: usize = 32;
const MAX_CONTENT_BYTES: usize = 1024 * 1024;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Recovery {
    pub version: u32,
    /// Seconds since the Unix epoch.
    pub saved_at: u64,
    pub entries: Vec<RecoveryEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecoveryEntry {
    /// Vault-relative note path.
    pub path: String,
    pub content: String,
    pub modified_millis: Option<u64>,
}

impl Recovery {
    #[must_use]
    pub fn normalized(mut self) -> Self {
        self.version = RECOVERY_VERSION;

        let mut seen = HashSet::new();
        self.entries = self
            .entries
            .into_iter()
            .filter(|entry| {
                is_relative(&entry.path)
                    && entry.content.len() <= MAX_CONTENT_BYTES
                    && seen.insert(entry.path.clone())
            })
            .take(MAX_ENTRIES)
            .collect();

        self
    }
}

fn is_relative(path: &str) -> bool {
    !path.is_empty()
        && path.len() <= 1024
        && !path.starts_with('/')
        && !path.contains('\\')
        && !path
            .split('/')
            .any(|segment| segment.is_empty() || segment == "." || segment == "..")
}

/// Reads and writes one vault's recovery file.
#[derive(Debug, Clone)]
pub struct RecoveryStore {
    path: PathBuf,
}

impl RecoveryStore {
    pub fn in_directory(directory: impl AsRef<Path>, vault: &Path) -> Self {
        Self {
            path: directory
                .as_ref()
                .join("recovery")
                .join(format!("{}.ron", vault_key(vault))),
        }
    }

    pub fn at(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn load(&self) -> Result<Option<Recovery>, SettingsError> {
        let source = match fs::read_to_string(&self.path) {
            Ok(source) => source,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(SettingsError::Io(error)),
        };

        Ok(ron::from_str::<Recovery>(&source)
            .ok()
            .map(Recovery::normalized))
    }

    pub fn save(&self, recovery: &Recovery) -> Result<(), SettingsError> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }

        let source = ron::ser::to_string_pretty(
            &recovery.clone().normalized(),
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

    pub fn clear(&self) -> Result<(), SettingsError> {
        match fs::remove_file(&self.path) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(SettingsError::Io(error)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{MAX_CONTENT_BYTES, Recovery, RecoveryEntry, RecoveryStore};
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    fn unique_directory(name: &str) -> PathBuf {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!(
            "nodlith-recovery-{name}-{}-{id}",
            std::process::id()
        ))
    }

    fn entry(path: &str, content: &str) -> RecoveryEntry {
        RecoveryEntry {
            path: path.to_string(),
            content: content.to_string(),
            modified_millis: Some(7),
        }
    }

    #[test]
    fn normalization_rejects_escaping_paths_and_deduplicates() {
        let recovery = Recovery {
            entries: vec![
                entry("a.md", "one"),
                entry("a.md", "duplicate"),
                entry("../outside.md", "bad"),
                entry("/abs.md", "bad"),
            ],
            ..Recovery::default()
        }
        .normalized();

        assert_eq!(recovery.entries.len(), 1);
        assert_eq!(recovery.entries[0].content, "one", "the first entry wins");
        assert_eq!(recovery.version, super::RECOVERY_VERSION);
    }

    #[test]
    fn oversized_entries_are_dropped_instead_of_written() {
        let big = "x".repeat(MAX_CONTENT_BYTES + 1);
        let recovery = Recovery {
            entries: vec![entry("big.md", &big), entry("small.md", "ok")],
            ..Recovery::default()
        }
        .normalized();

        assert_eq!(recovery.entries.len(), 1);
        assert_eq!(recovery.entries[0].path, "small.md");
    }

    #[test]
    fn store_round_trips_and_keeps_vaults_apart() {
        let directory = unique_directory("round-trip");
        let first = RecoveryStore::in_directory(&directory, PathBuf::from("/vaults/one").as_path());
        let second =
            RecoveryStore::in_directory(&directory, PathBuf::from("/vaults/two").as_path());
        assert_ne!(first.path(), second.path());

        let recovery = Recovery {
            saved_at: 42,
            entries: vec![entry("a.md", "unsaved")],
            ..Recovery::default()
        };
        first.save(&recovery).expect("save recovery");
        assert_eq!(
            first.load().expect("load"),
            Some(recovery.clone().normalized())
        );
        assert_eq!(second.load().expect("load"), None);

        first.clear().expect("clear");
        assert_eq!(first.load().expect("load"), None);
        let _ = fs::remove_dir_all(directory);
    }

    #[test]
    fn a_corrupt_recovery_file_is_ignored() {
        let directory = unique_directory("corrupt");
        fs::create_dir_all(&directory).expect("create directory");
        let path = directory.join("recovery.ron");
        fs::write(&path, "not recovery").expect("write");
        assert_eq!(RecoveryStore::at(&path).load().expect("load"), None);
        let _ = fs::remove_dir_all(directory);
    }
}
