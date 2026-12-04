//! Testable workspace runtime for the Tauri shell.
//!
//! This crate owns the open vault, index, path checks, and command-level
//! operations. It has no Tauri dependency, so it can be unit-tested without a
//! desktop webview.

pub mod trash;

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use nodlith_core::dto::{
    GraphDto, NoteDocumentDto, NoteSummaryDto, SavedNoteDto, SearchHitDto, TagGroupDto,
    UnresolvedLinkDto, VaultSummaryDto, graph_dto, path_in_vault, system_time_from_millis,
    tag_groups, vault_summary,
};
use nodlith_core::graph::rewrite_link_targets;
use nodlith_core::index::VaultIndex;
use nodlith_core::markdown::{NoteName, NoteNameError, extract_tags};
use nodlith_core::vault::{Vault, VaultError, WriteError, relative_display, title_from_path};
use nodlith_storage::filesystem;
use serde::Serialize;

pub use trash::{TrashEntryDto, TrashKind, TrashStore};

#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum RuntimeError {
    NoVault,
    VaultNotFound { path: String },
    NotADirectory { path: String },
    NotAFile { path: String },
    InvalidUtf8 { path: String },
    InvalidPath { path: String },
    Io { path: String, detail: String },
    WriteConflict { path: String },
    AlreadyExists { path: String },
    NoteNameInvalid { reason: String },
    UndoUnavailable { reason: String },
    Internal { detail: String },
}

impl RuntimeError {
    fn io(path: &Path, detail: impl ToString) -> Self {
        Self::Io {
            path: path.display().to_string(),
            detail: detail.to_string(),
        }
    }
}

impl From<VaultError> for RuntimeError {
    fn from(error: VaultError) -> Self {
        match error {
            VaultError::NotFound(path) => Self::VaultNotFound {
                path: path.display().to_string(),
            },
            VaultError::NotADirectory(path) => Self::NotADirectory {
                path: path.display().to_string(),
            },
            VaultError::NotAFile(path) => Self::NotAFile {
                path: path.display().to_string(),
            },
            VaultError::InvalidUtf8(path) => Self::InvalidUtf8 {
                path: path.display().to_string(),
            },
            VaultError::Io { path, source } => Self::io(&path, source),
        }
    }
}

impl From<WriteError> for RuntimeError {
    fn from(error: WriteError) -> Self {
        match error {
            WriteError::Conflict => Self::WriteConflict {
                path: String::new(),
            },
            WriteError::AlreadyExists(path) => Self::AlreadyExists {
                path: path.display().to_string(),
            },
            WriteError::NotAFile(path) => Self::NotAFile {
                path: path.display().to_string(),
            },
            WriteError::Io { path, source } => Self::io(&path, source),
        }
    }
}

impl From<NoteNameError> for RuntimeError {
    fn from(error: NoteNameError) -> Self {
        Self::NoteNameInvalid {
            reason: error.to_string(),
        }
    }
}

/// How many operations each direction of the undo history keeps.
const JOURNAL_LIMIT: usize = 50;

/// A completed delete, rename, or move that the runtime can reverse.
#[derive(Clone, Debug)]
enum JournalEntry {
    Trashed {
        id: String,
        kind: TrashKind,
    },
    Renamed {
        from: PathBuf,
        to: PathBuf,
        old_name: String,
        is_dir: bool,
    },
    Moved {
        from: PathBuf,
        to: PathBuf,
        is_dir: bool,
    },
}

/// An undone operation that the runtime can apply again.
#[derive(Clone, Debug)]
enum RedoEntry {
    Trashed {
        path: PathBuf,
        kind: TrashKind,
    },
    Renamed {
        from: PathBuf,
        to: PathBuf,
        old_name: String,
        is_dir: bool,
    },
    Moved {
        from: PathBuf,
        to: PathBuf,
        is_dir: bool,
    },
}

/// Whether the undo and redo stacks have entries, mirrored in
/// `src-ui/src/types.ts`.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryStateDto {
    pub can_undo: bool,
    pub can_redo: bool,
}

/// What undo or redo changed, mirrored in `src-ui/src/types.ts`.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UndoOutcomeDto {
    /// `delete`, `rename`, or `move`.
    pub kind: &'static str,
    /// The path the entry was at before undo, when it still existed.
    pub from_path: Option<String>,
    /// The path the entry was restored to.
    pub to_path: Option<String>,
    pub is_dir: bool,
}

struct RenameInfo<'a> {
    old_path: &'a Path,
    is_dir: bool,
    old_title: &'a str,
    new_title: &'a str,
    old_file_name: Option<&'a str>,
    new_file_name: Option<&'a str>,
    old_relative: &'a str,
    new_relative: &'a str,
}

struct RenameOutcome {
    old_path: PathBuf,
    new_path: PathBuf,
    old_name: String,
    is_dir: bool,
    changed: bool,
}

struct MoveOutcome {
    old_path: PathBuf,
    new_path: PathBuf,
    is_dir: bool,
    changed: bool,
}

#[derive(Default)]
pub struct Workspace {
    root: Option<PathBuf>,
    vault: Option<Vault>,
    index: Option<VaultIndex>,
    journal: VecDeque<JournalEntry>,
    redo: VecDeque<RedoEntry>,
}

impl Workspace {
    pub fn is_open(&self) -> bool {
        self.vault.is_some()
    }

    /// The canonical root of the open vault, if any.
    pub fn root(&self) -> Option<&Path> {
        self.root.as_deref()
    }

    pub fn open(&mut self, path: &Path) -> Result<VaultSummaryDto, RuntimeError> {
        let root = nodlith_core::paths::canonicalize(path)
            .map_err(|error| RuntimeError::io(path, error))?;
        let vault = filesystem::scan_vault(&root)?;
        let index = filesystem::index::build_index(&root, &vault.files);
        let summary = vault_summary(&vault);
        // A refresh reopens the same vault and must keep its undo history.
        let different_vault = self.root.as_deref() != Some(root.as_path());
        self.root = Some(root);
        self.vault = Some(vault);
        self.index = Some(index);
        if different_vault {
            self.journal.clear();
            self.redo.clear();
        }
        Ok(summary)
    }

    pub fn close(&mut self) {
        self.root = None;
        self.vault = None;
        self.index = None;
        self.journal.clear();
        self.redo.clear();
    }

    pub fn list_notes(&self) -> Result<Vec<NoteSummaryDto>, RuntimeError> {
        let vault = self.vault.as_ref().ok_or(RuntimeError::NoVault)?;
        Ok(vault.files.iter().map(NoteSummaryDto::from).collect())
    }

    pub fn read_note(&self, path: &Path) -> Result<NoteDocumentDto, RuntimeError> {
        let path = self.validate_note_path(path)?;
        let document = filesystem::read_document(&path)?;
        Ok(NoteDocumentDto::from(&document))
    }

    pub fn save_note(
        &mut self,
        path: &Path,
        content: &str,
        expected_modified_millis: Option<u64>,
        force: bool,
    ) -> Result<SavedNoteDto, RuntimeError> {
        let path = self.validate_note_path(path)?;
        let expected = expected_modified_millis.and_then(system_time_from_millis);
        let saved = filesystem::save_document(&path, content, expected, force)?;
        self.update_index(&path, content);
        Ok(SavedNoteDto::from(&saved))
    }

    pub fn create_note(&mut self, name: &str) -> Result<SavedNoteDto, RuntimeError> {
        self.create_note_in(None, name)
    }

    pub fn create_note_in(
        &mut self,
        folder: Option<&Path>,
        name: &str,
    ) -> Result<SavedNoteDto, RuntimeError> {
        let parent = match folder {
            Some(folder) => self.validate_directory(folder)?,
            None => self.root.clone().ok_or(RuntimeError::NoVault)?,
        };
        let name = NoteName::parse(name)?;
        let path = name.under(&parent);
        let saved = filesystem::create_document(&path)?;
        self.redo.clear();
        self.rescan()?;
        Ok(SavedNoteDto::from(&saved))
    }

    pub fn resolve_vault_path(&self, path: &Path) -> Result<PathBuf, RuntimeError> {
        let root = self.root.as_ref().ok_or(RuntimeError::NoVault)?;
        let canonical = nodlith_core::paths::canonicalize(path)
            .map_err(|error| RuntimeError::io(path, error))?;
        if !path_in_vault(root, &canonical) {
            return Err(RuntimeError::InvalidPath {
                path: path.display().to_string(),
            });
        }
        Ok(canonical)
    }

