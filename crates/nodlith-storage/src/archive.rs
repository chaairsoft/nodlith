//! Vault export and import as a ZIP archive.
//!
//! An archive holds the vault's files exactly as they are on disk, plus a
//! manifest. Import extracts into a staging directory, validates every entry,
//! and only then moves it into place, so a failed import cannot leave a
//! half-written vault behind.
//!
//! The archive is not encrypted: it is a backup, not a secret channel.

use std::fs::{self, File};
use std::io::Write;
use std::path::{Component, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use zip::read::ZipArchive;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use crate::ignore::is_ignored;

/// Bumped when the manifest or the layout changes.
pub const FORMAT_VERSION: u32 = 1;
/// Stored at the archive root; excluded from the imported vault.
pub const MANIFEST_NAME: &str = "nodlith-export.json";
pub const MAX_ENTRIES: u64 = 20_000;
pub const MAX_BYTES: u64 = 2 * 1024 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Manifest {
    /// Archive format, not the application version.
    pub format: u32,
    /// Seconds since the Unix epoch.
    pub created_at: u64,
    pub files: u64,
    pub bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportSummary {
    pub files: u64,
    pub bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportSummary {
    pub files: u64,
    pub bytes: u64,
    pub destination: String,
}

#[derive(Debug)]
pub enum ArchiveError {
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    Zip(zip::result::ZipError),
    /// The destination exists and is not a directory, or a file blocks it.
    DestinationExists(PathBuf),
    /// Import only into an empty folder; merging two vaults is not supported.
    DestinationNotEmpty(PathBuf),
    /// An entry could escape the destination or is not a regular file.
    UnsafeEntry(String),
    MissingManifest,
    UnsupportedFormat(u32),
    TooManyEntries(u64),
    TooLarge(u64),
}

impl std::fmt::Display for ArchiveError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io { path, source } => write!(formatter, "{}: {source}", path.display()),
            Self::Zip(error) => write!(formatter, "archive is invalid: {error}"),
            Self::DestinationExists(path) => {
                write!(
                    formatter,
                    "{} already exists and is not a folder",
                    path.display()
                )
            }
            Self::DestinationNotEmpty(path) => write!(
                formatter,
                "{} is not empty; import into a new or empty folder",
                path.display()
            ),
            Self::UnsafeEntry(name) => write!(formatter, "refused unsafe entry: {name}"),
            Self::MissingManifest => write!(
                formatter,
                "this is not a Nodlith export: {MANIFEST_NAME} is missing"
            ),
            Self::UnsupportedFormat(format) => {
                write!(formatter, "archive format {format} is not supported")
            }
            Self::TooManyEntries(count) => {
                write!(formatter, "archive has more than {count} files")
            }
            Self::TooLarge(bytes) => write!(formatter, "archive is larger than {bytes} bytes"),
        }
    }
}

impl std::error::Error for ArchiveError {}

fn io(path: &Path, source: std::io::Error) -> ArchiveError {
    ArchiveError::Io {
        path: path.to_path_buf(),
        source,
    }
}

/// Write every file under `root` into a ZIP at `destination`.
pub fn export_vault(root: &Path, destination: &Path) -> Result<ExportSummary, ArchiveError> {
    let file = File::create_new(destination).map_err(|error| io(destination, error))?;
    let mut writer = ZipWriter::new(file);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

    let mut files = 0u64;
    let mut bytes = 0u64;
    let mut stack = vec![root.to_path_buf()];

    while let Some(directory) = stack.pop() {
        let mut entries = fs::read_dir(&directory)
            .map_err(|error| io(&directory, error))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| io(&directory, error))?;
        entries.sort_by_key(|entry| entry.file_name());

        for entry in entries {
            let name = entry.file_name().to_string_lossy().to_string();
            let path = entry.path();
            if is_ignored(&path, &name) {
                continue;
            }
            let file_type = entry.file_type().map_err(|error| io(&path, error))?;

            if file_type.is_dir() {
                let relative = relative_name(root, &path)?;
                writer
                    .add_directory(format!("{relative}/"), options)
                    .map_err(ArchiveError::Zip)?;
                stack.push(path);
            } else if file_type.is_file() {
                let relative = relative_name(root, &path)?;
                writer
                    .start_file(relative, options)
                    .map_err(ArchiveError::Zip)?;
                let data = fs::read(&path).map_err(|error| io(&path, error))?;
                writer.write_all(&data).map_err(|error| io(&path, error))?;

                files += 1;
                bytes += data.len() as u64;
                if files > MAX_ENTRIES {
                    return Err(ArchiveError::TooManyEntries(MAX_ENTRIES));
                }
                if bytes > MAX_BYTES {
                    return Err(ArchiveError::TooLarge(MAX_BYTES));
                }
            }
            // Symlinks are not vault content.
        }
    }

    let manifest = Manifest {
        format: FORMAT_VERSION,
        created_at: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_secs())
            .unwrap_or_default(),
        files,
        bytes,
    };
    writer
        .start_file(MANIFEST_NAME, options)
        .map_err(ArchiveError::Zip)?;
    writer
        .write_all(
            &serde_json::to_vec_pretty(&manifest).map_err(|error| ArchiveError::Io {
                path: destination.to_path_buf(),
                source: std::io::Error::other(error),
            })?,
        )
        .map_err(|error| io(destination, error))?;

    writer.finish().map_err(ArchiveError::Zip)?;
    Ok(ExportSummary { files, bytes })
}

