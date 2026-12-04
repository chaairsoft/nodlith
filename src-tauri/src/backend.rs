use std::path::{Path, PathBuf};
use std::sync::Mutex;

use nodlith_core::dto::{
    GraphDto, NoteDocumentDto, NoteSummaryDto, SavedNoteDto, SearchHitDto, TagGroupDto,
    UnresolvedLinkDto, VaultSummaryDto,
};
use nodlith_runtime::{
    HistoryStateDto, RuntimeError, SharedWorkspace, TrashEntryDto, UndoOutcomeDto,
};
use nodlith_settings::{Recovery, RecoveryStore, Session, SessionStore, Settings, SettingsStore};
use nodlith_storage::archive::{self, ExportSummary, ImportSummary};
use nodlith_storage::watcher::{VaultEvent, VaultWatcher};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

/// The host platform, so the interface can match the native window chrome.
#[tauri::command]
pub fn desktop_platform() -> &'static str {
    std::env::consts::OS
}

#[tauri::command]
pub fn default_vault(app: AppHandle) -> Result<Option<String>, RuntimeError> {
    let stored = settings_store(&app)?.load().ok().flatten();
    if let Some(settings) = stored
        && let Some(path) = settings.last_vault
        && Path::new(&path).is_dir()
    {
        return Ok(Some(path));
    }

    Ok(None)
}

/// The running vault watcher, if it could be started.
///
/// Dropping the watcher stops watching, so replacing it on every open is enough
/// to guarantee exactly one active watch.
#[derive(Default)]
pub struct WatchState(Mutex<Option<VaultWatcher>>);

#[derive(Clone, Serialize)]
struct VaultChangePayload {
    kind: &'static str,
    paths: Vec<String>,
}

fn restart_watcher(app: &AppHandle, watch: &State<'_, WatchState>, root: Option<PathBuf>) {
    let Ok(mut slot) = watch.0.lock() else {
        return;
    };
    *slot = None;

    let Some(root) = root else {
        return;
    };

    let handle = app.clone();
    match VaultWatcher::start(&root, move |event: VaultEvent| {
        let payload = VaultChangePayload {
            kind: event.kind.as_str(),
            paths: event.paths,
        };
        let _ = handle.emit("vault:changed", payload);
    }) {
        Ok(watcher) => *slot = Some(watcher),
        // A missing watch is not fatal: the interface keeps its manual refresh.
        Err(error) => log::warn!("vault watcher unavailable: {error}"),
    }
}

#[tauri::command]
pub fn open_vault(
    app: AppHandle,
    state: State<'_, SharedWorkspace>,
    watch: State<'_, WatchState>,
    path: String,
) -> Result<VaultSummaryDto, RuntimeError> {
    let _ = app.emit("vault_scan_started", serde_json::json!({ "path": path }));
    let summary = {
        let mut workspace = state.lock()?;
        workspace.open(Path::new(&path))?
    };
    let root = state.lock()?.root().map(Path::to_path_buf);
    restart_watcher(&app, &watch, root);
    let _ = app.emit("vault_scan_finished", &summary);
    let _ = app.emit("index_finished", &summary);
    Ok(summary)
}

#[tauri::command]
pub fn close_vault(
    state: State<'_, SharedWorkspace>,
    watch: State<'_, WatchState>,
) -> Result<(), RuntimeError> {
    if let Ok(mut slot) = watch.0.lock() {
        *slot = None;
    }
    state.lock()?.close();
    Ok(())
}

#[tauri::command]
pub fn read_note(
    state: State<'_, SharedWorkspace>,
    path: String,
) -> Result<NoteDocumentDto, RuntimeError> {
    state.lock()?.read_note(Path::new(&path))
}

#[tauri::command]
pub fn save_note(
    state: State<'_, SharedWorkspace>,
    path: String,
    content: String,
    expected_modified_millis: Option<u64>,
    force: bool,
) -> Result<SavedNoteDto, RuntimeError> {
    state
        .lock()?
        .save_note(Path::new(&path), &content, expected_modified_millis, force)
}

