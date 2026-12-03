import { computed, ref, type Ref } from "vue";
import { Channel } from "@tauri-apps/api/core";
import { getVersion } from "@tauri-apps/api/app";
import { relaunch } from "@tauri-apps/plugin-process";
import { api } from "../api";
import { formatBytes } from "../lib/format";
import { translate, translateFormat, type MessageKey } from "../lib/i18n";
import { updateFailure, updateIssueKey } from "../lib/update";
import type {
  Language,
  ToastTone,
  UpdateFailureReason,
  UpdateMode,
  UpdateProgress,
  UpdateStatus,
} from "../types";

export interface PendingUpdate {
  version: string;
  notes: string;
  size: number | null;
  cached: boolean;
}

export interface UpdaterDeps {
  language: Ref<Language>;
  appVersion: Ref<string>;
  updaterSupported: Ref<boolean>;
  updateMode: Ref<UpdateMode>;
  updatePrompted: Ref<boolean>;
  lastUpdateCheck: Ref<number | null>;
  isTauri: () => boolean;
  notify: (message: string, tone: ToastTone) => void;
  settingsChanged: () => void;
  saveAll: () => Promise<boolean>;
  saveSession: () => Promise<void>;
  saveRecovery: () => Promise<void>;
  saveSettings: () => Promise<void>;
  openUpdateDialog: () => void;
  openUpdatesWelcome: () => void;
  openWhatsNew: (entry: { version: string; notes: string }) => void;
  closeModal: () => void;
}

/**
 * Update checking, downloading, and installation.
 *
 * The composable owns the transient update state; the settings it persists
 * (`updateMode`, `updatePrompted`, `lastUpdateCheck`) and the version are
 * passed in because the settings snapshot in `App.vue` also reads them.
 */