/// Extract an archive into `destination`, which must be missing or empty.
pub fn import_vault(archive: &Path, destination: &Path) -> Result<ImportSummary, ArchiveError> {
    if destination.exists() {
        if !destination.is_dir() {
            return Err(ArchiveError::DestinationExists(destination.to_path_buf()));
        }
        let mut entries = fs::read_dir(destination).map_err(|error| io(destination, error))?;
        if entries.next().is_some() {
            return Err(ArchiveError::DestinationNotEmpty(destination.to_path_buf()));
        }
    }

    let staging = staging_path(destination)?;
    fs::create_dir_all(&staging).map_err(|error| io(&staging, error))?;

    let outcome = extract(archive, &staging).and_then(|(files, bytes)| {
        if destination.exists() {
            move_children(&staging, destination).map_err(|error| io(destination, error))?;
            fs::remove_dir_all(&staging).map_err(|error| io(&staging, error))?;
        } else {
            fs::rename(&staging, destination).map_err(|error| io(destination, error))?;
        }
        Ok((files, bytes))
    });

    match outcome {
        Ok((files, bytes)) => Ok(ImportSummary {
            files,
            bytes,
            destination: destination.display().to_string(),
        }),
        Err(error) => {
            let _ = fs::remove_dir_all(&staging);
            Err(error)
        }
    }
}

fn extract(archive: &Path, staging: &Path) -> Result<(u64, u64), ArchiveError> {
    let file = File::open(archive).map_err(|error| io(archive, error))?;
    let mut zip = ZipArchive::new(file).map_err(ArchiveError::Zip)?;

    let mut manifest: Option<Manifest> = None;
    let mut files = 0u64;
    let mut bytes = 0u64;

    for index in 0..zip.len() {
        let mut entry = zip.by_index(index).map_err(ArchiveError::Zip)?;
        let name = entry.name().map_err(ArchiveError::Zip)?.to_string();

        if name == MANIFEST_NAME {
            manifest = serde_json::from_reader(&mut entry).ok();
            continue;
        }

        let relative = safe_relative(name.trim_end_matches('/'))
            .ok_or_else(|| ArchiveError::UnsafeEntry(name.clone()))?;
        let target = staging.join(&relative);

        if entry.is_dir() {
            fs::create_dir_all(&target).map_err(|error| io(&target, error))?;
            continue;
        }

        if entry.unix_mode().is_some_and(is_symlink) {
            return Err(ArchiveError::UnsafeEntry(name));
        }

        bytes += entry.size();
        if bytes > MAX_BYTES {
            return Err(ArchiveError::TooLarge(MAX_BYTES));
        }
        files += 1;
        if files > MAX_ENTRIES {
            return Err(ArchiveError::TooManyEntries(MAX_ENTRIES));
        }

        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|error| io(parent, error))?;
        }
        let mut output = File::create_new(&target).map_err(|error| io(&target, error))?;
        std::io::copy(&mut entry, &mut output).map_err(|error| io(&target, error))?;
    }

    let manifest = manifest.ok_or(ArchiveError::MissingManifest)?;
    if manifest.format != FORMAT_VERSION {
        return Err(ArchiveError::UnsupportedFormat(manifest.format));
    }

    Ok((files, bytes))
}

fn relative_name(root: &Path, path: &Path) -> Result<String, ArchiveError> {
    let relative = path
        .strip_prefix(root)
        .map_err(|_| ArchiveError::UnsafeEntry(path.display().to_string()))?;

    let mut parts = Vec::new();
    for component in relative.components() {
        match component {
            Component::Normal(name) => parts.push(name.to_string_lossy().to_string()),
            _ => return Err(ArchiveError::UnsafeEntry(path.display().to_string())),
        }
    }

    Ok(parts.join("/"))
}

/// Reject absolute paths, parent traversal, and Windows separators.
fn safe_relative(name: &str) -> Option<PathBuf> {
    if name.is_empty() || name.len() > 1024 || name.starts_with('/') || name.contains('\\') {
        return None;
    }

    let mut path = PathBuf::new();
    for segment in name.split('/') {
        if segment.is_empty() || segment == "." || segment == ".." {
            return None;
        }
        path.push(segment);
    }

    Some(path)
}

fn is_symlink(mode: u32) -> bool {
    mode & 0o170_000 == 0o120_000
}

fn staging_path(destination: &Path) -> Result<PathBuf, ArchiveError> {
    let parent = destination
        .parent()
        .ok_or_else(|| ArchiveError::DestinationExists(destination.to_path_buf()))?;
    let name = destination
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| "vault".to_string());
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or_default();

    Ok(parent.join(format!(".{name}.import-{}-{nanos}", std::process::id())))
}

