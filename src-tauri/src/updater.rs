//! Update checking and installation.
//!
//! The JavaScript updater API cannot choose an endpoint, so both the check and
//! the install run here. Doing it in Rust also lets us translate updater
//! failures into states a user can act on instead of showing the raw plugin
//! message.
//!
//! `ReleaseNotFound` is what a `404` from
//! `releases/latest/download/latest.json` produces while the only published
//! releases are prereleases, because GitHub excludes them from `releases/latest`.
//! That is reported as `unpublished`, not as a failure.

use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

use serde::Serialize;
use tauri::async_runtime::{JoinHandle, channel};
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_updater::{Error as UpdaterError, Update, UpdaterExt};

/// Why a check or install failed, mirrored in `src-ui/src/types.ts`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum FailureReason {
    /// The server could not be reached: connection, DNS, proxy, or timeout.
    Unreachable,
    /// The server answered, but the response was not a usable manifest.
    Invalid,
    /// Anything else: configuration, filesystem, or platform support.
    Failed,
    /// The download was cancelled by the user.
    Cancelled,
}

/// A failure that the interface turns into a sentence the user can act on.
/// `detail` stays out of the main message and is shown as a tooltip.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateFailure {
    pub reason: FailureReason,
    pub detail: String,
}

/// Outcome of an update check, mirrored in `src-ui/src/types.ts`.
#[derive(Debug, Serialize)]
#[serde(
    tag = "status",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum UpdateCheck {
    /// The published version is not newer than the running one.
    Current,
    /// No endpoint returned a release manifest, usually because only
    /// prereleases exist and GitHub excludes them from `releases/latest`.
    Unpublished,
    /// A newer version is available and stored in [`UpdaterState`].
    Available {
        version: String,
        notes: String,
        /// Package size from the manifest, when the publisher included it.
        size: Option<u64>,
        /// A verified package from an earlier session is waiting.
        cached: bool,
    },
}

/// Progress reported while an update downloads.
#[derive(Clone, Debug, Serialize)]
#[serde(
    tag = "event",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum UpdateProgress {
    Started { content_length: Option<u64> },
    Progress { chunk_length: usize },
    Finished,
}

/// The update found by [`check_update`], kept until a download starts.
#[derive(Default)]
pub struct UpdaterState {
    pending: Mutex<Option<Update>>,
    /// The running download, so it can be cancelled.
    download: Mutex<Option<JoinHandle<()>>>,
    /// A verified package waiting to be installed.
    ready: Mutex<Option<ReadyUpdate>>,
}

struct ReadyUpdate {
    update: Update,
    path: PathBuf,
}

/// What the interface needs to know after a download finishes.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateReady {
    pub version: String,
}

fn reason_of(error: &UpdaterError) -> FailureReason {
    match error {
        UpdaterError::Reqwest(_) | UpdaterError::Network(_) => FailureReason::Unreachable,
        UpdaterError::Serialization(_)
        | UpdaterError::TargetNotFound(_)
        | UpdaterError::TargetsNotFound(_)
        | UpdaterError::Minisign(_)
        | UpdaterError::Base64(_)
        | UpdaterError::SignatureUtf8(_) => FailureReason::Invalid,
        _ => FailureReason::Failed,
    }
}

fn failure(reason: FailureReason, detail: impl Into<String>) -> UpdateFailure {
    UpdateFailure {
        reason,
        detail: detail.into(),
    }
}

const UNKNOWN_STATE: &str = "the updater state is unavailable";

/// Check the configured endpoint for a newer version.
#[tauri::command]
pub async fn check_update(
    app: AppHandle,
    state: State<'_, UpdaterState>,
) -> Result<UpdateCheck, UpdateFailure> {
    let updater = app
        .updater_builder()
        .build()
        .map_err(|error| failure(reason_of(&error), error.to_string()))?;

    let update = match updater.check().await {
        Ok(update) => update,
        Err(UpdaterError::ReleaseNotFound) => {
            if let Ok(mut pending) = state.pending.lock() {
                pending.take();
            }
            if let Ok(mut ready) = state.ready.lock()
                && let Some(old) = ready.take()
            {
                let _ = fs::remove_file(old.path);
            }
            return Ok(UpdateCheck::Unpublished);
        }
        Err(error) => return Err(failure(reason_of(&error), error.to_string())),
    };

    let Some(update) = update else {
        if let Ok(mut pending) = state.pending.lock() {
            pending.take();
        }
        if let Ok(mut ready) = state.ready.lock()
            && let Some(old) = ready.take()
        {
            let _ = fs::remove_file(old.path);
        }
        return Ok(UpdateCheck::Current);
    };

    let version = update.version.clone();
    let notes = update.body.clone().unwrap_or_default();
    let mut size = platform_size(&update.raw_json, &update.target);
    let cached_path = download_path(&app, &version)
        .ok()
        .filter(|path| path.is_file());
    let cached = cached_path.is_some();
    if size.is_none() {
        size = cached_path
            .as_ref()
            .and_then(|path| fs::metadata(path).ok())
            .map(|metadata| metadata.len());
    }

    let (Ok(mut pending), Ok(mut ready)) = (state.pending.lock(), state.ready.lock()) else {
        return Err(failure(FailureReason::Failed, UNKNOWN_STATE));
    };

    // A package for another version was never installed; the manifest has moved on.
    if let Some(old) = ready.take()
        && old.update.version != version
    {
        let _ = fs::remove_file(&old.path);
    }

    match cached_path {
        Some(path) => {
            pending.take();
            *ready = Some(ReadyUpdate { update, path });
        }
        None => {
            *pending = Some(update);
        }
    }

    cleanup_stale_packages(&app, &version);
    Ok(UpdateCheck::Available {
        version,
        notes,
        size,
        cached,
    })
}

