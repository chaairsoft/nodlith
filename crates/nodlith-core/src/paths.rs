//! Path canonicalization and display helpers.
//!
//! `std::fs::canonicalize` returns extended-length (`\\?\C:\...`) paths on
//! Windows. Those prefixes are valid for I/O but leak into the UI and string
//! comparisons, so every canonical path in Nodlith goes through
//! [`canonicalize`] instead of calling the standard library directly.

use std::path::{Path, PathBuf};

/// Canonicalize `path`, removing the Windows verbatim prefix.
pub fn canonicalize(path: &Path) -> std::io::Result<PathBuf> {
    Ok(simplify(&path.canonicalize()?))
}

/// Remove the Windows verbatim prefix from an already canonical path.
///
/// `\\?\UNC\server\share` becomes `\\server\share` and `\\?\C:\notes` becomes
/// `C:\notes`. Paths without the prefix are returned unchanged. The check runs
/// on every platform so it can be unit-tested on Linux, where canonical paths
/// always start with `/` and can never match.
pub fn simplify(path: &Path) -> PathBuf {
    let text = path.as_os_str().to_string_lossy();
    if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
        return PathBuf::from(format!(r"\\{rest}"));
    }
    if let Some(rest) = text.strip_prefix(r"\\?\") {
        return PathBuf::from(rest);
    }
    path.to_path_buf()
}

/// Render a path for the UI without the Windows verbatim prefix.
pub fn display(path: &Path) -> String {
    simplify(path).display().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simplifies_windows_verbatim_paths() {
        assert_eq!(
            display(Path::new(r"\\?\C:\vault\note.md")),
            r"C:\vault\note.md"
        );
        assert_eq!(
            display(Path::new(r"\\?\UNC\server\share\note.md")),
            r"\\server\share\note.md"
        );
    }

    #[test]
    fn keeps_plain_paths_unchanged() {
        assert_eq!(display(Path::new("/vault/note.md")), "/vault/note.md");
        assert_eq!(display(Path::new(r"C:\vault\note.md")), r"C:\vault\note.md");
    }

    #[test]
    fn canonicalizes_an_existing_path_only_once() {
        let here = canonicalize(Path::new(".")).expect("cwd canonicalizes");
        assert!(!here.as_os_str().to_string_lossy().starts_with(r"\\?\"));
    }
}