fn move_children(staging: &Path, destination: &Path) -> std::io::Result<()> {
    for entry in fs::read_dir(staging)? {
        let entry = entry?;
        fs::rename(entry.path(), destination.join(entry.file_name()))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{ArchiveError, MANIFEST_NAME, export_vault, import_vault};
    use std::fs;
    use std::io::Write;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU64, Ordering};
    use zip::ZipWriter;
    use zip::write::SimpleFileOptions;

    fn unique_directory(name: &str) -> PathBuf {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!(
            "nodlith-archive-{name}-{}-{id}",
            std::process::id()
        ))
    }

    fn sample_vault(root: &Path) {
        fs::create_dir_all(root.join("notes")).expect("create notes");
        fs::create_dir_all(root.join("attachments")).expect("create attachments");
        fs::create_dir_all(root.join(".git")).expect("create git");
        fs::write(root.join("README.md"), "# Home\n").expect("write");
        fs::write(root.join("notes/a.md"), "alpha\n").expect("write");
        fs::write(root.join("notes/b.md"), "beta\n").expect("write");
        fs::write(root.join("attachments/image.bin"), [0u8, 1, 2]).expect("write");
        fs::write(root.join(".git/config"), "ignored\n").expect("write");
    }

    fn read_tree(root: &Path) -> Vec<(String, Vec<u8>)> {
        let mut files = Vec::new();
        let mut stack = vec![root.to_path_buf()];
        while let Some(directory) = stack.pop() {
            for entry in fs::read_dir(&directory).expect("read dir") {
                let entry = entry.expect("entry");
                let path = entry.path();
                if path.is_dir() {
                    stack.push(path);
                } else {
                    let relative = path
                        .strip_prefix(root)
                        .expect("relative")
                        .to_string_lossy()
                        .to_string();
                    files.push((relative, fs::read(&path).expect("read file")));
                }
            }
        }
        files.sort_by(|left, right| left.0.cmp(&right.0));
        files
    }

    #[test]
    fn a_vault_round_trips_through_an_archive() {
        let source = unique_directory("source");
        let destination = unique_directory("destination");
        sample_vault(&source);
        let archive = unique_directory("archive").with_extension("zip");

        let exported = export_vault(&source, &archive).expect("export");
        assert_eq!(exported.files, 4, "the .git directory must be skipped");

        let imported = import_vault(&archive, &destination).expect("import");
        assert_eq!(imported.files, 4);

        let expected: Vec<_> = read_tree(&source)
            .into_iter()
            .filter(|(path, _)| !path.starts_with(".git/"))
            .collect();
        assert_eq!(expected, read_tree(&destination));

        for path in [source, destination] {
            let _ = fs::remove_dir_all(path);
        }
        let _ = fs::remove_file(archive);
    }

    #[test]
    fn importing_into_a_non_empty_folder_is_refused() {
        let source = unique_directory("source-nonempty");
        let destination = unique_directory("destination-nonempty");
        sample_vault(&source);
        fs::create_dir_all(&destination).expect("create destination");
        fs::write(destination.join("keep.md"), "mine\n").expect("write");
        let archive = unique_directory("archive-nonempty").with_extension("zip");
        export_vault(&source, &archive).expect("export");

        let error = import_vault(&archive, &destination).expect_err("must refuse");
        assert!(matches!(error, ArchiveError::DestinationNotEmpty(_)));
        assert!(destination.join("keep.md").exists());

        for path in [source, destination] {
            let _ = fs::remove_dir_all(path);
        }
        let _ = fs::remove_file(archive);
    }

    #[test]
    fn an_entry_that_escapes_the_destination_is_refused() {
        let archive = unique_directory("archive-slip").with_extension("zip");
        let destination = unique_directory("destination-slip");

        let file = fs::File::create(&archive).expect("create archive");
        let mut writer = ZipWriter::new(file);
        let options = SimpleFileOptions::default();
        writer.start_file(MANIFEST_NAME, options).expect("manifest");
        writer
            .write_all(br#"{"format":1,"createdAt":0,"files":1,"bytes":4}"#)
            .expect("write manifest");
        writer.start_file("../escape.md", options).expect("entry");
        writer.write_all(b"evil").expect("write");
        writer.finish().expect("finish");

        let error = import_vault(&archive, &destination).expect_err("must refuse");
        assert!(matches!(error, ArchiveError::UnsafeEntry(_)));
        assert!(!destination.exists());
        assert!(!destination.with_file_name("escape.md").exists());

        let _ = fs::remove_file(archive);
    }

    #[test]
    fn an_archive_without_a_manifest_is_refused() {
        let archive = unique_directory("archive-nomanifest").with_extension("zip");
        let destination = unique_directory("destination-nomanifest");

        let file = fs::File::create(&archive).expect("create archive");
        let mut writer = ZipWriter::new(file);
        writer
            .start_file("note.md", SimpleFileOptions::default())
            .expect("entry");
        writer.write_all(b"hello").expect("write");
        writer.finish().expect("finish");

        let error = import_vault(&archive, &destination).expect_err("must refuse");
        assert!(matches!(error, ArchiveError::MissingManifest));
        assert!(!destination.exists());

        let _ = fs::remove_file(archive);
    }
}
