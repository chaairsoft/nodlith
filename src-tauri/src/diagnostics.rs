//! Human-readable diagnostics for a bug report.
//!
//! The report contains the application version, platform, webview version,
//! vault path, and a bounded tail of the rotating log. It never reads note
//! content and is only produced when the user asks for it.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Base name of the log file written by `tauri-plugin-log`.
pub const LOG_FILE_NAME: &str = "nodlith";
/// Rotate the log before it grows past this size.
pub const LOG_MAX_FILE_SIZE: u128 = 512 * 1024;
const LOG_TAIL_LINES: usize = 200;
const LOG_TAIL_BYTES: usize = 64 * 1024;

/// Keep the last `max_lines` lines without exceeding `max_bytes`.
///
/// The cut is moved forward to a UTF-8 boundary, so a multi-byte character is
/// never split. The result starts with a marker when older text was dropped.
pub fn tail(text: &str, max_lines: usize, max_bytes: usize) -> String {
    if text.is_empty() {
        return String::new();
    }

    let mut start = text.len().saturating_sub(max_bytes);
    while start < text.len() && !text.is_char_boundary(start) {
        start += 1;
    }
    let truncated = start > 0;
    let slice = &text[start..];

    let lines: Vec<&str> = slice.lines().collect();
    let first = lines.len().saturating_sub(max_lines);
    let truncated = truncated || first > 0;
    let kept = lines[first..].join("\n");
    if truncated {
        format!("(earlier log lines omitted)\n{kept}")
    } else {
        kept
    }
}

/// The newest active or rotated Nodlith log in `directory`.
pub fn latest_log_file(directory: &Path) -> Option<PathBuf> {
    let mut logs: Vec<(SystemTime, PathBuf)> = fs::read_dir(directory)
        .ok()?
        .filter_map(|entry| {
            let entry = entry.ok()?;
            let path = entry.path();
            if !path.is_file() {
                return None;
            }
            let name = path.file_name()?.to_string_lossy();
            if !name.starts_with(LOG_FILE_NAME) || path.extension()? != "log" {
                return None;
            }
            let modified = entry
                .metadata()
                .ok()?
                .modified()
                .unwrap_or(SystemTime::UNIX_EPOCH);
            Some((modified, path))
        })
        .collect();

    logs.sort_by(|(left_time, left_path), (right_time, right_path)| {
        right_time
            .cmp(left_time)
            .then_with(|| right_path.cmp(left_path))
    });
    logs.into_iter().next().map(|(_, path)| path)
}

/// Read a bounded tail of the newest log file, if there is one.
pub fn read_log_tail(directory: &Path) -> Option<String> {
    let path = latest_log_file(directory)?;
    let bytes = fs::read(path).ok()?;
    let text = String::from_utf8_lossy(&bytes);
    Some(tail(&text, LOG_TAIL_LINES, LOG_TAIL_BYTES))
}

/// Format the user-visible report. Keep this free of note content.
pub fn report(
    version: &str,
    os: &str,
    arch: &str,
    webview: &str,
    vault: Option<&Path>,
    log_tail: &str,
) -> String {
    let vault = vault
        .map(|path| path.display().to_string())
        .unwrap_or_else(|| "(no vault open)".to_string());
    let log_tail = if log_tail.trim().is_empty() {
        "(no log entries)"
    } else {
        log_tail.trim_end()
    };

    format!(
        "Nodlith diagnostics\n\
         Version: {version}\n\
         OS: {os} ({arch})\n\
         WebView: {webview}\n\
         Vault: {vault}\n\
         \n\
         Log tail:\n{log_tail}\n"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn temp_dir(tag: &str) -> PathBuf {
        let directory = std::env::temp_dir().join(format!(
            "nodlith-diagnostics-{tag}-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        ));
        fs::create_dir_all(&directory).expect("create temp dir");
        directory
    }

    #[test]
    fn tail_keeps_the_last_lines_and_marks_an_older_cut() {
        let text = "one\ntwo\nthree\nfour\n";
        assert_eq!(
            tail(text, 3, 1024),
            "(earlier log lines omitted)\ntwo\nthree\nfour"
        );
        assert_eq!(tail("one\ntwo\nthree", 5, 1024), "one\ntwo\nthree");
    }

    #[test]
    fn tail_does_not_split_a_multibyte_character() {
        let text = "first\nمرحبا\nآخر\n";
        let result = tail(text, 200, 12);
        assert!(result.contains("آخر"));
        // The cut must still be valid UTF-8.
        assert_eq!(result, result.to_string());
    }

    #[test]
    fn latest_log_file_ignores_other_files() {
        let directory = temp_dir("latest");
        let older = directory.join("nodlith_20260101_000000.log");
        let newer = directory.join("nodlith.log");
        fs::write(&older, "old").expect("write old");
        fs::write(&newer, "new").expect("write new");
        fs::write(directory.join("other.log"), "other").expect("write other");

        let older_time = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(10);
        let newer_time = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(20);
        fs::OpenOptions::new()
            .write(true)
            .open(&older)
            .expect("open old")
            .set_modified(older_time)
            .expect("set old time");
        fs::OpenOptions::new()
            .write(true)
            .open(&newer)
            .expect("open new")
            .set_modified(newer_time)
            .expect("set new time");

        assert_eq!(latest_log_file(&directory).expect("newest log"), newer);
        assert_eq!(read_log_tail(&directory).expect("tail"), "new");

        fs::remove_dir_all(directory).expect("clean temp dir");
    }

    #[test]
    fn report_lists_platform_details_without_note_content() {
        let report = report(
            "0.5.0",
            "linux",
            "x86_64",
            "WebKitGTK 2.48",
            Some(Path::new("/home/user/Notes")),
            "warning: watcher unavailable\n",
        );

        assert!(report.contains("Version: 0.5.0"));
        assert!(report.contains("OS: linux (x86_64)"));
        assert!(report.contains("WebView: WebKitGTK 2.48"));
        assert!(report.contains("Vault: /home/user/Notes"));
        assert!(report.contains("warning: watcher unavailable"));
        assert!(!report.contains("# Secret note"));
    }

    #[test]
    fn report_handles_a_missing_vault_and_empty_log() {
        let report = report("0.5.0", "windows", "x86_64", "unknown", None, "");
        assert!(report.contains("Vault: (no vault open)"));
        assert!(report.contains("(no log entries)"));
    }

    #[test]
    fn a_log_written_after_rotation_is_still_readable() {
        let directory = temp_dir("rotation");
        let path = directory.join("nodlith.log");
        let mut file = fs::File::create(&path).expect("create log");
        writeln!(file, "first line").expect("write log");
        writeln!(file, "second line").expect("write log");

        let content = fs::read_to_string(&path).expect("read log");
        assert!(content.contains("second line"));
        assert!(
            read_log_tail(&directory)
                .expect("tail")
                .contains("second line")
        );

        fs::remove_dir_all(directory).expect("clean temp dir");
    }
}