    pub fn trash_note(
        &mut self,
        path: &Path,
        trash_root: &Path,
    ) -> Result<TrashEntryDto, RuntimeError> {
        let entry = self.trash_note_inner(path, trash_root)?;
        self.record_journal(JournalEntry::Trashed {
            id: entry.id.clone(),
            kind: TrashKind::Note,
        });
        Ok(entry)
    }

    fn trash_note_inner(
        &mut self,
        path: &Path,
        trash_root: &Path,
    ) -> Result<TrashEntryDto, RuntimeError> {
        let canonical = self.validate_note_path(path)?;
        let metadata =
            std::fs::symlink_metadata(path).map_err(|error| RuntimeError::io(path, error))?;
        if metadata.file_type().is_symlink() {
            return Err(RuntimeError::InvalidPath {
                path: path.display().to_string(),
            });
        }
        if !canonical.is_file() {
            return Err(RuntimeError::NotAFile {
                path: canonical.display().to_string(),
            });
        }
        let root = self.root.clone().ok_or(RuntimeError::NoVault)?;
        let entry = TrashStore::new(trash_root).add(&root, &canonical, TrashKind::Note)?;
        self.rescan()?;
        Ok(entry)
    }

    pub fn trash_folder(
        &mut self,
        path: &Path,
        trash_root: &Path,
    ) -> Result<TrashEntryDto, RuntimeError> {
        let entry = self.trash_folder_inner(path, trash_root)?;
        self.record_journal(JournalEntry::Trashed {
            id: entry.id.clone(),
            kind: TrashKind::Folder,
        });
        Ok(entry)
    }

    fn trash_folder_inner(
        &mut self,
        path: &Path,
        trash_root: &Path,
    ) -> Result<TrashEntryDto, RuntimeError> {
        let root = self.root.clone().ok_or(RuntimeError::NoVault)?;
        let metadata =
            std::fs::symlink_metadata(path).map_err(|error| RuntimeError::io(path, error))?;
        if metadata.file_type().is_symlink() {
            return Err(RuntimeError::InvalidPath {
                path: path.display().to_string(),
            });
        }
        let target = self.resolve_vault_path(path)?;
        if target == root {
            return Err(RuntimeError::InvalidPath {
                path: path.display().to_string(),
            });
        }
        if !target.is_dir() {
            return Err(RuntimeError::NotADirectory {
                path: target.display().to_string(),
            });
        }
        let entry = TrashStore::new(trash_root).add(&root, &target, TrashKind::Folder)?;
        self.rescan()?;
        Ok(entry)
    }

    pub fn list_trash(&self, trash_root: &Path) -> Result<Vec<TrashEntryDto>, RuntimeError> {
        let root = self.root.as_ref().ok_or(RuntimeError::NoVault)?;
        TrashStore::new(trash_root).list(root)
    }

    pub fn restore_trash(&mut self, trash_root: &Path, id: &str) -> Result<String, RuntimeError> {
        let root = self.root.clone().ok_or(RuntimeError::NoVault)?;
        let restored = TrashStore::new(trash_root).restore(&root, id)?;
        self.redo.clear();
        self.rescan()?;
        Ok(restored)
    }

    pub fn purge_trash(&mut self, trash_root: &Path, id: &str) -> Result<(), RuntimeError> {
        let root = self.root.clone().ok_or(RuntimeError::NoVault)?;
        TrashStore::new(trash_root).purge(&root, id)?;
        self.redo.clear();
        Ok(())
    }

    pub fn empty_trash(&mut self, trash_root: &Path) -> Result<usize, RuntimeError> {
        let root = self.root.clone().ok_or(RuntimeError::NoVault)?;
        let removed = TrashStore::new(trash_root).empty(&root)?;
        self.redo.clear();
        self.rescan()?;
        Ok(removed)
    }

    pub fn create_folder(&mut self, parent: &Path, name: &str) -> Result<String, RuntimeError> {
        let parent = self.validate_directory(parent)?;
        let name = validate_folder_name(name)?;
        let path = parent.join(name);
        if path.exists() {
            return Err(RuntimeError::AlreadyExists {
                path: path.display().to_string(),
            });
        }
        std::fs::create_dir(&path).map_err(|error| RuntimeError::io(&path, error))?;
        self.redo.clear();
        self.rescan()?;
        Ok(path.display().to_string())
    }

    pub fn rename_entry(&mut self, path: &Path, new_name: &str) -> Result<String, RuntimeError> {
        let outcome = self.rename_entry_inner(path, new_name, false)?;
        if outcome.changed {
            self.record_journal(JournalEntry::Renamed {
                from: outcome.old_path,
                to: outcome.new_path.clone(),
                old_name: outcome.old_name,
                is_dir: outcome.is_dir,
            });
        }
        Ok(outcome.new_path.display().to_string())
    }

    /// Rename an entry and return the paths involved so the caller can journal
    /// and reverse it. `exact_file_name` keeps the original extension during an
    /// undo instead of normalizing a note name.
    fn rename_entry_inner(
        &mut self,
        path: &Path,
        new_name: &str,
        exact_file_name: bool,
    ) -> Result<RenameOutcome, RuntimeError> {
        let root = self.root.clone().ok_or(RuntimeError::NoVault)?;
        let old_path = self.resolve_vault_path(path)?;
        if old_path == root {
            return Err(RuntimeError::InvalidPath {
                path: path.display().to_string(),
            });
        }
        let metadata =
            std::fs::symlink_metadata(path).map_err(|error| RuntimeError::io(path, error))?;
        if metadata.file_type().is_symlink() {
            return Err(RuntimeError::InvalidPath {
                path: path.display().to_string(),
            });
        }
        let parent = old_path
            .parent()
            .ok_or_else(|| RuntimeError::InvalidPath {
                path: old_path.display().to_string(),
            })?
            .to_path_buf();
        let is_dir = metadata.is_dir();
        let old_name = old_path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .ok_or_else(|| RuntimeError::InvalidPath {
                path: old_path.display().to_string(),
            })?;

        let (new_path, new_title) = if is_dir {
            let name = validate_folder_name(new_name)?;
            (parent.join(name), None)
        } else if exact_file_name {
            if new_name.is_empty() {
                return Err(RuntimeError::NoteNameInvalid {
                    reason: "Note name is empty.".to_string(),
                });
            }
            let path = parent.join(new_name);
            let title = title_from_path(&path);
            (path, Some(title))
        } else {
            let parsed = NoteName::parse(new_name)?;
            let path = parsed.under(&parent);
            let title = title_from_path(&path);
            (path, Some(title))
        };

        if new_path == old_path {
            return Ok(RenameOutcome {
                old_path,
                new_path,
                old_name,
                is_dir,
                changed: false,
            });
        }
        if new_path.exists() {
            return Err(RuntimeError::AlreadyExists {
                path: new_path.display().to_string(),
            });
        }

        let old_title = title_from_path(&old_path);
        let old_relative = relative_display(&root, &old_path);
        let new_relative = relative_display(&root, &new_path);
        let new_file_name = new_path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned());
        let replacements = self.link_replacements(RenameInfo {
            old_path: &old_path,
            is_dir,
            old_title: &old_title,
            new_title: new_title.as_deref().unwrap_or(&old_title),
            old_file_name: Some(old_name.as_str()),
            new_file_name: new_file_name.as_deref(),
            old_relative: &old_relative,
            new_relative: &new_relative,
        });

        std::fs::rename(&old_path, &new_path)
            .map_err(|error| RuntimeError::io(&old_path, error))?;

        if !replacements.is_empty()
            && let Err(error) = self.apply_link_replacements(&replacements, Some(&new_path))
        {
            self.rescan()?;
            return Err(error);
        }