fn download_path(app: &AppHandle, version: &str) -> Result<PathBuf, UpdateFailure> {
    let directory = app
        .path()
        .app_cache_dir()
        .map_err(|error| failure(FailureReason::Failed, error.to_string()))?
        .join("updates");
    Ok(directory.join(format!("Nodlith-{version}.pkg")))
}

/// Size announced in the manifest for the current target, if the publisher
/// included it. Older manifests do not.
fn platform_size(manifest: &serde_json::Value, target: &str) -> Option<u64> {
    manifest
        .get("platforms")?
        .get(target)?
        .get("size")?
        .as_u64()
}

/// Remove packages left by earlier versions so the cache holds one download.
fn cleanup_stale_packages(app: &AppHandle, keep_version: &str) {
    let Ok(directory) = app.path().app_cache_dir().map(|dir| dir.join("updates")) else {
        return;
    };
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };
    let keep = format!("Nodlith-{keep_version}.pkg");
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with("Nodlith-") && name.ends_with(".pkg") && name != keep {
            let _ = fs::remove_file(entry.path());
        }
    }
}

/// Download the update found by [`check_update`] and keep it for installation.
///
/// The bytes are written to the cache directory after the plugin verifies the
/// signature, so installation later needs no network access and no re-check.
#[tauri::command]
pub async fn download_update(
    app: AppHandle,
    state: State<'_, UpdaterState>,
    on_event: Channel<UpdateProgress>,
) -> Result<UpdateReady, UpdateFailure> {
    let update = {
        let Ok(mut pending) = state.pending.lock() else {
            return Err(failure(FailureReason::Failed, UNKNOWN_STATE));
        };
        pending.take()
    }
    .ok_or_else(|| {
        failure(
            FailureReason::Failed,
            "no update is waiting to be downloaded",
        )
    })?;

    let version = update.version.clone();
    let path = download_path(&app, &version)?;
    let (sender, mut receiver) = channel(1);

    let progress = on_event.clone();
    let finished = on_event.clone();
    let mut started = false;
    let task_path = path.clone();

    let handle = tauri::async_runtime::spawn(async move {
        let outcome = update
            .download(
                move |chunk_length, content_length| {
                    if !started {
                        started = true;
                        let _ = progress.send(UpdateProgress::Started { content_length });
                    }
                    let _ = progress.send(UpdateProgress::Progress { chunk_length });
                },
                move || {
                    let _ = finished.send(UpdateProgress::Finished);
                },
            )
            .await
            .map_err(|error| failure(reason_of(&error), error.to_string()))
            .and_then(|bytes| {
                if let Some(parent) = task_path.parent() {
                    fs::create_dir_all(parent)
                        .map_err(|error| failure(FailureReason::Failed, error.to_string()))?;
                }
                fs::write(&task_path, &bytes)
                    .map_err(|error| failure(FailureReason::Failed, error.to_string()))?;
                Ok((update, task_path))
            });

        // Dropping the sender on cancellation makes the receiver return None.
        let _ = sender.send(outcome).await;
    });

    if let Ok(mut job) = state.download.lock() {
        *job = Some(handle);
    }

    let outcome = receiver.recv().await;

    if let Ok(mut job) = state.download.lock() {
        job.take();
    }

    match outcome {
        Some(Ok((update, path))) => {
            let Ok(mut ready) = state.ready.lock() else {
                return Err(failure(FailureReason::Failed, UNKNOWN_STATE));
            };
            *ready = Some(ReadyUpdate { update, path });
            Ok(UpdateReady { version })
        }
        Some(Err(error)) => Err(error),
        None => Err(failure(
            FailureReason::Cancelled,
            "the download was cancelled",
        )),
    }
}

