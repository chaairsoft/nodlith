//! Recoverable deletion for notes and folders.
//!
//! Entries live under the platform app-data directory, outside the vault. Each
//! entry has a `payload` (the original file or directory) and a small JSON
//! metadata file with its original path and owning vault.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use nodlith_core::dto::path_in_vault;
use nodlith_core::vault::relative_display;
use serde::{Deserialize, Serialize};

use super::RuntimeError;

static NEXT_ID: AtomicU64 = AtomicU64::new(0);

/// Kind of a trashed entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TrashKind {
    Note,
    Folder,
}

/// A trashed entry returned to the frontend.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrashEntryDto {
    pub id: String,
    pub name: String,
    pub original_path: String,
    pub relative: String,
    pub kind: TrashKind,
    pub deleted_millis: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct TrashMeta {
    id: String,
    name: String,
    original_path: String,
    relative: String,
    vault_root: String,
    kind: TrashKind,
    deleted_millis: u64,
}

impl From<&TrashMeta> for TrashEntryDto {
    fn from(meta: &TrashMeta) -> Self {
        Self {
            id: meta.id.clone(),
            name: meta.name.clone(),
            original_path: meta.original_path.clone(),
            relative: meta.relative.clone(),
            kind: meta.kind,
            deleted_millis: meta.deleted_millis,
        }
    }
}

/// Trash directory rooted at the app data directory.
#[derive(Debug, Clone)]
pub struct TrashStore {
    root: PathBuf,
}

impl TrashStore {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    fn entries_dir(&self) -> PathBuf {
        self.root.join("entries")
    }

    fn entry_dir(&self, id: &str) -> PathBuf {
        self.entries_dir().join(id)
    }

    fn payload_path(&self, id: &str) -> PathBuf {
        self.entry_dir(id).join("payload")
    }

    fn meta_path(&self, id: &str) -> PathBuf {
        self.entry_dir(id).join("meta.json")
    }

    /// Move a note or folder into the trash and return its entry.
    pub fn add(
        &self,
        vault_root: &Path,
        path: &Path,
        kind: TrashKind,
    ) -> Result<TrashEntryDto, RuntimeError> {
        if !path_in_vault(vault_root, path) {
            return Err(RuntimeError::InvalidPath {
                path: path.display().to_string(),
            });
        }
        let metadata = fs::symlink_metadata(path).map_err(|error| io_error(path, error))?;
        if metadata.file_type().is_symlink() {
            return Err(RuntimeError::InvalidPath {
                path: path.display().to_string(),
            });
        }
        if path == vault_root {
            return Err(RuntimeError::InvalidPath {
                path: path.display().to_string(),
            });
        }

        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .ok_or_else(|| RuntimeError::InvalidPath {
                path: path.display().to_string(),
            })?;
        let id = new_id();
        let entry_dir = self.entry_dir(&id);
        fs::create_dir_all(&entry_dir).map_err(|error| io_error(&entry_dir, error))?;

        let meta = TrashMeta {
            id: id.clone(),
            name,
            original_path: path.display().to_string(),
            relative: relative_display(vault_root, path),
            vault_root: vault_root.display().to_string(),
            kind,
            deleted_millis: now_millis(),
        };
        if let Err(error) = write_meta(&self.meta_path(&id), &meta) {
            let _ = fs::remove_dir_all(&entry_dir);
            return Err(error);
        }

        if let Err(error) = move_path(path, &self.payload_path(&id)) {
            let _ = fs::remove_dir_all(&entry_dir);
            return Err(error);
        }

        Ok(TrashEntryDto::from(&meta))
    }

    /// List entries that belong to this vault, newest first.
    pub fn list(&self, vault_root: &Path) -> Result<Vec<TrashEntryDto>, RuntimeError> {
        let mut entries = Vec::new();
        let directory = self.entries_dir();
        let reader = match fs::read_dir(&directory) {
            Ok(reader) => reader,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(entries),
            Err(error) => return Err(io_error(&directory, error)),
        };

        for entry in reader.flatten() {
            let id = entry.file_name().to_string_lossy().into_owned();
            if !valid_id(&id) {
                continue;
            }
            let Some(meta) = read_meta(&self.meta_path(&id)) else {
                continue;
            };
            if meta.vault_root != vault_root.display().to_string() {
                continue;
            }
            if !self.payload_path(&id).exists() {
                continue;
            }
            entries.push(TrashEntryDto::from(&meta));
        }

        entries.sort_by_key(|entry| std::cmp::Reverse(entry.deleted_millis));
        Ok(entries)
    }

    /// Restore an entry to its original path, adding a suffix on conflict.
    pub fn restore(&self, vault_root: &Path, id: &str) -> Result<String, RuntimeError> {
        self.restore_inner(vault_root, id, true)
    }

    /// Restore an entry exactly where it came from, refusing to overwrite a
    /// path that now exists. Undo uses this instead of [`Self::restore`].
    pub fn restore_exact(&self, vault_root: &Path, id: &str) -> Result<String, RuntimeError> {
        self.restore_inner(vault_root, id, false)
    }