export function useUpdater(deps: UpdaterDeps) {
  const updateChecking = ref(false);
  const updateStatus = ref<UpdateStatus>("idle");
  const updateIssue = ref<UpdateFailureReason | null>(null);
  const updateDetail = ref("");
  const pendingUpdateInfo = ref<PendingUpdate | null>(null);
  const updateBackground = ref(false);
  const updateProgress = ref(0);
  const updateDownloadedBytes = ref(0);
  const updateTotalBytes = ref(0);
  const updateBannerDismissed = ref(false);
  let autoCheckTimer: number | undefined;

  const t = (key: MessageKey) => translate(deps.language.value, key);
  const tFormat = (key: MessageKey, values: Record<string, string | number>) =>
    translateFormat(deps.language.value, key, values);

  function cancelAutoCheck() {
    if (autoCheckTimer !== undefined) {
      window.clearTimeout(autoCheckTimer);
      autoCheckTimer = undefined;
    }
  }

  function scheduleAutoCheck(delay = 10_000) {
    cancelAutoCheck();
    if (deps.updateMode.value !== "auto" || !deps.updaterSupported.value) return;
    const day = 24 * 60 * 60 * 1000;
    if (
      deps.lastUpdateCheck.value &&
      Date.now() - deps.lastUpdateCheck.value < day
    ) {
      return;
    }
    autoCheckTimer = window.setTimeout(() => {
      autoCheckTimer = undefined;
      void checkForUpdates(false);
    }, delay);
  }

  /** Show the release notes once after an update, then forget them. */
  function revealWhatsNew() {
    const raw = localStorage.getItem("nodlith.whatsNew");
    if (!raw) return;
    localStorage.removeItem("nodlith.whatsNew");
    try {
      const data = JSON.parse(raw) as { version?: unknown; notes?: unknown };
      if (
        typeof data.version === "string" &&
        data.version === deps.appVersion.value &&
        typeof data.notes === "string" &&
        data.notes.trim()
      ) {
        deps.openWhatsNew({ version: data.version, notes: data.notes });
      }
    } catch {
      // A stale or corrupted marker is not worth a message.
    }
  }

  async function initUpdater() {
    if (!deps.isTauri()) return;
    try {
      deps.appVersion.value = await getVersion();
    } catch {
      // Keep the compiled-in fallback.
    }
    revealWhatsNew();
    try {
      deps.updaterSupported.value = await api.updaterReady();
    } catch {
      deps.updaterSupported.value = false;
    }
    if (import.meta.env.DEV) {
      deps.updaterSupported.value = false;
      updateStatus.value = "disabled";
      return;
    }
    if (!deps.updaterSupported.value) {
      updateStatus.value = "disabled";
      return;
    }
    if (!deps.updatePrompted.value) {
      deps.openUpdatesWelcome();
      return;
    }
    if (deps.updateMode.value === "auto") scheduleAutoCheck();
  }

  function setUpdateMode(mode: UpdateMode) {
    deps.updateMode.value = mode;
    deps.updatePrompted.value = true;
    deps.settingsChanged();
    if (mode === "auto") scheduleAutoCheck(2000);
    else cancelAutoCheck();
  }

  function enableUpdateChecks() {
    setUpdateMode("auto");
    deps.closeModal();
  }

  function declineUpdateChecks() {
    setUpdateMode("off");
    deps.closeModal();
  }

  async function checkForUpdates(manual = false, showDialog = true) {
    if (
      updateStatus.value === "downloading" ||
      updateStatus.value === "ready" ||
      updateStatus.value === "installing"
    ) {
      return;
    }
    if (!deps.updaterSupported.value) {
      if (manual) deps.notify(t("updatesUnavailable"), "warning");
      return;
    }
    if (updateChecking.value) return;
    updateChecking.value = true;
    updateStatus.value = "checking";
    try {
      const result = await api.checkUpdate();
      deps.lastUpdateCheck.value = Date.now();
      deps.settingsChanged();
      updateIssue.value = null;
      updateDetail.value = "";
      if (result.status === "unpublished") {
        // Only prereleases are published, so `releases/latest` has no manifest.
        updateStatus.value = "unpublished";
        if (manual) deps.notify(t("updatesUnpublished"), "warning");
        return;
      }
      if (result.status === "current") {
        updateStatus.value = "current";
        pendingUpdateInfo.value = null;
        updateTotalBytes.value = 0;
        updateDownloadedBytes.value = 0;
        if (manual) deps.notify(t("upToDate"), "success");
        return;
      }
      pendingUpdateInfo.value = {
        version: result.version,
        notes: result.notes,
        size: result.size,
        cached: result.cached,
      };
      if (result.cached) {
        updateStatus.value = "ready";
        updateTotalBytes.value = result.size ?? 0;
        updateDownloadedBytes.value = result.size ?? 0;
        updateBannerDismissed.value = false;
      } else {
        updateStatus.value = "available";
      }
      if (showDialog) deps.openUpdateDialog();
    } catch (error) {
      const failed = updateFailure(error);
      updateIssue.value = failed.reason;
      updateDetail.value = failed.detail;
      updateStatus.value = "error";
      if (manual) deps.notify(t(updateIssueKey(failed.reason)), "error");
    } finally {
      updateChecking.value = false;
    }
  }

  const updateBadge = computed(() => {
    if (updateStatus.value === "downloading") {
      return tFormat("updateBadgeDownloading", { percent: updateProgress.value });
    }
    if (updateStatus.value === "ready") return t("updateReadyBadge");
    return "";
  });

  const updateSizeLabel = computed(() => {
    const bytes =
      updateTotalBytes.value ||
      updateDownloadedBytes.value ||
      pendingUpdateInfo.value?.size ||
      0;
    return bytes > 0 ? formatBytes(bytes) : "";
  });

  const updateDownloadLabel = computed(() => {
    if (updateDownloadedBytes.value === 0) return t("preparingDownload");
    const downloaded = formatBytes(updateDownloadedBytes.value);
    if (updateTotalBytes.value > 0) {
      return tFormat("downloadingUpdateBytes", {
        downloaded,
        total: formatBytes(updateTotalBytes.value),
        percent: updateProgress.value,
      });
    }
    return tFormat("downloadingUpdateUnknown", { downloaded });
  });

  function openUpdateDialog() {
    if (
      updateStatus.value === "available" ||
      updateStatus.value === "downloading" ||
      updateStatus.value === "ready"
    ) {
      deps.openUpdateDialog();
    }
  }

  function continueUpdateInBackground() {
    updateBackground.value = true;
    deps.closeModal();
  }

  /** Download the update and keep the verified package for installation. */
  async function startUpdateDownload() {
    if (!pendingUpdateInfo.value || updateStatus.value === "downloading") return;
    if (!(await deps.saveAll())) return;

    updateBackground.value = false;
    updateStatus.value = "downloading";
    updateProgress.value = 0;
    updateDownloadedBytes.value = 0;
    updateTotalBytes.value = 0;
    updateBannerDismissed.value = false;

    let downloaded = 0;
    let total = 0;
    const channel = new Channel<UpdateProgress>();
    channel.onmessage = (event) => {
      if (event.event === "started") {
        downloaded = 0;
        total = event.contentLength ?? 0;
        updateProgress.value = 0;
        updateDownloadedBytes.value = 0;
        updateTotalBytes.value = total;
      } else if (event.event === "progress") {
        downloaded += event.chunkLength;
        updateDownloadedBytes.value = downloaded;
        if (total > 0) {
          updateProgress.value = Math.min(
            99,
            Math.round((downloaded / total) * 100),
          );
        }
      } else {
        updateProgress.value = 100;
        if (total > 0) updateDownloadedBytes.value = total;
      }
    };

    try {
      await api.downloadUpdate(channel);
      updateStatus.value = "ready";
      updateBannerDismissed.value = false;
      if (!updateBackground.value) {
        deps.openUpdateDialog();
      }
    } catch (error) {
      const failed = updateFailure(error);
      if (failed.reason === "cancelled") {
        updateStatus.value = "idle";
        pendingUpdateInfo.value = null;
        updateBackground.value = false;
        updateDownloadedBytes.value = 0;
        updateTotalBytes.value = 0;
        deps.notify(t("updateCancelled"), "warning");
        void checkForUpdates(false, false);
        return;
      }
      updateIssue.value = failed.reason;
      updateDetail.value = failed.detail;
      updateStatus.value = "error";
      deps.notify(t("updatesDownloadFailed"), "error");
    }
  }

  async function cancelDownload() {
    try {
      await api.cancelUpdate();
    } catch {
      // The download command reports the cancellation; nothing else to do.
    }
  }

  async function installDownloadedUpdate() {
    // An update relaunches the app, so it must not carry unsaved work away.
    if (!(await deps.saveAll())) return;
    await deps.saveSession();
    await deps.saveRecovery();
    await deps.saveSettings();
    if (pendingUpdateInfo.value) {
      localStorage.setItem(
        "nodlith.whatsNew",
        JSON.stringify({
          version: pendingUpdateInfo.value.version,
          notes: pendingUpdateInfo.value.notes,
        }),
      );
    }
    updateStatus.value = "installing";
    try {
      await api.installDownloaded();
      await relaunch();
    } catch (error) {
      const failed = updateFailure(error);
      updateIssue.value = failed.reason;
      updateDetail.value = failed.detail;
      updateStatus.value = "error";
      deps.notify(t("updatesDownloadFailed"), "error");
    }
  }

  return {
    updateChecking,
    updateStatus,
    updateIssue,
    updateDetail,
    pendingUpdateInfo,
    updateProgress,
    updateDownloadedBytes,
    updateTotalBytes,
    updateBannerDismissed,
    updateBadge,
    updateSizeLabel,
    updateDownloadLabel,
    initUpdater,
    cancelAutoCheck,
    setUpdateMode,
    enableUpdateChecks,
    declineUpdateChecks,
    checkForUpdates,
    openUpdateDialog,
    continueUpdateInBackground,
    startUpdateDownload,
    cancelDownload,
    installDownloadedUpdate,
  };
}