/// Install a package downloaded by [`download_update`] and remove it.
#[tauri::command]
pub async fn install_downloaded(state: State<'_, UpdaterState>) -> Result<(), UpdateFailure> {
    let ready = {
        let Ok(mut ready) = state.ready.lock() else {
            return Err(failure(FailureReason::Failed, UNKNOWN_STATE));
        };
        ready.take()
    }
    .ok_or_else(|| {
        failure(
            FailureReason::Failed,
            "no downloaded update is waiting to be installed",
        )
    })?;

    tauri::async_runtime::spawn_blocking(move || {
        let bytes = fs::read(&ready.path)
            .map_err(|error| failure(FailureReason::Failed, error.to_string()))?;
        let outcome = ready
            .update
            .install(&bytes)
            .map_err(|error| failure(reason_of(&error), error.to_string()));
        let _ = fs::remove_file(&ready.path);
        outcome
    })
    .await
    .map_err(|error| failure(FailureReason::Failed, error.to_string()))?
}

/// Cancel a running download or drop a downloaded package.
#[tauri::command]
pub fn cancel_update(state: State<'_, UpdaterState>) -> Result<(), UpdateFailure> {
    let job = {
        let Ok(mut job) = state.download.lock() else {
            return Err(failure(FailureReason::Failed, UNKNOWN_STATE));
        };
        job.take()
    };
    if let Some(job) = job {
        job.abort();
    }

    let ready = {
        let Ok(mut ready) = state.ready.lock() else {
            return Err(failure(FailureReason::Failed, UNKNOWN_STATE));
        };
        ready.take()
    };
    if let Some(ready) = ready {
        let _ = fs::remove_file(ready.path);
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{FailureReason, UpdateCheck, UpdateFailure, UpdateProgress, reason_of};
    use tauri_plugin_updater::Error as UpdaterError;

    fn serialization_error() -> UpdaterError {
        serde_json::from_str::<u8>("not json")
            .expect_err("invalid JSON payload")
            .into()
    }

    #[test]
    fn failures_are_grouped_by_what_the_user_can_do() {
        assert_eq!(
            reason_of(&serialization_error()),
            FailureReason::Invalid,
            "an unusable manifest is not a network problem"
        );
        assert_eq!(
            reason_of(&UpdaterError::UnsupportedOs),
            FailureReason::Failed,
            "an unsupported platform is not a connectivity problem"
        );
    }

    #[test]
    fn check_results_serialize_with_a_status_tag() {
        let available = serde_json::to_value(UpdateCheck::Available {
            version: "0.2.0".to_owned(),
            notes: "Fixes".to_owned(),
            size: Some(2048),
            cached: true,
        })
        .expect("serialize available");
        assert_eq!(available["status"], "available");
        assert_eq!(available["version"], "0.2.0");
        assert_eq!(available["notes"], "Fixes");
        assert_eq!(available["size"], 2048);
        assert_eq!(available["cached"], true);

        let current = serde_json::to_value(UpdateCheck::Current).expect("serialize current");
        assert_eq!(current["status"], "current");

        let unpublished =
            serde_json::to_value(UpdateCheck::Unpublished).expect("serialize unpublished");
        assert_eq!(unpublished["status"], "unpublished");
    }

    #[test]
    fn platform_size_reads_only_known_targets() {
        let manifest = serde_json::json!({
            "platforms": {
                "darwin-aarch64": { "size": 1234 },
                "windows-x86_64": { "signature": "only" }
            }
        });
        assert_eq!(
            super::platform_size(&manifest, "darwin-aarch64"),
            Some(1234)
        );
        assert_eq!(super::platform_size(&manifest, "windows-x86_64"), None);
        assert_eq!(super::platform_size(&manifest, "linux-x86_64"), None);
        assert_eq!(
            super::platform_size(&serde_json::json!({}), "darwin-aarch64"),
            None
        );
    }

    #[test]
    fn update_failure_serializes_in_camel_case() {
        let failure = serde_json::to_value(UpdateFailure {
            reason: FailureReason::Unreachable,
            detail: "timeout".to_owned(),
        })
        .expect("serialize failure");
        assert_eq!(failure["reason"], "unreachable");
        assert_eq!(failure["detail"], "timeout");
    }

    #[test]
    fn a_cancelled_download_is_a_distinct_reason() {
        let failure = serde_json::to_value(super::UpdateFailure {
            reason: super::FailureReason::Cancelled,
            detail: "cancelled".to_owned(),
        })
        .expect("serialize cancellation");
        assert_eq!(failure["reason"], "cancelled");
    }

    #[test]
    fn progress_events_serialize_in_camel_case() {
        let started = serde_json::to_value(UpdateProgress::Started {
            content_length: Some(2048),
        })
        .expect("serialize started");
        assert_eq!(started["event"], "started");
        assert_eq!(started["contentLength"], 2048);

        let progress =
            serde_json::to_value(UpdateProgress::Progress { chunk_length: 512 }).expect("progress");
        assert_eq!(progress["event"], "progress");
        assert_eq!(progress["chunkLength"], 512);

        let finished = serde_json::to_value(UpdateProgress::Finished).expect("serialize finished");
        assert_eq!(finished["event"], "finished");
    }
}