    fn restore_inner(
        &self,
        vault_root: &Path,
        id: &str,
        unique_on_conflict: bool,
    ) -> Result<String, RuntimeError> {
        let meta = match self.meta_for(vault_root, id) {
            Ok(meta) => meta,
            Err(_) if !unique_on_conflict => {
                return Err(RuntimeError::UndoUnavailable {
                    reason: "Cannot undo: the deleted item is no longer in the trash.".to_string(),
                });
            }
            Err(error) => return Err(error),
        };
        if !unique_on_conflict && !self.payload_path(id).exists() {
            return Err(RuntimeError::UndoUnavailable {
                reason: format!(
                    "Cannot undo: the trash entry for “{}” is no longer available.",
                    meta.name
                ),
            });
        }
        let original = PathBuf::from(&meta.original_path);
        let name = original
            .file_name()
            .map(|name| name.to_os_string())
            .or_else(|| Some(meta.name.clone().into()))
            .ok_or_else(|| RuntimeError::InvalidPath {
                path: meta.original_path.clone(),
            })?;
        let parent = original.parent().ok_or_else(|| RuntimeError::InvalidPath {
            path: meta.original_path.clone(),
        })?;
        fs::create_dir_all(parent).map_err(|error| io_error(parent, error))?;
        let canonical_parent =
            nodlith_core::paths::canonicalize(parent).map_err(|error| io_error(parent, error))?;
        if !path_in_vault(vault_root, &canonical_parent) {
            return Err(RuntimeError::InvalidPath {
                path: parent.display().to_string(),
            });
        }

        let mut target = canonical_parent.join(name);
        if target.exists() {
            if !unique_on_conflict {
                return Err(RuntimeError::AlreadyExists {
                    path: target.display().to_string(),
                });
            }
            target = unique_restore_path(&target, meta.kind);
        }

        move_path(&self.payload_path(id), &target)?;
        let entry_dir = self.entry_dir(id);
        fs::remove_dir_all(&entry_dir).map_err(|error| io_error(&entry_dir, error))?;
        Ok(target.display().to_string())
    }

    /// Permanently remove one entry.
    pub fn purge(&self, vault_root: &Path, id: &str) -> Result<(), RuntimeError> {
        self.meta_for(vault_root, id)?;
        let entry_dir = self.entry_dir(id);
        fs::remove_dir_all(&entry_dir).map_err(|error| io_error(&entry_dir, error))
    }

    /// Permanently remove every entry that belongs to this vault.
    pub fn empty(&self, vault_root: &Path) -> Result<usize, RuntimeError> {
        let entries = self.list(vault_root)?;
        let mut removed = 0;
        for entry in entries {
            let entry_dir = self.entry_dir(&entry.id);
            if fs::remove_dir_all(&entry_dir).is_ok() {
                removed += 1;
            }
        }
        Ok(removed)
    }

    fn meta_for(&self, vault_root: &Path, id: &str) -> Result<TrashMeta, RuntimeError> {
        if !valid_id(id) {
            return Err(RuntimeError::InvalidPath {
                path: id.to_string(),
            });
        }
        let meta = read_meta(&self.meta_path(id)).ok_or_else(|| RuntimeError::InvalidPath {
            path: id.to_string(),
        })?;
        if meta.vault_root != vault_root.display().to_string() {
            return Err(RuntimeError::InvalidPath {
                path: id.to_string(),
            });
        }
        Ok(meta)
    }
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '-')
}

fn new_id() -> String {
    let counter = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    format!("{:013}-{counter:04}", now_millis())
}

fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(0)
}

fn write_meta(path: &Path, meta: &TrashMeta) -> Result<(), RuntimeError> {
    let json = serde_json::to_string_pretty(meta).map_err(|error| RuntimeError::Internal {
        detail: format!("cannot encode trash metadata: {error}"),
    })?;
    fs::write(path, json).map_err(|error| io_error(path, error))
}

fn read_meta(path: &Path) -> Option<TrashMeta> {
    let source = fs::read_to_string(path).ok()?;
    serde_json::from_str(&source).ok()
}

fn io_error(path: &Path, error: impl ToString) -> RuntimeError {
    RuntimeError::Io {
        path: path.display().to_string(),
        detail: error.to_string(),
    }
}

