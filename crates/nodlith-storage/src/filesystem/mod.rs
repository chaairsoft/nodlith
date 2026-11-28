//! Filesystem-backed vault scanning and read-only document loading.

pub mod index;

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use nodlith_core::markdown::{MAX_EDITABLE_BYTES, MAX_PREVIEW_BYTES, extract_tags};
use nodlith_core::vault::{
    LoadedDocument, MAX_DEPTH, MAX_FILES, SavedDocument, Vault, VaultDirectory, VaultError,
    VaultFile, VaultNode, WriteError, is_markdown_path, relative_display, title_from_path,
};

/// Directories that are never part of a knowledge vault scan.
const IGNORED_DIRECTORIES: &[&str] = &["node_modules", "target"];

/// Maximum number of non-fatal warnings retained for the UI.
const MAX_WARNINGS: usize = 32;

/// Validate and recursively scan a vault directory for Markdown files.
///
/// Hidden directories/files and symlinks are skipped. Errors in nested
/// directories become warnings; an invalid root is a fatal [`VaultError`].
pub fn scan_vault(root: &Path) -> Result<Vault, VaultError> {
    let metadata = fs::metadata(root).map_err(|error| {
        if error.kind() == std::io::ErrorKind::NotFound {
            VaultError::NotFound(root.to_path_buf())
        } else {
            VaultError::io(root, error)
        }
    })?;

    if !metadata.is_dir() {
        return Err(VaultError::NotADirectory(root.to_path_buf()));
    }

    let root =
        nodlith_core::paths::canonicalize(root).map_err(|error| VaultError::io(root, error))?;
    let name = root
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| root.display().to_string());

    let mut scan = ScanState::default();
    let nodes = scan_directory(&root, &root, 0, &mut scan)?;

    if scan.limit_reached {
        scan.warn(format!(
            "Only the first {MAX_FILES} Markdown notes were indexed."
        ));
    }

    let mut vault = Vault {
        root,
        name,
        nodes,
        files: scan.files,
        warnings: scan.warnings,
    };
    sort_nodes(&mut vault.nodes, &vault.files);

    Ok(vault)
}

/// Read a Markdown document as UTF-8 text for an editor tab.
///
/// Content larger than [`MAX_PREVIEW_BYTES`] is truncated on a best-effort
/// character boundary. Files above [`MAX_EDITABLE_BYTES`] are flagged read-only.
pub fn read_document(path: &Path) -> Result<LoadedDocument, VaultError> {
    let metadata = fs::metadata(path).map_err(|error| map_metadata_error(path, error))?;

    if !metadata.is_file() {
        return Err(VaultError::NotAFile(path.to_path_buf()));
    }

    let mut file = fs::File::open(path).map_err(|error| VaultError::io(path, error))?;
    let mut bytes = Vec::new();
    file.by_ref()
        .take(MAX_PREVIEW_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| VaultError::io(path, error))?;

    let truncated = metadata.len() > MAX_PREVIEW_BYTES || bytes.len() as u64 > MAX_PREVIEW_BYTES;
    if truncated {
        bytes.truncate(MAX_PREVIEW_BYTES as usize);
    }
    let read_only = truncated || metadata.len() > MAX_EDITABLE_BYTES;

    let content = if truncated {
        String::from_utf8_lossy(&bytes).into_owned()
    } else {
        String::from_utf8(bytes).map_err(|_| VaultError::InvalidUtf8(path.to_path_buf()))?
    };

    let tags = extract_tags(&content);
    Ok(LoadedDocument {
        path: path.to_path_buf(),
        title: title_from_path(path),
        lines: content.lines().count(),
        bytes: metadata.len(),
        content,
        truncated,
        read_only,
        modified: metadata.modified().ok(),
        tags,
    })
}

fn map_metadata_error(path: &Path, error: std::io::Error) -> VaultError {
    if error.kind() == std::io::ErrorKind::NotFound {
        VaultError::NotFound(path.to_path_buf())
    } else {
        VaultError::io(path, error)
    }
}

