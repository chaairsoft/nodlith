//! Debounced filesystem watcher for the open vault.
//!
//! Editors, sync clients, and `git` change notes while the app is running. The
//! watcher reports those changes so the interface can refresh the tree and tell
//! a clean tab to reload, or ask the user before discarding unsaved edits.
//!
//! Events are debounced (a checkout or a sync touches hundreds of paths at once)
//! and restricted to the vault, ignoring build and version-control directories.

use std::path::{Component, Path};
use std::time::Duration;

use notify::RecursiveMode;
use notify::event::EventKind;
use notify_debouncer_full::{
    DebounceEventResult, DebouncedEvent, Debouncer, RecommendedCache, new_debouncer,
};

/// Coalesce bursts of events into one batch.
pub const DEBOUNCE: Duration = Duration::from_millis(400);

/// Directories that never contain notes worth tracking.
const IGNORED_DIRS: [&str; 4] = [".git", "node_modules", "target", "__pycache__"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VaultEventKind {
    Created,
    Modified,
    Removed,
}

impl VaultEventKind {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Created => "created",
            Self::Modified => "modified",
            Self::Removed => "removed",
        }
    }
}

/// What changed in the vault, with vault-relative `/` separated paths.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VaultEvent {
    pub kind: VaultEventKind,
    pub paths: Vec<String>,
}

/// Keeps the watcher alive; dropping it stops watching.
pub struct VaultWatcher {
    /// Never read: the handle exists so the watch keeps running until the
    /// interface closes the vault.
    _debouncer: Debouncer<notify::RecommendedWatcher, RecommendedCache>,
}

impl VaultWatcher {
    /// Watch `root` recursively and call `handler` with coalesced batches.
    ///
    /// Errors from individual backends are ignored on purpose: a watch that
    /// cannot report is not a reason to stop the application.
    pub fn start<F>(root: &Path, handler: F) -> notify::Result<Self>
    where
        F: Fn(VaultEvent) + Send + 'static,
    {
        let watched_root = root.to_path_buf();
        let handler_root = watched_root.clone();
        let mut debouncer = new_debouncer(DEBOUNCE, None, move |result: DebounceEventResult| {
            let Ok(events) = result else {
                return;
            };
            for event in coalesce(&handler_root, events) {
                handler(event);
            }
        })?;

        debouncer.watch(&watched_root, RecursiveMode::Recursive)?;
        Ok(Self {
            _debouncer: debouncer,
        })
    }
}

fn classify(kind: &EventKind) -> Option<VaultEventKind> {
    match kind {
        EventKind::Create(_) => Some(VaultEventKind::Created),
        // A rename reaches us as `Modify(Name)`, with both paths in the event.
        EventKind::Modify(_) => Some(VaultEventKind::Modified),
        EventKind::Remove(_) => Some(VaultEventKind::Removed),
        EventKind::Any | EventKind::Other => Some(VaultEventKind::Modified),
        EventKind::Access(_) => None,
    }
}

/// Resolve `path` to a vault-relative string, rejecting anything outside the
/// vault, hidden entries, and known noise directories.
fn relative_tracked(root: &Path, path: &Path) -> Option<String> {
    let relative = path.strip_prefix(root).ok()?;
    let mut parts = Vec::new();

    for component in relative.components() {
        match component {
            Component::Normal(name) => {
                let name = name.to_str()?;
                if name.starts_with('.') || IGNORED_DIRS.contains(&name) {
                    return None;
                }
                parts.push(name);
            }
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => return None,
        }
    }

    if parts.is_empty() {
        return None;
    }

    Some(parts.join("/"))
}

fn coalesce(root: &Path, events: Vec<DebouncedEvent>) -> Vec<VaultEvent> {
    let mut created = Vec::new();
    let mut modified = Vec::new();
    let mut removed = Vec::new();

    for debounced in events {
        let Some(kind) = classify(&debounced.event.kind) else {
            continue;
        };
        for path in &debounced.event.paths {
            let Some(relative) = relative_tracked(root, path) else {
                continue;
            };
            match kind {
                VaultEventKind::Created => created.push(relative),
                VaultEventKind::Modified => modified.push(relative),
                VaultEventKind::Removed => removed.push(relative),
            }
        }
    }

    let mut batches = Vec::new();
    for (kind, mut paths) in [
        (VaultEventKind::Created, created),
        (VaultEventKind::Modified, modified),
        (VaultEventKind::Removed, removed),
    ] {
        paths.sort();
        paths.dedup();
        if !paths.is_empty() {
            batches.push(VaultEvent { kind, paths });
        }
    }

    batches
}