        self.rescan()?;
        Ok(RenameOutcome {
            old_path,
            new_path,
            old_name,
            is_dir,
            changed: true,
        })
    }

    pub fn move_entry(&mut self, path: &Path, destination: &Path) -> Result<String, RuntimeError> {
        let outcome = self.move_entry_inner(path, destination)?;
        if outcome.changed {
            self.record_journal(JournalEntry::Moved {
                from: outcome.old_path,
                to: outcome.new_path.clone(),
                is_dir: outcome.is_dir,
            });
        }
        Ok(outcome.new_path.display().to_string())
    }

    fn move_entry_inner(
        &mut self,
        path: &Path,
        destination: &Path,
    ) -> Result<MoveOutcome, RuntimeError> {
        let root = self.root.clone().ok_or(RuntimeError::NoVault)?;
        let source = self.resolve_vault_path(path)?;
        if source == root {
            return Err(RuntimeError::InvalidPath {
                path: path.display().to_string(),
            });
        }
        let metadata =
            std::fs::symlink_metadata(path).map_err(|error| RuntimeError::io(path, error))?;
        if metadata.file_type().is_symlink() {
            return Err(RuntimeError::InvalidPath {
                path: path.display().to_string(),
            });
        }
        let destination = self.validate_directory(destination)?;
        let is_dir = metadata.is_dir();
        if is_dir && (destination == source || destination.starts_with(&source)) {
            return Err(RuntimeError::InvalidPath {
                path: destination.display().to_string(),
            });
        }
        let name = source
            .file_name()
            .map(|name| name.to_os_string())
            .ok_or_else(|| RuntimeError::InvalidPath {
                path: source.display().to_string(),
            })?;
        let new_path = destination.join(name);
        if new_path == source {
            return Ok(MoveOutcome {
                old_path: source,
                new_path,
                is_dir,
                changed: false,
            });
        }
        if new_path.exists() {
            return Err(RuntimeError::AlreadyExists {
                path: new_path.display().to_string(),
            });
        }

        let moved = self.moved_paths(&source, &new_path, is_dir);
        std::fs::rename(&source, &new_path).map_err(|error| RuntimeError::io(&source, error))?;

        if let Err(error) = self.rewrite_after_move(&moved) {
            self.rescan()?;
            return Err(error);
        }

        self.rescan()?;
        Ok(MoveOutcome {
            old_path: source,
            new_path,
            is_dir,
            changed: true,
        })
    }

    /// Reverse the most recent delete, rename, or move.
    ///
    /// The operation is only moved to the redo stack after it succeeds, so a
    /// conflict can be fixed and the undo retried. Nothing is overwritten.
    pub fn undo_last(&mut self, trash_root: &Path) -> Result<Option<UndoOutcomeDto>, RuntimeError> {
        let Some(entry) = self.journal.back().cloned() else {
            return Ok(None);
        };
        let root = self.root.clone().ok_or(RuntimeError::NoVault)?;

        let (outcome, redo) = match entry {
            JournalEntry::Trashed { id, kind } => {
                let restored = TrashStore::new(trash_root).restore_exact(&root, &id)?;
                self.rescan()?;
                (
                    UndoOutcomeDto {
                        kind: "delete",
                        from_path: None,
                        to_path: Some(restored.clone()),
                        is_dir: kind == TrashKind::Folder,
                    },
                    RedoEntry::Trashed {
                        path: PathBuf::from(restored),
                        kind,
                    },
                )
            }
            JournalEntry::Renamed {
                from,
                to,
                old_name,
                is_dir,
            } => {
                self.ensure_undo_paths(&from, &to)?;
                let restored = self.rename_entry_inner(&to, &old_name, true)?;
                (
                    UndoOutcomeDto {
                        kind: "rename",
                        from_path: Some(to.display().to_string()),
                        to_path: Some(restored.new_path.display().to_string()),
                        is_dir,
                    },
                    RedoEntry::Renamed {
                        from,
                        to,
                        old_name,
                        is_dir,
                    },
                )
            }
            JournalEntry::Moved { from, to, is_dir } => {
                self.ensure_undo_paths(&from, &to)?;
                let destination = from.parent().ok_or_else(|| RuntimeError::InvalidPath {
                    path: from.display().to_string(),
                })?;
                let restored = self.move_entry_inner(&to, destination)?;
                (
                    UndoOutcomeDto {
                        kind: "move",
                        from_path: Some(to.display().to_string()),
                        to_path: Some(restored.new_path.display().to_string()),
                        is_dir,
                    },
                    RedoEntry::Moved { from, to, is_dir },
                )
            }
        };

        self.journal.pop_back();
        self.push_redo(redo);
        Ok(Some(outcome))
    }

    /// Apply the most recently undone delete, rename, or move again.
    ///
    /// The redo entry is only moved back to the undo journal after it succeeds.
    /// A missing source or an existing destination is reported without touching
    /// either path.
    pub fn redo_last(&mut self, trash_root: &Path) -> Result<Option<UndoOutcomeDto>, RuntimeError> {
        let Some(entry) = self.redo.back().cloned() else {
            return Ok(None);
        };
        let _root = self.root.clone().ok_or(RuntimeError::NoVault)?;

        let (outcome, journal) = match entry {
            RedoEntry::Trashed { path, kind } => {
                if !path.exists() {
                    return Err(RuntimeError::UndoUnavailable {
                        reason: format!("Cannot redo: {} no longer exists.", path.display()),
                    });
                }
                let trashed = match kind {
                    TrashKind::Note => self.trash_note_inner(&path, trash_root)?,
                    TrashKind::Folder => self.trash_folder_inner(&path, trash_root)?,
                };
                (
                    UndoOutcomeDto {
                        kind: "delete",
                        from_path: Some(path.display().to_string()),
                        to_path: None,
                        is_dir: kind == TrashKind::Folder,
                    },
                    JournalEntry::Trashed {
                        id: trashed.id,
                        kind,
                    },
                )
            }
            RedoEntry::Renamed {
                from,
                to,
                old_name,
                is_dir,
            } => {
                self.ensure_redo_paths(&from, &to)?;
                let target = to
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .ok_or_else(|| RuntimeError::InvalidPath {
                        path: to.display().to_string(),
                    })?;
                let renamed = self.rename_entry_inner(&from, &target, true)?;
                (
                    UndoOutcomeDto {
                        kind: "rename",
                        from_path: Some(from.display().to_string()),
                        to_path: Some(renamed.new_path.display().to_string()),
                        is_dir,
                    },
                    JournalEntry::Renamed {
                        from,
                        to: renamed.new_path,
                        old_name,
                        is_dir,
                    },
                )
            }
            RedoEntry::Moved { from, to, is_dir } => {
                self.ensure_redo_paths(&from, &to)?;
                let destination = to.parent().ok_or_else(|| RuntimeError::InvalidPath {
                    path: to.display().to_string(),
                })?;
                let moved = self.move_entry_inner(&from, destination)?;
                (
                    UndoOutcomeDto {
                        kind: "move",
                        from_path: Some(from.display().to_string()),
                        to_path: Some(moved.new_path.display().to_string()),
                        is_dir,
                    },
                    JournalEntry::Moved {
                        from,
                        to: moved.new_path,
                        is_dir,
                    },
                )
            }
        };

        self.redo.pop_back();
        self.push_journal(journal);
        Ok(Some(outcome))
    }

    pub fn history_state(&self) -> HistoryStateDto {
        HistoryStateDto {
            can_undo: !self.journal.is_empty(),
            can_redo: !self.redo.is_empty(),
        }
    }

    fn ensure_undo_paths(&self, restored: &Path, current: &Path) -> Result<(), RuntimeError> {
        if !current.exists() {
            return Err(RuntimeError::UndoUnavailable {
                reason: format!("Cannot undo: {} no longer exists.", current.display()),
            });
        }
        if restored.exists() {
            return Err(RuntimeError::AlreadyExists {
                path: restored.display().to_string(),
            });
        }
        Ok(())
    }

    fn ensure_redo_paths(&self, current: &Path, target: &Path) -> Result<(), RuntimeError> {
        if !current.exists() {
            return Err(RuntimeError::UndoUnavailable {
                reason: format!("Cannot redo: {} no longer exists.", current.display()),
            });
        }
        if target.exists() {
            return Err(RuntimeError::AlreadyExists {
                path: target.display().to_string(),
            });
        }
        Ok(())
    }

    fn record_journal(&mut self, entry: JournalEntry) {
        self.redo.clear();
        self.push_journal(entry);
    }

    fn push_journal(&mut self, entry: JournalEntry) {
        if self.journal.len() == JOURNAL_LIMIT {
            self.journal.pop_front();
        }
        self.journal.push_back(entry);
    }

    fn push_redo(&mut self, entry: RedoEntry) {
        if self.redo.len() == JOURNAL_LIMIT {
            self.redo.pop_front();
        }
        self.redo.push_back(entry);
    }

    fn moved_paths(
        &self,
        source: &Path,
        new_path: &Path,
        is_dir: bool,
    ) -> HashMap<PathBuf, PathBuf> {
        let mut moved = HashMap::new();
        moved.insert(source.to_path_buf(), new_path.to_path_buf());
        if is_dir && let Some(index) = self.index.as_ref() {
            for path in index.documents.keys() {
                if let Ok(relative) = path.strip_prefix(source) {
                    moved.insert(path.clone(), new_path.join(relative));
                }
            }
        }
        moved
    }

    fn rewrite_after_move(&self, moved: &HashMap<PathBuf, PathBuf>) -> Result<(), RuntimeError> {
        let Some(index) = self.index.as_ref() else {
            return Ok(());
        };
        let Some(root) = self.root.as_ref() else {
            return Ok(());
        };

        for (old_document_path, document) in &index.documents {
            let new_document_path = moved
                .get(old_document_path)
                .cloned()
                .unwrap_or_else(|| old_document_path.clone());
            let document_moved = new_document_path != *old_document_path;
            let from_relative = relative_display(root, &new_document_path);
            let mut replacements = HashMap::new();

            for link in &document.links {
                let Some(target) = link.target.as_ref() else {
                    continue;
                };
                let target_moved = moved.get(target);
                if !document_moved && target_moved.is_none() {
                    continue;
                }
                if !is_path_link(&link.raw) {
                    continue;
                }

                let new_target = target_moved.cloned().unwrap_or_else(|| target.clone());
                let target_relative = relative_display(root, &new_target);
                let new_path_part = relative_link_path(&from_relative, &target_relative);
                let suffix = link_suffix(&link.raw);
                let new_raw = format!("{new_path_part}{suffix}");
                if new_raw != link.raw {
                    replacements.insert(link.raw.to_lowercase(), new_raw);
                }
            }

            if replacements.is_empty() {
                continue;
            }
            let source_path = if new_document_path.exists() {
                &new_document_path
            } else {
                old_document_path
            };
            let Ok(content) = std::fs::read_to_string(source_path) else {
                continue;
            };
            let rewritten = rewrite_link_targets(&content, &replacements);
            if rewritten != content {
                filesystem::save_document(&new_document_path, &rewritten, None, true)?;
            }
        }

        Ok(())
    }

    fn link_replacements(&self, info: RenameInfo<'_>) -> HashMap<String, String> {
        let Some(index) = self.index.as_ref() else {
            return HashMap::new();
        };
        let mut replacements = HashMap::new();
        let old_prefix = format!("{}/", info.old_relative);
        let new_prefix = format!("{}/", info.new_relative);

        for document in index.documents.values() {
            for link in &document.links {
                let matches = if info.is_dir {
                    link.target
                        .as_ref()
                        .is_some_and(|target| target.starts_with(info.old_path))
                } else {
                    link.target.as_deref() == Some(info.old_path)
                };
                if !matches {
                    continue;
                }
                let rewritten = if info.is_dir {
                    rewrite_folder_target(
                        &link.raw,
                        &old_prefix,
                        &new_prefix,
                        info.old_relative,
                        info.new_relative,
                    )
                } else {
                    rewrite_file_target(
                        &link.raw,
                        info.old_title,
                        info.new_title,
                        info.old_file_name.unwrap_or(""),
                        info.new_file_name.unwrap_or(""),
                    )
                };
                if let Some(rewritten) = rewritten
                    && rewritten != link.raw
                {
                    replacements
                        .entry(link.raw.to_lowercase())
                        .or_insert(rewritten);
                }
            }
        }

        replacements
    }

    fn apply_link_replacements(
        &self,
        replacements: &HashMap<String, String>,
        extra_path: Option<&Path>,
    ) -> Result<(), RuntimeError> {
        let Some(index) = self.index.as_ref() else {
            return Ok(());
        };
        let mut paths: Vec<PathBuf> = index.documents.keys().cloned().collect();
        if let Some(extra_path) = extra_path {
            paths.push(extra_path.to_path_buf());
        }
        for path in paths {
            let Ok(content) = std::fs::read_to_string(&path) else {
                continue;
            };
            let rewritten = rewrite_link_targets(&content, replacements);
            if rewritten != content {
                filesystem::save_document(&path, &rewritten, None, true)?;
            }
        }
        Ok(())
    }

    pub fn search(&self, query: &str) -> Result<Vec<SearchHitDto>, RuntimeError> {
        let index = self.index.as_ref().ok_or(RuntimeError::NoVault)?;
        let query = query.trim();
        if query.is_empty() {
            return Ok(Vec::new());
        }
        Ok(index.search(query).iter().map(SearchHitDto::from).collect())
    }

    pub fn tags(&self) -> Result<Vec<TagGroupDto>, RuntimeError> {
        let index = self.index.as_ref().ok_or(RuntimeError::NoVault)?;
        Ok(tag_groups(index))
    }

    pub fn graph(&self) -> Result<GraphDto, RuntimeError> {
        let index = self.index.as_ref().ok_or(RuntimeError::NoVault)?;
        Ok(graph_dto(index))
    }

    pub fn backlinks(&self, path: &Path) -> Result<Vec<NoteSummaryDto>, RuntimeError> {
        let index = self.index.as_ref().ok_or(RuntimeError::NoVault)?;
        Ok(index
            .backlinks_for(path)
            .iter()
            .filter_map(|backlink| index.documents.get(backlink))
            .map(|document| NoteSummaryDto {
                path: document.path.display().to_string(),
                title: document.title.clone(),
                relative: document.relative.clone(),
                bytes: document.content.len() as u64,
                tags: document.tags.clone(),
            })
            .collect())
    }

    pub fn unresolved_links(&self, path: &Path) -> Result<Vec<UnresolvedLinkDto>, RuntimeError> {
        let index = self.index.as_ref().ok_or(RuntimeError::NoVault)?;
        Ok(index
            .unresolved
            .iter()
            .filter(|link| link.source == path)
            .map(|link| UnresolvedLinkDto {
                source: link.source.display().to_string(),
                raw: link.raw.clone(),
            })
            .collect())
    }

    pub fn summary(&self) -> Result<VaultSummaryDto, RuntimeError> {
        let vault = self.vault.as_ref().ok_or(RuntimeError::NoVault)?;
        Ok(vault_summary(vault))
    }

    fn rescan(&mut self) -> Result<(), RuntimeError> {
        let root = self.root.clone().ok_or(RuntimeError::NoVault)?;
        let vault = filesystem::scan_vault(&root)?;
        let index = filesystem::index::build_index(&root, &vault.files);
        self.vault = Some(vault);
        self.index = Some(index);
        Ok(())
    }

    fn update_index(&mut self, path: &Path, content: &str) {
        let file = self
            .vault
            .as_ref()
            .and_then(|vault| vault.file(path))
            .cloned();
        if let (Some(index), Some(file)) = (self.index.as_mut(), file) {
            index.upsert_document(
                path.to_path_buf(),
                file.title,
                file.relative,
                content.to_string(),
                extract_tags(content),
            );
        }
    }

    fn validate_directory(&self, path: &Path) -> Result<PathBuf, RuntimeError> {
        let root = self.root.as_ref().ok_or(RuntimeError::NoVault)?;
        let canonical = nodlith_core::paths::canonicalize(path)
            .map_err(|error| RuntimeError::io(path, error))?;
        if !path_in_vault(root, &canonical) {
            return Err(RuntimeError::InvalidPath {
                path: path.display().to_string(),
            });
        }
        if !canonical.is_dir() {
            return Err(RuntimeError::NotADirectory {
                path: canonical.display().to_string(),
            });
        }
        Ok(canonical)
    }

    fn validate_note_path(&self, path: &Path) -> Result<PathBuf, RuntimeError> {
        let root = self.root.as_ref().ok_or(RuntimeError::NoVault)?;
        let canonical = nodlith_core::paths::canonicalize(path)
            .map_err(|error| RuntimeError::io(path, error))?;
        if !path_in_vault(root, &canonical) {
            return Err(RuntimeError::InvalidPath {
                path: path.display().to_string(),
            });
        }
        Ok(canonical)
    }
}