#[derive(Default)]
struct ScanState {
    files: Vec<VaultFile>,
    warnings: Vec<String>,
    limit_reached: bool,
}

impl ScanState {
    fn warn(&mut self, message: String) {
        if self.warnings.len() < MAX_WARNINGS {
            self.warnings.push(message);
        }
    }
}

fn scan_directory(
    root: &Path,
    directory: &Path,
    depth: usize,
    scan: &mut ScanState,
) -> Result<Vec<VaultNode>, VaultError> {
    if depth > MAX_DEPTH {
        scan.warn(format!(
            "Skipped {} because it is nested too deeply.",
            directory.display()
        ));
        return Ok(Vec::new());
    }

    let entries = match fs::read_dir(directory) {
        Ok(entries) => entries,
        Err(error) => {
            if depth == 0 {
                return Err(VaultError::io(directory, error));
            }
            scan.warn(format!(
                "Skipped unreadable folder {}: {error}",
                directory.display()
            ));
            return Ok(Vec::new());
        }
    };

    let mut directories = Vec::new();
    let mut files = Vec::new();

    for entry in entries {
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) => {
                scan.warn(format!(
                    "Skipped an entry in {}: {error}",
                    directory.display()
                ));
                continue;
            }
        };

        let file_type = match entry.file_type() {
            Ok(file_type) => file_type,
            Err(error) => {
                scan.warn(format!("Skipped {}: {error}", entry.path().display()));
                continue;
            }
        };

        // Symlinks are skipped to avoid loops and escaping the vault root.
        if file_type.is_symlink() {
            continue;
        }

        let file_name = entry.file_name();
        let display_name = file_name.to_string_lossy().into_owned();

        if display_name.starts_with('.') {
            continue;
        }

        let path = entry.path();

        if file_type.is_dir() {
            if IGNORED_DIRECTORIES
                .iter()
                .any(|ignored| display_name.eq_ignore_ascii_case(ignored))
            {
                continue;
            }

            let children = scan_directory(root, &path, depth + 1, scan)?;
            directories.push(VaultNode::Directory(VaultDirectory {
                path,
                name: display_name,
                children,
            }));
        } else if file_type.is_file() && is_markdown_path(Path::new(&file_name)) {
            if scan.files.len() >= MAX_FILES {
                scan.limit_reached = true;
                break;
            }

            let relative = relative_display(root, &path);
            let search_key = relative.to_lowercase();
            let bytes = entry.metadata().map(|metadata| metadata.len()).unwrap_or(0);
            let tags = match entry.metadata() {
                Ok(metadata) if metadata.is_file() => read_frontmatter_tags(&path),
                _ => Vec::new(),
            };

            let index = scan.files.len();
            scan.files.push(VaultFile {
                title: title_from_path(&path),
                path,
                relative,
                search_key,
                bytes,
                tags,
            });
            files.push(VaultNode::File(index));
        }
    }

    Ok(directories
        .into_iter()
        .chain(files)
        .collect::<Vec<VaultNode>>())
}

fn sort_nodes(nodes: &mut [VaultNode], files: &[VaultFile]) {
    nodes.sort_by(|left, right| match (left, right) {
        (VaultNode::Directory(left), VaultNode::Directory(right)) => {
            left.name.to_lowercase().cmp(&right.name.to_lowercase())
        }
        (VaultNode::Directory(_), VaultNode::File(_)) => std::cmp::Ordering::Less,
        (VaultNode::File(_), VaultNode::Directory(_)) => std::cmp::Ordering::Greater,
        (VaultNode::File(left), VaultNode::File(right)) => files[*left]
            .title
            .to_lowercase()
            .cmp(&files[*right].title.to_lowercase())
            .then_with(|| files[*left].relative.cmp(&files[*right].relative)),
    });

    for node in nodes.iter_mut() {
        if let VaultNode::Directory(directory) = node {
            sort_nodes(&mut directory.children, files);
        }
    }
}

