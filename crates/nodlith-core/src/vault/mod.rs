//! Vault domain types shared by the workspace UI and filesystem layer.

use std::fmt;
use std::path::{Path, PathBuf};

/// Maximum number of Markdown notes indexed in a single vault scan.
pub const MAX_FILES: usize = 20_000;

/// Maximum directory depth walked during a scan.
pub const MAX_DEPTH: usize = 32;

/// A scanned Markdown vault.
#[derive(Debug, Clone)]
pub struct Vault {
    /// Canonical vault root.
    pub root: PathBuf,
    /// Display name (root directory name).
    pub name: String,
    /// Top-level explorer nodes, sorted directories-first.
    pub nodes: Vec<VaultNode>,
    /// Flat list of Markdown files, used for counts and quick-open.
    pub files: Vec<VaultFile>,
    /// Non-fatal scan problems (unreadable subdirectories, limits).
    pub warnings: Vec<String>,
}

impl Vault {
    /// Number of Markdown notes discovered.
    pub fn note_count(&self) -> usize {
        self.files.len()
    }

    /// Find a file record by absolute path.
    pub fn file(&self, path: &Path) -> Option<&VaultFile> {
        self.files.iter().find(|file| file.path == path)
    }

    /// Return up to `limit` files whose relative path contains `query`.
    ///
    /// This is filename quick-open, not full-text search.
    pub fn matching_files<'a>(&'a self, query_lower: &str, limit: usize) -> Vec<&'a VaultFile> {
        if query_lower.is_empty() {
            return Vec::new();
        }

        self.files
            .iter()
            .filter(|file| file.search_key.contains(query_lower))
            .take(limit)
            .collect()
    }
}

/// A node in the explorer tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VaultNode {
    Directory(VaultDirectory),
    /// Index into [`Vault::files`].
    File(usize),
}

/// A directory and its children.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VaultDirectory {
    pub path: PathBuf,
    pub name: String,
    pub children: Vec<VaultNode>,
}

/// Metadata for a Markdown note.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VaultFile {
    /// Absolute path.
    pub path: PathBuf,
    /// Display title (file stem, extension removed).
    pub title: String,
    /// Path relative to the vault root, using `/` separators.
    pub relative: String,
    /// Lowercase relative path used for filename quick-open.
    pub search_key: String,
    /// Size on disk in bytes.
    pub bytes: u64,
    /// Tags extracted from YAML frontmatter.
    pub tags: Vec<String>,
}

/// Read-only document content loaded for a tab.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadedDocument {
    pub path: PathBuf,
    pub title: String,
    pub content: String,
    /// Full file size, even when the preview was truncated.
    pub bytes: u64,
    /// Number of lines in the loaded preview.
    pub lines: usize,
    /// The content stopped at [`crate::markdown::MAX_EDITABLE_BYTES`].
    pub truncated: bool,
    /// Truncated documents are read-only.
    pub read_only: bool,
    /// Last modification time observed when the document was read.
    pub modified: Option<std::time::SystemTime>,
    /// Tags parsed from frontmatter.
    pub tags: Vec<String>,
}

/// Metadata returned after a successful write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedDocument {
    pub path: PathBuf,
    pub bytes: u64,
    pub modified: Option<std::time::SystemTime>,
}

/// Errors from writing or creating notes.
#[derive(Debug)]
pub enum WriteError {
    /// The file changed on disk since it was loaded.
    Conflict,
    /// A note with this path already exists.
    AlreadyExists(PathBuf),
    /// The target is not a regular file.
    NotAFile(PathBuf),
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
}

impl WriteError {
    pub fn io(path: &Path, source: std::io::Error) -> Self {
        Self::Io {
            path: path.to_path_buf(),
            source,
        }
    }

    pub fn user_message(&self) -> String {
        match self {
            Self::Conflict => {
                "The file changed on disk after it was opened. Overwrite it to keep your edits."
                    .to_string()
            }
            Self::AlreadyExists(path) => {
                format!("A note already exists at {}.", path.display())
            }
            Self::NotAFile(path) => format!("Not a regular file: {}", path.display()),
            Self::Io { path, source } => {
                format!("Cannot write {}: {source}", path.display())
            }
        }
    }
}

impl fmt::Display for WriteError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.user_message())
    }
}

impl std::error::Error for WriteError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            _ => None,
        }
    }
}

/// Errors produced by vault validation, scanning, and document reads.
#[derive(Debug)]
pub enum VaultError {
    NotFound(PathBuf),
    NotADirectory(PathBuf),
    NotAFile(PathBuf),
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    InvalidUtf8(PathBuf),
}

impl VaultError {
    /// Build an I/O error carrying the affected path.
    pub fn io(path: &Path, source: std::io::Error) -> Self {
        Self::Io {
            path: path.to_path_buf(),
            source,
        }
    }

    /// User-facing message. Safe to show in the interface.
    pub fn user_message(&self) -> String {
        match self {
            Self::NotFound(path) => format!("The path no longer exists: {}", path.display()),
            Self::NotADirectory(path) => {
                format!("This path is not a folder: {}", path.display())
            }
            Self::NotAFile(path) => format!("This path is not a file: {}", path.display()),
            Self::Io { path, source } => {
                format!("Cannot access {}: {source}", path.display())
            }
            Self::InvalidUtf8(path) => {
                format!("{} is not valid UTF-8 text.", path.display())
            }
        }
    }
}

impl fmt::Display for VaultError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.user_message())
    }
}

impl std::error::Error for VaultError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            _ => None,
        }
    }
}

/// Whether a path has a Markdown extension (case-insensitive).
pub fn is_markdown_path(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            extension.eq_ignore_ascii_case("md") || extension.eq_ignore_ascii_case("markdown")
        })
}

/// Display title for a Markdown path.
pub fn title_from_path(path: &Path) -> String {
    path.file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .filter(|stem| !stem.is_empty())
        .unwrap_or_else(|| path.to_string_lossy().into_owned())
}

/// Path relative to the vault root, normalized to `/` for display.
pub fn relative_display(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markdown_extensions_are_case_insensitive() {
        assert!(is_markdown_path(Path::new("note.md")));
        assert!(is_markdown_path(Path::new("note.MD")));
        assert!(is_markdown_path(Path::new("note.markdown")));
        assert!(!is_markdown_path(Path::new("note.txt")));
        assert!(!is_markdown_path(Path::new("note")));
    }

    #[test]
    fn titles_remove_the_extension() {
        assert_eq!(title_from_path(Path::new("/vault/Hello.md")), "Hello");
        assert_eq!(title_from_path(Path::new("/vault/ا.md")), "ا");
    }

    #[test]
    fn relative_paths_use_forward_slashes() {
        let root = Path::new("/vault");
        assert_eq!(
            relative_display(root, Path::new("/vault/notes/a.md")),
            "notes/a.md"
        );
    }
}