#[tauri::command]
pub fn create_note(
    app: AppHandle,
    state: State<'_, SharedWorkspace>,
    name: String,
    folder: Option<String>,
) -> Result<SavedNoteDto, RuntimeError> {
    let saved = state
        .lock()?
        .create_note_in(folder.as_deref().map(Path::new), &name)?;
    let summary = state.lock()?.summary()?;
    let _ = app.emit("vault_scan_finished", &summary);
    let _ = app.emit("index_finished", &summary);
    Ok(saved)
}

/// Read an image or attachment inside the vault as raw bytes.
///
/// Returning `tauri::ipc::Response` hands an `ArrayBuffer` to JavaScript, so the
/// preview can turn vault-relative images into object URLs without exposing the
/// filesystem through the asset protocol.
#[tauri::command]
pub fn read_media(
    state: State<'_, SharedWorkspace>,
    path: String,
) -> Result<tauri::ipc::Response, RuntimeError> {
    const MAX_ATTACHMENT_BYTES: u64 = 32 * 1024 * 1024;
    let target = { state.lock()?.resolve_vault_path(Path::new(&path))? };
    let display = nodlith_core::paths::display(&target);
    let metadata = std::fs::metadata(&target).map_err(|error| RuntimeError::Io {
        path: display.clone(),
        detail: error.to_string(),
    })?;
    if !metadata.is_file() {
        return Err(RuntimeError::NotAFile { path: display });
    }
    if metadata.len() > MAX_ATTACHMENT_BYTES {
        return Err(RuntimeError::Internal {
            detail: format!(
                "attachment is larger than {} MB",
                MAX_ATTACHMENT_BYTES / (1024 * 1024)
            ),
        });
    }
    let bytes = std::fs::read(&target).map_err(|error| RuntimeError::Io {
        path: nodlith_core::paths::display(&target),
        detail: error.to_string(),
    })?;
    Ok(tauri::ipc::Response::new(bytes))
}

#[tauri::command]
pub fn open_location(state: State<'_, SharedWorkspace>, path: String) -> Result<(), RuntimeError> {
    let target = { state.lock()?.resolve_vault_path(Path::new(&path))? };
    reveal_in_file_manager(&target)
}

#[cfg(target_os = "linux")]
fn reveal_in_file_manager(path: &Path) -> Result<(), RuntimeError> {
    let target = if path.is_dir() {
        path.to_path_buf()
    } else {
        path.parent().unwrap_or(path).to_path_buf()
    };
    let mut command = std::process::Command::new("xdg-open");
    command.arg(&target);
    if command.spawn().is_err() {
        std::process::Command::new("gio")
            .arg("open")
            .arg(&target)
            .spawn()
            .map_err(|error| RuntimeError::Internal {
                detail: format!("cannot open the file manager: {error}"),
            })?;
    }
    Ok(())
}

#[cfg(target_os = "windows")]
fn reveal_in_file_manager(path: &Path) -> Result<(), RuntimeError> {
    let mut command = std::process::Command::new("explorer");
    if path.is_dir() {
        command.arg(path);
    } else {
        command.arg(format!("/select,{}", path.display()));
    }
    command.spawn().map_err(|error| RuntimeError::Internal {
        detail: format!("cannot open the file manager: {error}"),
    })?;
    Ok(())
}

#[cfg(target_os = "macos")]
fn reveal_in_file_manager(path: &Path) -> Result<(), RuntimeError> {
    let mut command = std::process::Command::new("open");
    if path.is_dir() {
        command.arg(path);
    } else {
        command.arg("-R").arg(path);
    }
    command.spawn().map_err(|error| RuntimeError::Internal {
        detail: format!("cannot open the file manager: {error}"),
    })?;
    Ok(())
}

#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
fn reveal_in_file_manager(_path: &Path) -> Result<(), RuntimeError> {
    Err(RuntimeError::Internal {
        detail: "opening locations is not supported on this platform".to_string(),
    })
}