fn is_path_link(raw: &str) -> bool {
    let lower = raw.to_lowercase();
    raw.contains('/')
        || raw.contains('\\')
        || lower.ends_with(".md")
        || lower.ends_with(".markdown")
}

fn link_suffix(raw: &str) -> &str {
    raw.find(['#', '?'])
        .map(|index| &raw[index..])
        .unwrap_or("")
}

fn relative_link_path(from_document: &str, target: &str) -> String {
    let from_directory = from_document
        .rsplit_once('/')
        .map_or("", |(directory, _)| directory);
    let from_parts: Vec<&str> = from_directory
        .split('/')
        .filter(|part| !part.is_empty())
        .collect();
    let target_parts: Vec<&str> = target.split('/').filter(|part| !part.is_empty()).collect();
    let common = from_parts
        .iter()
        .zip(&target_parts)
        .take_while(|(left, right)| left == right)
        .count();

    let mut parts = vec![".."; from_parts.len().saturating_sub(common)];
    parts.extend(target_parts[common..].iter().copied());
    if parts.is_empty() {
        target.to_string()
    } else {
        parts.join("/")
    }
}

fn validate_folder_name(name: &str) -> Result<String, RuntimeError> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(RuntimeError::NoteNameInvalid {
            reason: "Folder name is empty.".to_string(),
        });
    }
    if trimmed.starts_with('.') {
        return Err(RuntimeError::NoteNameInvalid {
            reason: "Folder name cannot start with a dot.".to_string(),
        });
    }
    if trimmed.len() > 160 {
        return Err(RuntimeError::NoteNameInvalid {
            reason: "Folder name is too long.".to_string(),
        });
    }
    if trimmed
        .chars()
        .any(|character| character.is_control() || "/\\:*?\"<>|".contains(character))
    {
        return Err(RuntimeError::NoteNameInvalid {
            reason: "Folder name contains an invalid character.".to_string(),
        });
    }
    Ok(trimmed.to_string())
}

