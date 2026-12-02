//! One rule for "not vault content".
//!
//! The scanner, the watcher, and the exporter must agree, otherwise an archive
//! would contain directories the index never sees or the watcher reports
//! thousands of times.

use std::path::Path;

/// Dependency and cache folders. These names are unambiguous.
const IGNORED_NAMES: &[&str] = &["node_modules", "__pycache__"];

/// `target` is Rust build output only when it sits next to a `Cargo.toml`.
/// Without that marker it is an ordinary folder name, and a user may keep notes
/// in a folder called `target` (goals, targets).
fn is_build_target(path: &Path, name: &str) -> bool {
    name.eq_ignore_ascii_case("target")
        && path
            .parent()
            .is_some_and(|parent| parent.join("Cargo.toml").exists())
}

/// Hidden entries (`.git`, `.obsidian`, `.trash`, `.stversions`, `.DS_Store`),
/// dependency and cache folders, and real Rust build output.
///
/// `path` is the entry itself, not its parent.
pub fn is_ignored(path: &Path, name: &str) -> bool {
    name.starts_with('.')
        || IGNORED_NAMES
            .iter()
            .any(|ignored| name.eq_ignore_ascii_case(ignored))
        || is_build_target(path, name)
}

#[cfg(test)]
mod tests {
    use super::is_ignored;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU64, Ordering};

    fn unique_directory(name: &str) -> PathBuf {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!("nodlith-ignore-{name}-{}-{id}", std::process::id()))
    }

    #[test]
    fn hidden_directories_and_their_files_are_ignored() {
        let root = Path::new("/vault");
        assert!(is_ignored(&root.join(".git"), ".git"));
        assert!(is_ignored(&root.join(".obsidian"), ".obsidian"));
        assert!(is_ignored(&root.join(".DS_Store"), ".DS_Store"));
    }

    #[test]
    fn dependency_and_cache_folders_are_ignored_everywhere() {
        let root = Path::new("/vault/project");
        assert!(is_ignored(&root.join("node_modules"), "node_modules"));
        assert!(is_ignored(&root.join("NODE_MODULES"), "NODE_MODULES"));
        assert!(is_ignored(&root.join("__pycache__"), "__pycache__"));
    }

    #[test]
    fn target_is_build_output_only_beside_a_cargo_manifest() {
        let root = unique_directory("target");
        fs::create_dir_all(&root).expect("create root");

        let project = root.join("project");
        fs::create_dir_all(project.join("target")).expect("create project");
        fs::write(project.join("Cargo.toml"), "[package]").expect("write manifest");
        assert!(
            is_ignored(&project.join("target"), "target"),
            "a Rust project's target folder must be hidden"
        );

        let notes = root.join("notes");
        fs::create_dir_all(notes.join("target")).expect("create notes");
        assert!(
            !is_ignored(&notes.join("target"), "target"),
            "a notes folder called target must stay visible"
        );

        assert!(!is_ignored(&notes.join("targets"), "targets"));
        let _ = fs::remove_dir_all(root);
    }
}