#[tauri::command]
pub fn create_folder(
    state: State<'_, SharedWorkspace>,
    parent: String,
    name: String,
) -> Result<String, RuntimeError> {
    state.lock()?.create_folder(Path::new(&parent), &name)
}

#[tauri::command]
pub fn move_entry(
    state: State<'_, SharedWorkspace>,
    path: String,
    destination: String,
) -> Result<String, RuntimeError> {
    state
        .lock()?
        .move_entry(Path::new(&path), Path::new(&destination))
}

#[tauri::command]
pub fn rename_entry(
    state: State<'_, SharedWorkspace>,
    path: String,
    name: String,
) -> Result<String, RuntimeError> {
    state.lock()?.rename_entry(Path::new(&path), &name)
}

#[tauri::command]
pub fn undo_last(
    app: AppHandle,
    state: State<'_, SharedWorkspace>,
) -> Result<Option<UndoOutcomeDto>, RuntimeError> {
    let trash = trash_root(&app)?;
    state.lock()?.undo_last(&trash)
}

#[tauri::command]
pub fn redo_last(
    app: AppHandle,
    state: State<'_, SharedWorkspace>,
) -> Result<Option<UndoOutcomeDto>, RuntimeError> {
    let trash = trash_root(&app)?;
    state.lock()?.redo_last(&trash)
}

#[tauri::command]
pub fn history_state(state: State<'_, SharedWorkspace>) -> Result<HistoryStateDto, RuntimeError> {
    Ok(state.lock()?.history_state())
}

fn trash_root(app: &AppHandle) -> Result<PathBuf, RuntimeError> {
    let directory = app
        .path()
        .app_data_dir()
        .map_err(|error| RuntimeError::Internal {
            detail: error.to_string(),
        })?;
    Ok(directory.join("trash"))
}

#[tauri::command]
pub fn trash_note(
    app: AppHandle,
    state: State<'_, SharedWorkspace>,
    path: String,
) -> Result<TrashEntryDto, RuntimeError> {
    let trash = trash_root(&app)?;
    state.lock()?.trash_note(Path::new(&path), &trash)
}

#[tauri::command]
pub fn trash_folder(
    app: AppHandle,
    state: State<'_, SharedWorkspace>,
    path: String,
) -> Result<TrashEntryDto, RuntimeError> {
    let trash = trash_root(&app)?;
    state.lock()?.trash_folder(Path::new(&path), &trash)
}

#[tauri::command]
pub fn list_trash(
    app: AppHandle,
    state: State<'_, SharedWorkspace>,
) -> Result<Vec<TrashEntryDto>, RuntimeError> {
    let trash = trash_root(&app)?;
    state.lock()?.list_trash(&trash)
}

#[tauri::command]
pub fn restore_trash(
    app: AppHandle,
    state: State<'_, SharedWorkspace>,
    id: String,
) -> Result<String, RuntimeError> {
    let trash = trash_root(&app)?;
    state.lock()?.restore_trash(&trash, &id)
}

#[tauri::command]
pub fn purge_trash(
    app: AppHandle,
    state: State<'_, SharedWorkspace>,
    id: String,
) -> Result<(), RuntimeError> {
    let trash = trash_root(&app)?;
    state.lock()?.purge_trash(&trash, &id)
}

#[tauri::command]
pub fn empty_trash(
    app: AppHandle,
    state: State<'_, SharedWorkspace>,
) -> Result<usize, RuntimeError> {
    let trash = trash_root(&app)?;
    state.lock()?.empty_trash(&trash)
}

#[tauri::command]
pub fn search(
    state: State<'_, SharedWorkspace>,
    query: String,
) -> Result<Vec<SearchHitDto>, RuntimeError> {
    state.lock()?.search(&query)
}

#[tauri::command]
pub fn tags(state: State<'_, SharedWorkspace>) -> Result<Vec<TagGroupDto>, RuntimeError> {
    state.lock()?.tags()
}

#[tauri::command]
pub fn graph(state: State<'_, SharedWorkspace>) -> Result<GraphDto, RuntimeError> {
    state.lock()?.graph()
}