fn rewrite_file_target(
    raw: &str,
    old_title: &str,
    new_title: &str,
    old_file_name: &str,
    new_file_name: &str,
) -> Option<String> {
    let lower = raw.to_lowercase();
    let is_path = raw.contains('/')
        || raw.contains('\\')
        || lower.ends_with(".md")
        || lower.ends_with(".markdown");

    if is_path {
        if let Some(rewritten) = replace_last_ignore_ascii_case(raw, old_file_name, new_file_name) {
            return Some(rewritten);
        }
        let encoded_old = old_file_name.replace(' ', "%20");
        let encoded_new = new_file_name.replace(' ', "%20");
        if encoded_old != old_file_name
            && let Some(rewritten) = replace_last_ignore_ascii_case(raw, &encoded_old, &encoded_new)
        {
            return Some(rewritten);
        }
        let old_stem = old_file_name
            .rsplit_once('.')
            .map_or(old_file_name, |(stem, _)| stem);
        let new_stem = new_file_name
            .rsplit_once('.')
            .map_or(new_file_name, |(stem, _)| stem);
        return replace_last_path_segment(raw, old_stem, new_stem);
    }

    if raw.to_lowercase() == old_title.to_lowercase() {
        Some(new_title.to_string())
    } else {
        None
    }
}

fn rewrite_folder_target(
    raw: &str,
    old_prefix: &str,
    new_prefix: &str,
    old_relative: &str,
    new_relative: &str,
) -> Option<String> {
    if let Some(rest) = raw.strip_prefix(old_prefix) {
        return Some(format!("{new_prefix}{rest}"));
    }

    let old_prefix_bs = old_prefix.replace('/', "\\");
    let new_prefix_bs = new_prefix.replace('/', "\\");
    if let Some(rest) = raw.strip_prefix(&old_prefix_bs) {
        return Some(format!("{new_prefix_bs}{rest}"));
    }

    let old_name = old_relative.rsplit('/').next()?;
    let new_name = new_relative.rsplit('/').next()?;
    for prefix in [String::new(), "./".to_string(), "../".to_string()] {
        let old_segment = format!("{prefix}{old_name}/");
        if let Some(rest) = raw.strip_prefix(&old_segment) {
            return Some(format!("{prefix}{new_name}/{rest}"));
        }
    }

    None
}

fn replace_last_ignore_ascii_case(
    haystack: &str,
    needle: &str,
    replacement: &str,
) -> Option<String> {
    if needle.is_empty() {
        return None;
    }
    let lower = haystack.to_ascii_lowercase();
    let index = lower.rfind(&needle.to_ascii_lowercase())?;
    Some(format!(
        "{}{}{}",
        &haystack[..index],
        replacement,
        &haystack[index + needle.len()..]
    ))
}

fn replace_last_path_segment(raw: &str, old: &str, new: &str) -> Option<String> {
    let boundary = raw.rfind(['/', '\\']);
    let (prefix, segment) = match boundary {
        Some(index) => (&raw[..=index], &raw[index + 1..]),
        None => ("", raw),
    };
    if segment.eq_ignore_ascii_case(old) {
        Some(format!("{prefix}{new}"))
    } else {
        None
    }
}

/// Shared runtime handle used by Tauri commands.
#[derive(Default)]
pub struct SharedWorkspace {
    inner: Mutex<Workspace>,
}