#[cfg(test)]
mod tests {
    use super::{VaultEventKind, classify, coalesce, relative_tracked};
    use notify::Event;
    use notify::event::{AccessKind, CreateKind, EventKind, ModifyKind, RemoveKind};
    use notify_debouncer_full::DebouncedEvent;
    use std::path::Path;
    use std::time::Instant;

    fn event(kind: EventKind, path: &str) -> DebouncedEvent {
        DebouncedEvent::new(
            Event::new(kind).add_path(Path::new(path).to_path_buf()),
            Instant::now(),
        )
    }

    #[test]
    fn event_kinds_map_to_what_the_interface_acts_on() {
        assert_eq!(
            classify(&EventKind::Create(CreateKind::File)),
            Some(VaultEventKind::Created)
        );
        assert_eq!(
            classify(&EventKind::Modify(ModifyKind::Data(
                notify::event::DataChange::Content
            ))),
            Some(VaultEventKind::Modified)
        );
        assert_eq!(
            classify(&EventKind::Modify(ModifyKind::Name(
                notify::event::RenameMode::Both
            ))),
            Some(VaultEventKind::Modified)
        );
        assert_eq!(
            classify(&EventKind::Remove(RemoveKind::File)),
            Some(VaultEventKind::Removed)
        );
        assert_eq!(
            classify(&EventKind::Access(AccessKind::Read)),
            None,
            "reads are not changes"
        );
    }

    #[test]
    fn only_vault_paths_survive_filtering() {
        let root = Path::new("/vault");
        assert_eq!(
            relative_tracked(root, Path::new("/vault/notes/a.md")),
            Some("notes/a.md".to_string())
        );
        assert_eq!(relative_tracked(root, Path::new("/elsewhere/a.md")), None);
        assert_eq!(
            relative_tracked(root, Path::new("/vault/.git/index")),
            None,
            "version control is noise"
        );
        assert_eq!(
            relative_tracked(root, Path::new("/vault/node_modules/pkg/a.md")),
            None
        );
        assert_eq!(
            relative_tracked(root, Path::new("/vault/.hidden/a.md")),
            None
        );
        assert_eq!(relative_tracked(root, Path::new("/vault")), None);
    }

    #[test]
    fn batches_are_grouped_and_deduplicated() {
        let root = Path::new("/vault");
        let events = vec![
            event(
                EventKind::Modify(ModifyKind::Data(notify::event::DataChange::Content)),
                "/vault/a.md",
            ),
            event(
                EventKind::Modify(ModifyKind::Data(notify::event::DataChange::Content)),
                "/vault/a.md",
            ),
            event(EventKind::Create(CreateKind::File), "/vault/b.md"),
            event(EventKind::Access(AccessKind::Read), "/vault/c.md"),
        ];

        let batches = coalesce(root, events);
        assert_eq!(batches.len(), 2);
        assert_eq!(
            batches[0],
            super::VaultEvent {
                kind: VaultEventKind::Created,
                paths: vec!["b.md".to_string()],
            }
        );
        assert_eq!(
            batches[1],
            super::VaultEvent {
                kind: VaultEventKind::Modified,
                paths: vec!["a.md".to_string()],
            }
        );
    }

    #[test]
    fn a_real_write_is_reported() {
        let directory = std::env::temp_dir().join(format!(
            "nodlith-watch-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|value| value.as_nanos())
                .unwrap_or_default()
        ));
        std::fs::create_dir_all(&directory).expect("create directory");

        let (sender, receiver) = std::sync::mpsc::channel();
        let watcher = super::VaultWatcher::start(&directory, move |event| {
            let _ = sender.send(event);
        })
        .expect("start watcher");

        std::fs::write(directory.join("note.md"), "hello").expect("write note");

        let received = receiver
            .recv_timeout(std::time::Duration::from_secs(5))
            .expect("an event arrives");
        drop(watcher);

        assert!(
            received.paths.iter().any(|path| path == "note.md"),
            "unexpected paths: {:?}",
            received.paths
        );
        let _ = std::fs::remove_dir_all(directory);
    }
}