#[tauri::command]
pub fn backlinks(
    state: State<'_, SharedWorkspace>,
    path: String,
) -> Result<Vec<NoteSummaryDto>, RuntimeError> {
    state.lock()?.backlinks(Path::new(&path))
}

#[tauri::command]
pub fn unresolved_links(
    state: State<'_, SharedWorkspace>,
    path: String,
) -> Result<Vec<UnresolvedLinkDto>, RuntimeError> {
    state.lock()?.unresolved_links(Path::new(&path))
}

/// Whether this build has a real updater endpoint and public key configured.
///
/// The repository ships placeholders so a fresh checkout still builds. The UI
/// hides the update controls until both values are replaced.
#[tauri::command]
pub fn updater_ready(app: AppHandle) -> bool {
    let Some(updater) = app.config().plugins.0.get("updater") else {
        return false;
    };
    let pubkey = updater
        .get("pubkey")
        .and_then(|value| value.as_str())
        .unwrap_or_default();
    let endpoint = updater
        .get("endpoints")
        .and_then(|value| value.as_array())
        .and_then(|value| value.first())
        .and_then(|value| value.as_str())
        .unwrap_or_default();

    let key_ready = !pubkey.is_empty() && !pubkey.contains("PLACEHOLDER");
    let url_ready = !endpoint.is_empty() && !endpoint.contains("/OWNER/");
    key_ready && url_ready
}

fn session_store(app: &AppHandle, vault: &Path) -> Result<SessionStore, RuntimeError> {
    let directory = app
        .path()
        .app_config_dir()
        .map_err(|error| RuntimeError::Internal {
            detail: error.to_string(),
        })?;
    Ok(SessionStore::in_directory(&directory, vault))
}

fn archive_error(error: archive::ArchiveError) -> RuntimeError {
    RuntimeError::Internal {
        detail: error.to_string(),
    }
}

/// Write the open vault to a ZIP archive at `destination`.
#[tauri::command]
pub fn export_vault(
    state: State<'_, SharedWorkspace>,
    destination: String,
) -> Result<ExportSummary, RuntimeError> {
    let root = state
        .lock()?
        .root()
        .map(Path::to_path_buf)
        .ok_or(RuntimeError::NoVault)?;

    archive::export_vault(&root, Path::new(&destination)).map_err(archive_error)
}

/// Extract a Nodlith archive into `destination`, which must be new or empty.
#[tauri::command]
pub fn import_vault(
    archive_path: String,
    destination: String,
) -> Result<ImportSummary, RuntimeError> {
    archive::import_vault(Path::new(&archive_path), Path::new(&destination)).map_err(archive_error)
}

fn recovery_store(app: &AppHandle, vault: &Path) -> Result<RecoveryStore, RuntimeError> {
    let directory = app
        .path()
        .app_config_dir()
        .map_err(|error| RuntimeError::Internal {
            detail: error.to_string(),
        })?;
    Ok(RecoveryStore::in_directory(&directory, vault))
}

/// Unsaved edits mirrored for crash recovery, if any.
#[tauri::command]
pub fn read_recovery(
    state: State<'_, SharedWorkspace>,
    app: AppHandle,
) -> Result<Option<Recovery>, RuntimeError> {
    let root = state.lock()?.root().map(Path::to_path_buf);
    let Some(root) = root else {
        return Ok(None);
    };

    recovery_store(&app, &root)?
        .load()
        .map_err(|error| RuntimeError::Internal {
            detail: error.to_string(),
        })
}

#[tauri::command]
pub fn write_recovery(
    state: State<'_, SharedWorkspace>,
    app: AppHandle,
    recovery: Recovery,
) -> Result<(), RuntimeError> {
    let root = state.lock()?.root().map(Path::to_path_buf);
    let Some(root) = root else {
        return Ok(());
    };

    recovery_store(&app, &root)?
        .save(&recovery)
        .map_err(|error| RuntimeError::Internal {
            detail: error.to_string(),
        })
}