/// Read the first 8 KB of a note and extract frontmatter tags.
fn read_frontmatter_tags(path: &Path) -> Vec<String> {
    let Ok(file) = fs::File::open(path) else {
        return Vec::new();
    };
    let mut head = Vec::new();
    if file.take(8 * 1024).read_to_end(&mut head).is_err() {
        return Vec::new();
    }
    extract_tags(&String::from_utf8_lossy(&head))
}

/// Atomically write a note, optionally detecting concurrent disk changes.
pub fn save_document(
    path: &Path,
    content: &str,
    expected_modified: Option<std::time::SystemTime>,
    force: bool,
) -> Result<SavedDocument, WriteError> {
    let metadata = fs::metadata(path).map_err(|error| WriteError::io(path, error))?;
    if !metadata.is_file() {
        return Err(WriteError::NotAFile(path.to_path_buf()));
    }

    if !force && expected_modified.is_some() {
        let current = metadata.modified().ok();
        if current != expected_modified {
            return Err(WriteError::Conflict);
        }
    }

    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let temporary = unique_temporary_path(parent, path);
    let permissions = metadata.permissions();

    if let Err(error) = (|| -> std::io::Result<()> {
        fs::write(&temporary, content.as_bytes())?;
        fs::set_permissions(&temporary, permissions)
    })() {
        let _ = fs::remove_file(&temporary);
        return Err(WriteError::io(path, error));
    }

    if !force && expected_modified.is_some() {
        let current = fs::metadata(path)
            .and_then(|metadata| metadata.modified())
            .ok();
        if current != expected_modified {
            let _ = fs::remove_file(&temporary);
            return Err(WriteError::Conflict);
        }
    }

    if let Err(error) = replace_file(&temporary, path) {
        let _ = fs::remove_file(&temporary);
        return Err(WriteError::io(path, error));
    }

    let metadata = fs::metadata(path).map_err(|error| WriteError::io(path, error))?;
    Ok(SavedDocument {
        path: path.to_path_buf(),
        bytes: metadata.len(),
        modified: metadata.modified().ok(),
    })
}

/// Create a new Markdown file without overwriting an existing note.
pub fn create_document(path: &Path) -> Result<SavedDocument, WriteError> {
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|error| {
            if error.kind() == std::io::ErrorKind::AlreadyExists {
                WriteError::AlreadyExists(path.to_path_buf())
            } else {
                WriteError::io(path, error)
            }
        })?;

    use std::io::Write as _;
    file.write_all(b"")
        .map_err(|error| WriteError::io(path, error))?;

    let metadata = fs::metadata(path).map_err(|error| WriteError::io(path, error))?;
    Ok(SavedDocument {
        path: path.to_path_buf(),
        bytes: metadata.len(),
        modified: metadata.modified().ok(),
    })
}

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

fn unique_temporary_path(parent: &Path, target: &Path) -> PathBuf {
    let id = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let name = target
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "note.md".to_string());
    parent.join(format!(".{name}.nodlith-{}-{id}.tmp", std::process::id()))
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

/// Convenience alias used by the application worker.
pub type ScanResult = Result<Vault, VaultError>;

