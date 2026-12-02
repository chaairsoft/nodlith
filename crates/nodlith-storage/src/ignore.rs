//! One rule for "not vault content".
//!
//! The watcher and the exporter must agree on which names are noise, otherwise
//! an archive would contain a `.git` directory the watcher never reports.

/// Version-control, build output, caches, and hidden entries.
pub fn is_ignored(name: &str) -> bool {
    name.starts_with('.') || matches!(name, "node_modules" | "target" | "__pycache__")
}