fn unique_restore_path(target: &Path, kind: TrashKind) -> PathBuf {
    let parent = target.parent().unwrap_or(Path::new(""));
    let file_name = target
        .file_name()
        .map(|value| value.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Restored".to_string());
    let (stem, extension) = match kind {
        TrashKind::Note => {
            let stem = target
                .file_stem()
                .map(|value| value.to_string_lossy().into_owned())
                .unwrap_or_else(|| file_name.clone());
            let extension = target
                .extension()
                .map(|value| value.to_string_lossy().into_owned());
            (stem, extension)
        }
        TrashKind::Folder => (file_name, None),
    };

    for index in 1..=1000 {
        let suffix = if index == 1 {
            " (restored)".to_string()
        } else {
            format!(" (restored {index})")
        };
        let name = match &extension {
            Some(extension) => format!("{stem}{suffix}.{extension}"),
            None => format!("{stem}{suffix}"),
        };
        let candidate = parent.join(name);
        if !candidate.exists() {
            return candidate;
        }
    }

    parent.join(format!("{stem} (restored)"))
}

fn move_path(source: &Path, destination: &Path) -> Result<(), RuntimeError> {
    if fs::rename(source, destination).is_ok() {
        return Ok(());
    }

    let result = if source.is_dir() {
        copy_tree(source, destination).and_then(|()| fs::remove_dir_all(source))
    } else {
        fs::copy(source, destination)
            .map(|_| ())
            .and_then(|()| fs::remove_file(source))
    };

    if let Err(error) = result {
        if destination.is_dir() {
            let _ = fs::remove_dir_all(destination);
        } else {
            let _ = fs::remove_file(destination);
        }
        return Err(io_error(source, error));
    }
    Ok(())
}

fn copy_tree(source: &Path, destination: &Path) -> io::Result<()> {
    fs::create_dir_all(destination)?;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        if file_type.is_symlink() {
            return Err(io::Error::other(
                "cannot move a folder containing symbolic links across filesystems",
            ));
        }
        let target = destination.join(entry.file_name());
        if file_type.is_dir() {
            copy_tree(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    fn unique_directory(name: &str) -> PathBuf {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "nodlith-trash-test-{}-{id}-{name}",
            std::process::id()
        ));
        fs::create_dir_all(&path).expect("create test directory");
        path
    }

    #[test]
    fn trashes_and_restores_a_note() {
        let root = unique_directory("note");
        let store = TrashStore::new(root.join("trash"));
        let note = root.join("note.md");
        fs::write(&note, "# Note\n").expect("write note");

        let entry = store
            .add(&root, &note, TrashKind::Note)
            .expect("trash note");
        assert!(!note.exists());
        assert_eq!(entry.name, "note.md");
        assert_eq!(store.list(&root).expect("list").len(), 1);

        let restored = store.restore(&root, &entry.id).expect("restore");
        assert_eq!(Path::new(&restored), note);
        assert_eq!(fs::read_to_string(&note).expect("read"), "# Note\n");
        assert!(store.list(&root).expect("list").is_empty());

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn restores_with_a_suffix_on_conflict() {
        let root = unique_directory("conflict");
        let store = TrashStore::new(root.join("trash"));
        let note = root.join("note.md");
        fs::write(&note, "old").expect("write note");
        let entry = store
            .add(&root, &note, TrashKind::Note)
            .expect("trash note");
        fs::write(&note, "new").expect("write replacement");

        let restored = store.restore(&root, &entry.id).expect("restore");
        assert!(restored.contains("note (restored).md"));
        assert_eq!(fs::read_to_string(&note).expect("read"), "new");
        assert_eq!(fs::read_to_string(&restored).expect("read"), "old");

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn trashes_and_restores_a_folder_tree() {
        let root = unique_directory("folder");
        let folder = root.join("old");
        fs::create_dir_all(folder.join("nested")).expect("create folder");
        fs::write(folder.join("nested/child.md"), "child").expect("write child");
        let store = TrashStore::new(root.join("trash"));

        let entry = store
            .add(&root, &folder, TrashKind::Folder)
            .expect("trash folder");
        assert!(!folder.exists());
        assert_eq!(store.list(&root).expect("list")[0].kind, TrashKind::Folder);

        let restored = store.restore(&root, &entry.id).expect("restore");
        assert!(Path::new(&restored).join("nested/child.md").is_file());

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn purges_and_empties_entries() {
        let root = unique_directory("purge");
        let store = TrashStore::new(root.join("trash"));
        let first = root.join("one.md");
        let second = root.join("two.md");
        fs::write(&first, "1").expect("write first");
        fs::write(&second, "2").expect("write second");
        let first_entry = store
            .add(&root, &first, TrashKind::Note)
            .expect("trash first");
        store
            .add(&root, &second, TrashKind::Note)
            .expect("trash second");

        store.purge(&root, &first_entry.id).expect("purge");
        assert_eq!(store.list(&root).expect("list").len(), 1);
        assert_eq!(store.empty(&root).expect("empty"), 1);
        assert!(store.list(&root).expect("list").is_empty());

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn rejects_paths_outside_the_vault() {
        let root = unique_directory("outside");
        let store = TrashStore::new(root.join("trash"));

        assert!(matches!(
            store.add(&root, Path::new("/etc/hosts"), TrashKind::Note),
            Err(RuntimeError::InvalidPath { .. })
        ));

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn keeps_vaults_separate() {
        let root = unique_directory("vaults");
        let other = unique_directory("other-vault");
        let store = TrashStore::new(root.join("trash"));
        let note = root.join("note.md");
        fs::write(&note, "x").expect("write");
        let entry = store.add(&root, &note, TrashKind::Note).expect("trash");

        assert!(store.list(&other).expect("list other").is_empty());
        assert!(store.restore(&other, &entry.id).is_err());

        let _ = fs::remove_dir_all(root);
        let _ = fs::remove_dir_all(other);
    }
}