/// Convenience alias used by the application worker.
pub type DocumentResult = Result<LoadedDocument, VaultError>;

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

    struct TestDir {
        path: PathBuf,
    }

    impl TestDir {
        fn new() -> Self {
            let id = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
            let path =
                std::env::temp_dir().join(format!("nodlith-scan-test-{}-{id}", std::process::id()));
            fs::create_dir_all(&path).expect("create test directory");
            Self { path }
        }

        fn path(&self) -> &Path {
            &self.path
        }

        fn write(&self, relative: &str, contents: &str) -> PathBuf {
            let path = self.path.join(relative);
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent).expect("create parent");
            }
            fs::write(&path, contents).expect("write test file");
            path
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.path);
        }
    }

    #[test]
    fn scans_nested_markdown_and_ignores_hidden_entries() {
        let root = TestDir::new();
        root.write("readme.md", "# Readme");
        root.write("notes/b.md", "b");
        root.write("notes/a.md", "---\ntags: [research]\n---\na");
        root.write("notes/image.png", "not markdown");
        root.write("notes/.hidden.md", "hidden");
        root.write(".git/config.md", "ignored");
        root.write("node_modules/pkg/readme.md", "ignored");
        root.write("archive/old.markdown", "old");

        let vault = scan_vault(root.path()).expect("scan vault");

        assert_eq!(vault.note_count(), 4);
        let titles = vault
            .files
            .iter()
            .map(|file| file.title.as_str())
            .collect::<Vec<_>>();
        assert!(titles.contains(&"readme"));
        assert!(titles.contains(&"a"));
        assert!(titles.contains(&"b"));
        assert!(titles.contains(&"old"));
        let a = vault
            .files
            .iter()
            .find(|file| file.title == "a")
            .expect("a.md");
        assert_eq!(a.tags, vec!["research"]);

        match &vault.nodes[0] {
            VaultNode::Directory(directory) => assert_eq!(directory.name, "archive"),
            other => panic!("expected directory first, got {other:?}"),
        }
        assert!(vault.warnings.is_empty());
    }

    #[test]
    fn rejects_missing_paths_and_files() {
        let root = TestDir::new();
        let file = root.write("note.md", "text");

        assert!(matches!(
            scan_vault(&root.path().join("missing")),
            Err(VaultError::NotFound(_))
        ));
        assert!(matches!(
            scan_vault(&file),
            Err(VaultError::NotADirectory(_))
        ));
    }

    #[cfg(unix)]
    #[test]
    fn skips_symlinks() {
        use std::os::unix::fs::symlink;

        let root = TestDir::new();
        let outside = TestDir::new();
        outside.write("outside.md", "outside");
        root.write("inside.md", "inside");

        symlink(outside.path(), root.path().join("linked-dir")).expect("dir symlink");
        symlink(
            outside.path().join("outside.md"),
            root.path().join("linked.md"),
        )
        .expect("file symlink");

        let vault = scan_vault(root.path()).expect("scan vault");
        assert_eq!(vault.note_count(), 1);
        assert_eq!(vault.files[0].title, "inside");
    }

    #[test]
    fn reads_documents_and_truncates_large_previews() {
        let root = TestDir::new();
        let note = root.write("note.md", "line one\nline two\n");
        let loaded = read_document(&note).expect("read note");
        assert_eq!(loaded.lines, 2);
        assert!(!loaded.truncated);
        assert_eq!(loaded.content, "line one\nline two\n");

        let medium = root.write("medium.md", &"a".repeat(MAX_EDITABLE_BYTES as usize + 10));
        let loaded = read_document(&medium).expect("read medium note");
        assert!(!loaded.truncated);
        assert!(loaded.read_only);
        assert_eq!(loaded.content.len(), MAX_EDITABLE_BYTES as usize + 10);

        let large = root.write("large.md", &"a".repeat(MAX_PREVIEW_BYTES as usize + 10));
        let loaded = read_document(&large).expect("read large note");
        assert!(loaded.truncated);
        assert!(loaded.read_only);
        assert_eq!(loaded.content.len(), MAX_PREVIEW_BYTES as usize);
    }

    #[test]
    fn rejects_invalid_utf8_without_panicking() {
        let root = TestDir::new();
        let path = root.path().join("invalid.md");
        fs::write(&path, [0xff, 0xfe, 0xfd]).expect("write invalid bytes");

        assert!(matches!(
            read_document(&path),
            Err(VaultError::InvalidUtf8(_))
        ));
    }

    #[test]
    fn saves_atomically_and_detects_conflicts() {
        use std::time::UNIX_EPOCH;

        let root = TestDir::new();
        let note = root.write("note.md", "old");

        let saved = save_document(&note, "new", None, false).expect("save");
        assert_eq!(saved.bytes, 3);
        assert_eq!(fs::read_to_string(&note).expect("read"), "new");
        assert!(!note.with_file_name(".note.md").exists());

        let conflict = save_document(&note, "lost", Some(UNIX_EPOCH), false);
        assert!(matches!(conflict, Err(WriteError::Conflict)));
        assert_eq!(fs::read_to_string(&note).expect("read"), "new");

        save_document(&note, "forced", Some(UNIX_EPOCH), true).expect("forced save");
        assert_eq!(fs::read_to_string(&note).expect("read"), "forced");

        let leftovers = fs::read_dir(root.path())
            .expect("read dir")
            .filter_map(Result::ok)
            .filter(|entry| entry.file_name().to_string_lossy().contains(".tmp"))
            .count();
        assert_eq!(leftovers, 0);
    }

    #[cfg(unix)]
    #[test]
    fn saves_preserve_file_permissions() {
        use std::os::unix::fs::PermissionsExt;

        let root = TestDir::new();
        let note = root.write("mode.md", "before");
        fs::set_permissions(&note, fs::Permissions::from_mode(0o640)).expect("set mode");

        save_document(&note, "after", None, false).expect("save");
        let mode = fs::metadata(&note).expect("metadata").permissions().mode() & 0o777;
        assert_eq!(mode, 0o640);
    }

    #[test]
    fn creates_new_notes_without_overwriting() {
        let root = TestDir::new();
        let note = root.path().join("fresh.md");

        create_document(&note).expect("create");
        assert_eq!(fs::read_to_string(&note).expect("read"), "");
        assert!(matches!(
            create_document(&note),
            Err(WriteError::AlreadyExists(_))
        ));
    }

    #[test]
    fn persists_arabic_content_and_tags() {
        let root = TestDir::new();
        let note = root.write("arabic.md", "---\ntags: [بحث]\n---\nمرحبا\n");
        let loaded = read_document(&note).expect("read");
        assert_eq!(loaded.tags, vec!["بحث"]);

        save_document(&note, &loaded.content, None, false).expect("save");
        let reloaded = read_document(&note).expect("re-read");
        assert_eq!(reloaded.content, loaded.content);
        assert_eq!(reloaded.tags, vec!["بحث"]);
    }

    #[test]
    #[ignore = "performance probe; run explicitly"]
    fn bench_large_file_io() {
        for size in [1024 * 1024usize, 2 * 1024 * 1024] {
            let root = TestDir::new();
            let path = root.write("large.md", &"a".repeat(size));

            let mut reads = Vec::new();
            for _ in 0..10 {
                let started = std::time::Instant::now();
                let loaded = read_document(&path).expect("read");
                std::hint::black_box(loaded);
                reads.push(started.elapsed());
            }
            let mut writes = Vec::new();
            let content = "b".repeat(size);
            for _ in 0..10 {
                let started = std::time::Instant::now();
                save_document(&path, &content, None, true).expect("save");
                writes.push(started.elapsed());
            }
            reads.sort();
            writes.sort();
            println!(
                "file-io {}MB: read_median={:?} write_median={:?}",
                size / (1024 * 1024),
                reads[reads.len() / 2],
                writes[writes.len() / 2]
            );
        }
    }

    /// Functional scale check, not a benchmark. Run explicitly:
    /// `cargo test scans_one_thousand_files -- --ignored --nocapture`
    #[test]
    #[ignore = "scale check; run explicitly"]
    fn scans_one_thousand_files() {
        let root = TestDir::new();
        for index in 0..1_000 {
            root.write(&format!("notes/note-{index:04}.md"), "# Note");
        }

        let started = std::time::Instant::now();
        let vault = scan_vault(root.path()).expect("scan vault");
        println!(
            "scanned {} notes in {:?}",
            vault.note_count(),
            started.elapsed()
        );

        assert_eq!(vault.note_count(), 1_000);
    }
}