impl SharedWorkspace {
    pub fn lock(&self) -> Result<std::sync::MutexGuard<'_, Workspace>, RuntimeError> {
        self.inner.lock().map_err(|_| RuntimeError::Internal {
            detail: "workspace lock poisoned".to_string(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_vault() -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "nodlith-runtime-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        ));
        std::fs::create_dir_all(root.join("notes")).expect("create vault");
        std::fs::write(
            root.join("notes/hello.md"),
            "---\ntags: [demo]\n---\n# Hello\n\n[[Second]]\n",
        )
        .expect("write note");
        std::fs::write(
            root.join("notes/Second.md"),
            "# Second\n\nBack to [[hello]].\n",
        )
        .expect("write second note");
        root
    }

    #[test]
    fn opens_a_vault_and_serves_notes() {
        let root = temp_vault();
        let mut workspace = Workspace::default();
        let summary = workspace.open(&root).expect("open vault");
        assert!(summary.note_count > 0);
        assert_eq!(summary.notes.len(), summary.note_count);

        let first = summary.notes.first().expect("note").clone();
        let document = workspace
            .read_note(Path::new(&first.path))
            .expect("read note");
        assert_eq!(document.title, first.title);

        let hits = workspace.search("Second").expect("search");
        assert!(!hits.is_empty());
        assert!(!workspace.tags().expect("tags").is_empty());
        let graph = workspace.graph().expect("graph");
        assert!(!graph.nodes.is_empty());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn commands_reject_paths_outside_the_vault() {
        let root = temp_vault();
        let mut workspace = Workspace::default();
        workspace.open(&root).expect("open temp vault");
        let error = workspace
            .read_note(Path::new("/etc/hosts"))
            .expect_err("outside path must fail");
        assert!(matches!(error, RuntimeError::InvalidPath { .. }));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn creates_and_saves_notes_inside_the_vault() {
        let root = temp_vault();
        let mut workspace = Workspace::default();
        workspace.open(&root).expect("open temp vault");

        let created = workspace.create_note("New Idea").expect("create note");
        assert!(created.path.ends_with("New Idea.md"));
        let saved = workspace
            .save_note(Path::new(&created.path), "# New\n", None, false)
            .expect("save note");
        assert_eq!(saved.bytes, 6);

        let document = workspace
            .read_note(Path::new(&created.path))
            .expect("read created");
        assert_eq!(document.content, "# New\n");

        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn creates_notes_inside_existing_folders() {
        let root = temp_vault();
        let mut workspace = Workspace::default();
        workspace.open(&root).expect("open temp vault");
        let folder = root.join("notes/nested");
        std::fs::create_dir_all(&folder).expect("create nested folder");

        let created = workspace
            .create_note_in(Some(&folder), "Inside")
            .expect("create note in folder");
        assert!(created.path.ends_with("notes/nested/Inside.md"));
        assert!(Path::new(&created.path).is_file());
        assert!(
            workspace
                .list_notes()
                .expect("list")
                .iter()
                .any(|note| note.path == created.path)
        );

        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn trashes_notes_and_restores_them() {
        let root = temp_vault();
        let trash = root.join(".trash-test");
        let mut workspace = Workspace::default();
        workspace.open(&root).expect("open temp vault");
        let before = workspace.list_notes().expect("list").len();
        let path = root.join("notes/Second.md");

        let entry = workspace.trash_note(&path, &trash).expect("trash note");

        assert!(!path.exists());
        assert_eq!(workspace.list_notes().expect("list").len(), before - 1);
        assert_eq!(workspace.list_trash(&trash).expect("list trash").len(), 1);

        let restored = workspace
            .restore_trash(&trash, &entry.id)
            .expect("restore note");
        assert!(Path::new(&restored).is_file());
        assert_eq!(workspace.list_notes().expect("list").len(), before);
        assert!(workspace.list_trash(&trash).expect("trash").is_empty());

        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn creates_folders_and_lists_them_in_summary() {
        let root = temp_vault();
        let mut workspace = Workspace::default();
        workspace.open(&root).expect("open temp vault");

        let created = workspace
            .create_folder(&root, "New Folder")
            .expect("create folder");
        assert!(Path::new(&created).is_dir());
        assert!(
            workspace
                .summary()
                .expect("summary")
                .folders
                .iter()
                .any(|folder| folder == "New Folder")
        );

        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn renames_notes_and_rewrites_wiki_and_markdown_links() {
        let root = temp_vault();
        std::fs::write(
            root.join("notes/Linker.md"),
            "[[Second]] and [second](Second.md) [lower](second.md)\n",
        )
        .expect("write linker");
        std::fs::write(
            root.join("notes/Second.md"),
            "# Second\n\nSelf [[Second]] and back to [[hello]].\n",
        )
        .expect("write second");
        let mut workspace = Workspace::default();
        workspace.open(&root).expect("open temp vault");

        let old = root.join("notes/Second.md");
        let renamed = workspace
            .rename_entry(&old, "Renamed")
            .expect("rename note");

        assert!(renamed.ends_with("Renamed.md"));
        assert!(!old.exists());
        let linker = std::fs::read_to_string(root.join("notes/Linker.md")).expect("read linker");
        assert!(linker.contains("[[Renamed]]"));
        assert!(linker.contains("[second](Renamed.md)"));
        assert!(linker.contains("[lower](Renamed.md)"));
        let hello = std::fs::read_to_string(root.join("notes/hello.md")).expect("read hello");
        assert!(hello.contains("[[Renamed]]"));
        let renamed_content =
            std::fs::read_to_string(root.join("notes/Renamed.md")).expect("read renamed");
        assert!(renamed_content.contains("[[Renamed]]"));

        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn renames_folders_and_updates_relative_links() {
        let root = temp_vault();
        std::fs::create_dir_all(root.join("notes/old")).expect("create old folder");
        std::fs::write(root.join("notes/old/child.md"), "# Child\n").expect("write child");
        std::fs::write(
            root.join("notes/Linker.md"),
            "[x](old/child.md) [y](<old/child.md>)\n",
        )
        .expect("write linker");
        let mut workspace = Workspace::default();
        workspace.open(&root).expect("open temp vault");

        let renamed = workspace
            .rename_entry(&root.join("notes/old"), "new")
            .expect("rename folder");

        assert!(renamed.ends_with("notes/new"));
        assert!(root.join("notes/new/child.md").is_file());
        let linker = std::fs::read_to_string(root.join("notes/Linker.md")).expect("read linker");
        assert!(linker.contains("[x](new/child.md)"));
        assert!(linker.contains("[y](<new/child.md>)"));

        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn trashes_folder_trees_and_restores_them() {
        let root = temp_vault();
        let trash = root.join(".trash-test");
        std::fs::create_dir_all(root.join("notes/old/nested")).expect("create nested folder");
        std::fs::write(root.join("notes/old/nested/child.md"), "# Child\n").expect("write child");
        let mut workspace = Workspace::default();
        workspace.open(&root).expect("open temp vault");
        let before = workspace.list_notes().expect("list").len();

        let entry = workspace
            .trash_folder(&root.join("notes/old"), &trash)
            .expect("trash folder");

        assert!(!root.join("notes/old").exists());
        assert_eq!(workspace.list_notes().expect("list").len(), before - 1);
        assert!(workspace.trash_folder(&root, &trash).is_err());

        let restored = workspace
            .restore_trash(&trash, &entry.id)
            .expect("restore folder");
        assert!(Path::new(&restored).join("nested/child.md").is_file());
        assert_eq!(workspace.list_notes().expect("list").len(), before);

        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn moves_notes_and_rewrites_relative_links() {
        let root = temp_vault();
        std::fs::create_dir_all(root.join("notes/nested")).expect("create nested folder");
        std::fs::write(
            root.join("notes/Mover.md"),
            "# Mover\n\n[[Second]] and [hello](hello.md)\n",
        )
        .expect("write mover");
        std::fs::write(root.join("notes/Other.md"), "[mover](Mover.md)\n").expect("write other");
        let mut workspace = Workspace::default();
        workspace.open(&root).expect("open temp vault");

        let moved = workspace
            .move_entry(&root.join("notes/Mover.md"), &root.join("notes/nested"))
            .expect("move note");

        assert!(moved.ends_with("notes/nested/Mover.md"));
        assert!(!root.join("notes/Mover.md").exists());
        let mover =
            std::fs::read_to_string(root.join("notes/nested/Mover.md")).expect("read mover");
        assert!(mover.contains("[[Second]]"));
        assert!(mover.contains("[hello](../hello.md)"));
        let other = std::fs::read_to_string(root.join("notes/Other.md")).expect("read other");
        assert!(other.contains("[mover](nested/Mover.md)"));

        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn moves_folders_and_rewrites_links_on_both_sides() {
        let root = temp_vault();
        std::fs::create_dir_all(root.join("notes/nested")).expect("create nested folder");
        std::fs::create_dir_all(root.join("notes/old")).expect("create old folder");
        std::fs::write(
            root.join("notes/old/child.md"),
            "# Child\n\n[hello](../hello.md)\n",
        )
        .expect("write child");
        std::fs::write(root.join("notes/Other.md"), "[child](old/child.md)\n")
            .expect("write other");
        let mut workspace = Workspace::default();
        workspace.open(&root).expect("open temp vault");

        let moved = workspace
            .move_entry(&root.join("notes/old"), &root.join("notes/nested"))
            .expect("move folder");

        assert!(moved.ends_with("notes/nested/old"));
        let child =
            std::fs::read_to_string(root.join("notes/nested/old/child.md")).expect("read child");
        assert!(child.contains("[hello](../../hello.md)"));
        let other = std::fs::read_to_string(root.join("notes/Other.md")).expect("read other");
        assert!(other.contains("[child](nested/old/child.md)"));

        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn move_rejects_self_descendants_collisions_and_outside_targets() {
        let root = temp_vault();
        std::fs::create_dir_all(root.join("notes/old/inside")).expect("create inside");
        std::fs::create_dir_all(root.join("notes/nested")).expect("create nested");
        std::fs::write(root.join("notes/nested/hello.md"), "# Existing\n").expect("write existing");
        let mut workspace = Workspace::default();
        workspace.open(&root).expect("open temp vault");

        assert!(matches!(
            workspace.move_entry(&root.join("notes/old"), &root.join("notes/old/inside")),
            Err(RuntimeError::InvalidPath { .. })
        ));
        assert!(matches!(
            workspace.move_entry(&root.join("notes/hello.md"), &root.join("notes/nested")),
            Err(RuntimeError::AlreadyExists { .. })
        ));
        assert!(matches!(
            workspace.move_entry(&root.join("notes/hello.md"), Path::new("/etc")),
            Err(RuntimeError::InvalidPath { .. })
        ));
        assert!(matches!(
            workspace.move_entry(&root.join("notes/hello.md"), &root.join("notes/hello.md")),
            Err(RuntimeError::NotADirectory { .. })
        ));
        let same = workspace
            .move_entry(&root.join("notes/hello.md"), &root.join("notes"))
            .expect("same parent is a no-op");
        assert!(same.ends_with("notes/hello.md"));

        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn rename_rejects_existing_targets() {
        let root = temp_vault();
        let mut workspace = Workspace::default();
        workspace.open(&root).expect("open temp vault");

        assert!(matches!(
            workspace.rename_entry(&root.join("notes/hello.md"), "Second"),
            Err(RuntimeError::AlreadyExists { .. })
        ));

        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn resolves_vault_paths_and_rejects_outside_paths() {
        let root = temp_vault();
        let mut workspace = Workspace::default();
        workspace.open(&root).expect("open temp vault");

        let resolved = workspace
            .resolve_vault_path(&root.join("notes/hello.md"))
            .expect("resolve inside path");
        assert!(resolved.ends_with("notes/hello.md"));
        assert!(matches!(
            workspace.resolve_vault_path(Path::new("/etc/hosts")),
            Err(RuntimeError::InvalidPath { .. })
        ));

        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn redo_reapplies_a_delete_and_keeps_it_undoable() {
        let root = temp_vault();
        let trash = root.join(".trash-test");
        let mut workspace = Workspace::default();
        workspace.open(&root).expect("open temp vault");
        let path = root.join("notes/Second.md");
        let before = std::fs::read_to_string(&path).expect("read before");

        workspace.trash_note(&path, &trash).expect("trash note");
        workspace.undo_last(&trash).expect("undo").expect("entry");
        assert!(path.is_file());
        assert!(workspace.history_state().can_redo);

        let outcome = workspace
            .redo_last(&trash)
            .expect("redo")
            .expect("redo entry");
        assert_eq!(outcome.kind, "delete");
        assert!(!path.exists());
        assert_eq!(workspace.list_trash(&trash).expect("trash").len(), 1);
        assert!(workspace.history_state().can_undo);
        assert!(!workspace.history_state().can_redo);

        workspace
            .undo_last(&trash)
            .expect("undo redo")
            .expect("entry");
        assert_eq!(std::fs::read_to_string(&path).expect("read after"), before);

        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn redo_reapplies_a_rename_and_rewrites_links() {
        let root = temp_vault();
        let trash = root.join(".trash-test");
        std::fs::write(
            root.join("notes/Linker.md"),
            "[[Second]] and [second](Second.md)\n",
        )
        .expect("write linker");
        let mut workspace = Workspace::default();
        workspace.open(&root).expect("open temp vault");

        workspace
            .rename_entry(&root.join("notes/Second.md"), "Renamed")
            .expect("rename note");
        workspace.undo_last(&trash).expect("undo").expect("entry");
        assert!(root.join("notes/Second.md").is_file());

        let outcome = workspace
            .redo_last(&trash)
            .expect("redo")
            .expect("redo entry");
        assert_eq!(outcome.kind, "rename");
        assert!(root.join("notes/Renamed.md").is_file());
        assert!(!root.join("notes/Second.md").exists());
        let linker = std::fs::read_to_string(root.join("notes/Linker.md")).expect("read linker");
        assert!(linker.contains("[[Renamed]]"));
        assert!(linker.contains("[second](Renamed.md)"));

        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn redo_reapplies_a_move_and_rewrites_links() {
        let root = temp_vault();
        let trash = root.join(".trash-test");
        std::fs::create_dir_all(root.join("notes/nested")).expect("create nested");
        std::fs::write(
            root.join("notes/Mover.md"),
            "# Mover\n\n[hello](hello.md)\n",
        )
        .expect("write mover");
        let mut workspace = Workspace::default();
        workspace.open(&root).expect("open temp vault");

        workspace
            .move_entry(&root.join("notes/Mover.md"), &root.join("notes/nested"))
            .expect("move note");
        workspace.undo_last(&trash).expect("undo").expect("entry");
        assert!(root.join("notes/Mover.md").is_file());

        let outcome = workspace
            .redo_last(&trash)
            .expect("redo")
            .expect("redo entry");
        assert_eq!(outcome.kind, "move");
        assert!(root.join("notes/nested/Mover.md").is_file());
        assert!(!root.join("notes/Mover.md").exists());
        let mover =
            std::fs::read_to_string(root.join("notes/nested/Mover.md")).expect("read mover");
        assert!(mover.contains("[hello](../hello.md)"));

        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_new_operation_clears_the_redo_stack() {
        let root = temp_vault();
        let trash = root.join(".trash-test");
        let mut workspace = Workspace::default();
        workspace.open(&root).expect("open temp vault");

        workspace
            .rename_entry(&root.join("notes/hello.md"), "Renamed")
            .expect("rename note");
        workspace.undo_last(&trash).expect("undo").expect("entry");
        assert!(workspace.history_state().can_redo);

        workspace.create_note("Another").expect("create note");
        assert!(!workspace.history_state().can_redo);
        assert!(workspace.redo_last(&trash).expect("redo").is_none());

        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn redo_refuses_to_overwrite_a_recreated_target() {
        let root = temp_vault();
        let trash = root.join(".trash-test");
        let mut workspace = Workspace::default();
        workspace.open(&root).expect("open temp vault");

        workspace
            .rename_entry(&root.join("notes/hello.md"), "Renamed")
            .expect("rename note");
        workspace.undo_last(&trash).expect("undo").expect("entry");
        std::fs::write(root.join("notes/Renamed.md"), "# Occupied\n").expect("write conflict");

        let error = workspace.redo_last(&trash).expect_err("conflict must fail");
        assert!(matches!(error, RuntimeError::AlreadyExists { .. }));
        assert_eq!(
            std::fs::read_to_string(root.join("notes/Renamed.md")).expect("read occupied"),
            "# Occupied\n"
        );
        assert!(root.join("notes/hello.md").is_file());
        assert!(workspace.history_state().can_redo);

        std::fs::remove_file(root.join("notes/Renamed.md")).expect("clear conflict");
        workspace.redo_last(&trash).expect("redo").expect("entry");
        assert!(root.join("notes/Renamed.md").is_file());

        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn redo_reports_a_vanished_source() {
        let root = temp_vault();
        let trash = root.join(".trash-test");
        let mut workspace = Workspace::default();
        workspace.open(&root).expect("open temp vault");

        workspace
            .rename_entry(&root.join("notes/hello.md"), "Renamed")
            .expect("rename note");
        workspace.undo_last(&trash).expect("undo").expect("entry");
        std::fs::remove_file(root.join("notes/hello.md")).expect("remove source");

        let error = workspace.redo_last(&trash).expect_err("must fail");
        assert!(matches!(error, RuntimeError::UndoUnavailable { .. }));

        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn the_redo_stack_is_bounded() {
        let mut workspace = Workspace::default();
        for index in 0..(JOURNAL_LIMIT + 3) {
            workspace.push_redo(RedoEntry::Moved {
                from: PathBuf::from(format!("/old/{index}.md")),
                to: PathBuf::from(format!("/new/{index}.md")),
                is_dir: false,
            });
        }

        assert_eq!(workspace.redo.len(), JOURNAL_LIMIT);
        match workspace.redo.front().expect("oldest kept entry") {
            RedoEntry::Moved { from, .. } => {
                assert_eq!(from, &PathBuf::from("/old/3.md"));
            }
            _ => panic!("unexpected redo entry"),
        }
    }

    #[test]
    fn refreshing_the_same_vault_keeps_the_redo_stack() {
        let root = temp_vault();
        let trash = root.join(".trash-test");
        let mut workspace = Workspace::default();
        workspace.open(&root).expect("open temp vault");

        workspace
            .rename_entry(&root.join("notes/hello.md"), "Renamed")
            .expect("rename note");
        workspace.undo_last(&trash).expect("undo").expect("entry");
        workspace.open(&root).expect("refresh vault");

        workspace.redo_last(&trash).expect("redo").expect("entry");
        assert!(root.join("notes/Renamed.md").is_file());

        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn undo_restores_a_trashed_note_at_its_original_path() {
        let root = temp_vault();
        let trash = root.join(".trash-test");
        let mut workspace = Workspace::default();
        workspace.open(&root).expect("open temp vault");
        let path = root.join("notes/Second.md");
        let before = std::fs::read_to_string(&path).expect("read before");

        let entry = workspace.trash_note(&path, &trash).expect("trash note");
        assert!(!path.exists());

        let outcome = workspace
            .undo_last(&trash)
            .expect("undo")
            .expect("journal entry");
        assert_eq!(outcome.kind, "delete");
        assert!(!outcome.is_dir);
        assert!(path.is_file());
        assert_eq!(std::fs::read_to_string(&path).expect("read after"), before);
        assert!(workspace.list_trash(&trash).expect("trash").is_empty());
        assert_eq!(entry.original_path, path.display().to_string());

        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn undo_reports_a_purged_trash_entry() {
        let root = temp_vault();
        let trash = root.join(".trash-test");
        let mut workspace = Workspace::default();
        workspace.open(&root).expect("open temp vault");

        let entry = workspace
            .trash_note(&root.join("notes/Second.md"), &trash)
            .expect("trash note");
        workspace
            .purge_trash(&trash, &entry.id)
            .expect("purge entry");

        let error = workspace.undo_last(&trash).expect_err("must fail");
        assert!(matches!(error, RuntimeError::UndoUnavailable { .. }));

        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn undo_restores_a_trashed_folder_tree() {
        let root = temp_vault();
        let trash = root.join(".trash-test");
        std::fs::create_dir_all(root.join("notes/old/nested")).expect("create nested");
        std::fs::write(root.join("notes/old/nested/child.md"), "# Child\n").expect("write child");
        let mut workspace = Workspace::default();
        workspace.open(&root).expect("open temp vault");

        workspace
            .trash_folder(&root.join("notes/old"), &trash)
            .expect("trash folder");
        assert!(!root.join("notes/old").exists());

        let outcome = workspace
            .undo_last(&trash)
            .expect("undo")
            .expect("journal entry");
        assert_eq!(outcome.kind, "delete");
        assert!(outcome.is_dir);
        assert_eq!(
            std::fs::read_to_string(root.join("notes/old/nested/child.md"))
                .expect("restored child"),
            "# Child\n"
        );
        assert!(workspace.list_trash(&trash).expect("trash").is_empty());

        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn undo_renames_back_and_rewrites_links() {
        let root = temp_vault();
        let trash = root.join(".trash-test");
        std::fs::write(
            root.join("notes/Linker.md"),
            "[[Second]] and [second](Second.md)\n",
        )
        .expect("write linker");
        let mut workspace = Workspace::default();
        workspace.open(&root).expect("open temp vault");

        let renamed = workspace
            .rename_entry(&root.join("notes/Second.md"), "Renamed")
            .expect("rename note");
        assert!(renamed.ends_with("notes/Renamed.md"));

        let outcome = workspace
            .undo_last(&trash)
            .expect("undo")
            .expect("journal entry");
        assert_eq!(outcome.kind, "rename");
        assert_eq!(outcome.from_path.as_deref(), Some(renamed.as_str()));
        assert!(root.join("notes/Second.md").is_file());
        assert!(!root.join("notes/Renamed.md").exists());

        let linker = std::fs::read_to_string(root.join("notes/Linker.md")).expect("read linker");
        assert!(linker.contains("[[Second]]"));
        assert!(linker.contains("[second](Second.md)"));
        let hello = std::fs::read_to_string(root.join("notes/hello.md")).expect("read hello");
        assert!(hello.contains("[[Second]]"));

        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn refreshing_the_same_vault_keeps_the_undo_journal() {
        let root = temp_vault();
        let trash = root.join(".trash-test");
        let mut workspace = Workspace::default();
        workspace.open(&root).expect("open temp vault");

        workspace
            .rename_entry(&root.join("notes/hello.md"), "Renamed")
            .expect("rename note");
        // The interface calls open_vault again after every structure change.
        workspace.open(&root).expect("refresh vault");

        let outcome = workspace
            .undo_last(&trash)
            .expect("undo")
            .expect("journal entry");
        assert_eq!(outcome.kind, "rename");
        assert!(root.join("notes/hello.md").is_file());

        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn opening_a_different_vault_clears_the_undo_journal() {
        let root = temp_vault();
        let trash = root.join(".trash-test");
        let mut workspace = Workspace::default();
        workspace.open(&root).expect("open temp vault");
        workspace
            .rename_entry(&root.join("notes/hello.md"), "Renamed")
            .expect("rename note");

        let other = temp_vault();
        workspace.open(&other).expect("open other vault");
        assert!(workspace.undo_last(&trash).expect("undo").is_none());

        let _ = std::fs::remove_dir_all(root);
        let _ = std::fs::remove_dir_all(other);
    }

    #[test]
    fn undo_restores_the_original_markdown_extension() {
        let root = temp_vault();
        let trash = root.join(".trash-test");
        std::fs::write(root.join("notes/Legacy.markdown"), "# Legacy\n").expect("write legacy");
        let mut workspace = Workspace::default();
        workspace.open(&root).expect("open temp vault");

        workspace
            .rename_entry(&root.join("notes/Legacy.markdown"), "Fresh")
            .expect("rename note");
        assert!(root.join("notes/Fresh.md").is_file());

        let outcome = workspace
            .undo_last(&trash)
            .expect("undo")
            .expect("journal entry");
        assert_eq!(outcome.kind, "rename");
        assert!(root.join("notes/Legacy.markdown").is_file());
        assert!(!root.join("notes/Fresh.md").exists());

        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn undo_moves_back_and_rewrites_links() {
        let root = temp_vault();
        let trash = root.join(".trash-test");
        std::fs::create_dir_all(root.join("notes/nested")).expect("create nested");
        std::fs::write(
            root.join("notes/Mover.md"),
            "# Mover\n\n[hello](hello.md)\n",
        )
        .expect("write mover");
        std::fs::write(root.join("notes/Other.md"), "[mover](Mover.md)\n").expect("write other");
        let mut workspace = Workspace::default();
        workspace.open(&root).expect("open temp vault");

        let moved = workspace
            .move_entry(&root.join("notes/Mover.md"), &root.join("notes/nested"))
            .expect("move note");
        assert!(moved.ends_with("notes/nested/Mover.md"));

        let outcome = workspace
            .undo_last(&trash)
            .expect("undo")
            .expect("journal entry");
        assert_eq!(outcome.kind, "move");
        assert!(root.join("notes/Mover.md").is_file());
        assert!(!root.join("notes/nested/Mover.md").exists());

        let mover = std::fs::read_to_string(root.join("notes/Mover.md")).expect("read mover");
        assert!(mover.contains("[hello](hello.md)"));
        let other = std::fs::read_to_string(root.join("notes/Other.md")).expect("read other");
        assert!(other.contains("[mover](Mover.md)"));

        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn undo_refuses_to_overwrite_a_recreated_path() {
        let root = temp_vault();
        let trash = root.join(".trash-test");
        let mut workspace = Workspace::default();
        workspace.open(&root).expect("open temp vault");

        let renamed = workspace
            .rename_entry(&root.join("notes/hello.md"), "Renamed")
            .expect("rename note");
        std::fs::write(root.join("notes/hello.md"), "# Occupied\n").expect("write conflict");

        let error = workspace.undo_last(&trash).expect_err("conflict must fail");
        assert!(matches!(error, RuntimeError::AlreadyExists { .. }));
        assert_eq!(
            std::fs::read_to_string(root.join("notes/hello.md")).expect("read occupied"),
            "# Occupied\n"
        );
        assert!(Path::new(&renamed).is_file());

        // The failed entry stays in the journal so the undo can be retried.
        std::fs::remove_file(root.join("notes/hello.md")).expect("clear conflict");
        let outcome = workspace
            .undo_last(&trash)
            .expect("undo after clearing conflict")
            .expect("journal entry");
        assert_eq!(outcome.kind, "rename");
        assert!(root.join("notes/hello.md").is_file());
        assert!(!Path::new(&renamed).exists());

        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn undo_reports_a_vanished_entry() {
        let root = temp_vault();
        let trash = root.join(".trash-test");
        let mut workspace = Workspace::default();
        workspace.open(&root).expect("open temp vault");

        let renamed = workspace
            .rename_entry(&root.join("notes/hello.md"), "Renamed")
            .expect("rename note");
        std::fs::remove_file(&renamed).expect("remove renamed note");

        let error = workspace.undo_last(&trash).expect_err("must fail");
        assert!(matches!(error, RuntimeError::UndoUnavailable { .. }));

        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn the_journal_keeps_only_the_most_recent_operations() {
        let mut workspace = Workspace::default();
        for index in 0..(JOURNAL_LIMIT + 3) {
            workspace.record_journal(JournalEntry::Moved {
                from: PathBuf::from(format!("/old/{index}.md")),
                to: PathBuf::from(format!("/new/{index}.md")),
                is_dir: false,
            });
        }

        assert_eq!(workspace.journal.len(), JOURNAL_LIMIT);
        match workspace.journal.front().expect("oldest kept entry") {
            JournalEntry::Moved { from, .. } => {
                assert_eq!(from, &PathBuf::from("/old/3.md"));
            }
            _ => panic!("unexpected journal entry"),
        }
    }

    #[test]
    fn trash_rejects_wrong_kinds_and_outside_paths() {
        let root = temp_vault();
        let trash = root.join(".trash-test");
        let mut workspace = Workspace::default();
        workspace.open(&root).expect("open temp vault");

        assert!(matches!(
            workspace.trash_note(&root.join("notes"), &trash),
            Err(RuntimeError::NotAFile { .. })
        ));
        assert!(matches!(
            workspace.trash_note(Path::new("/etc/hosts"), &trash),
            Err(RuntimeError::InvalidPath { .. })
        ));
        assert!(matches!(
            workspace.trash_folder(&root.join("notes/hello.md"), &trash),
            Err(RuntimeError::NotADirectory { .. })
        ));

        let _ = std::fs::remove_dir_all(root);
    }
}