#[tauri::command]
pub fn clear_recovery(
    state: State<'_, SharedWorkspace>,
    app: AppHandle,
) -> Result<(), RuntimeError> {
    let root = state.lock()?.root().map(Path::to_path_buf);
    let Some(root) = root else {
        return Ok(());
    };

    recovery_store(&app, &root)?
        .clear()
        .map_err(|error| RuntimeError::Internal {
            detail: error.to_string(),
        })
}

/// Restore the interface session saved for the open vault, if any.
#[tauri::command]
pub fn read_session(
    state: State<'_, SharedWorkspace>,
    app: AppHandle,
) -> Result<Option<Session>, RuntimeError> {
    let root = state.lock()?.root().map(Path::to_path_buf);
    let Some(root) = root else {
        return Ok(None);
    };

    session_store(&app, &root)?
        .load()
        .map_err(|error| RuntimeError::Internal {
            detail: error.to_string(),
        })
}

/// Persist the interface session for the open vault.
#[tauri::command]
pub fn write_session(
    state: State<'_, SharedWorkspace>,
    app: AppHandle,
    session: Session,
) -> Result<(), RuntimeError> {
    let root = state.lock()?.root().map(Path::to_path_buf);
    let Some(root) = root else {
        return Ok(());
    };

    session_store(&app, &root)?
        .save(&session)
        .map_err(|error| RuntimeError::Internal {
            detail: error.to_string(),
        })
}

#[tauri::command]
pub fn quit_app(app: AppHandle) {
    app.exit(0);
}

fn settings_store(app: &AppHandle) -> Result<SettingsStore, RuntimeError> {
    let directory = app
        .path()
        .app_config_dir()
        .map_err(|error| RuntimeError::Internal {
            detail: error.to_string(),
        })?;
    let store = SettingsStore::in_directory(&directory);

    // Early builds used `com.nodlith.app`, which ends with the reserved macOS
    // bundle extension. Move those settings once to the new identifier folder.
    if let Some(parent) = directory.parent() {
        let legacy = SettingsStore::in_directory(parent.join("com.nodlith.app"));
        let _ = store.migrate_from(&legacy);
    }

    Ok(store)
}

#[tauri::command]
pub fn read_settings(app: AppHandle) -> Result<Option<Settings>, RuntimeError> {
    settings_store(&app)?
        .load()
        .map_err(|error| RuntimeError::Internal {
            detail: error.to_string(),
        })
}

#[tauri::command]
pub fn write_settings(app: AppHandle, settings: Settings) -> Result<(), RuntimeError> {
    settings_store(&app)?
        .save(&settings)
        .map_err(|error| RuntimeError::Internal {
            detail: error.to_string(),
        })
}

/// A plain-text report for a bug report: version, platform, webview, vault
/// path, and the tail of the rotating log. Note content is never included.
#[tauri::command]
pub fn diagnostics(
    app: AppHandle,
    state: State<'_, SharedWorkspace>,
) -> Result<String, RuntimeError> {
    let log_directory = app
        .path()
        .app_log_dir()
        .map_err(|error| RuntimeError::Internal {
            detail: error.to_string(),
        })?;
    let log_tail = crate::diagnostics::read_log_tail(&log_directory)
        .unwrap_or_else(|| "(no log file yet)".to_string());
    let vault = state.lock()?.root().map(Path::to_path_buf);
    let webview = tauri::webview_version().unwrap_or_else(|_| "unknown".to_string());

    Ok(crate::diagnostics::report(
        &app.package_info().version.to_string(),
        std::env::consts::OS,
        std::env::consts::ARCH,
        &webview,
        vault.as_deref(),
        &log_tail,
    ))
}

/// Restore every persisted setting to its default value.
///
/// The vault, notes, and trash are untouched; only `settings.ron` is rewritten.
#[tauri::command]
pub fn reset_settings(app: AppHandle) -> Result<Settings, RuntimeError> {
    let defaults = Settings::default();
    settings_store(&app)?
        .save(&defaults)
        .map_err(|error| RuntimeError::Internal {
            detail: error.to_string(),
        })?;
    Ok(defaults)
}
