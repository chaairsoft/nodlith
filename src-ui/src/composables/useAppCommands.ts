import type { Ref } from "vue";
import { open as openDialog, save as saveDialog } from "@tauri-apps/plugin-dialog";
import { api } from "../api";
import { copyText } from "../lib/clipboard";
import type { MessageKey } from "../lib/i18n";
import type {
  GraphData,
  NoteMeta,
  SearchHit,
  TagGroup,
  ToastTone,
  TrashEntry,
  UiSettings,
} from "../types";
import type { Workspace } from "../workspace";

export interface AppCommandsDeps {
  workspace: Workspace;
  dataBusy: Ref<boolean>;
  modal: Ref<unknown>;
  graph: Ref<GraphData>;
  selectedGraphNode: Ref<string | null>;
  tagGroups: Ref<TagGroup[]>;
  searchResults: Ref<SearchHit[]>;
  trashEntries: Ref<TrashEntry[]>;
  notify: (message: string, tone?: ToastTone) => void;
  t: (key: MessageKey) => string;
  tFormat: (key: MessageKey, values: Record<string, string | number>) => string;
  errorMessage: (error: unknown) => string;
  applySettings: (settings: UiSettings) => void;
  releaseMediaUrls: () => void;
  refreshVault: () => Promise<void>;
  saveAllBuffers: () => Promise<boolean>;
  quitApplication: () => Promise<void>;
}

/** Maintenance commands: vault archives, cache reset, and settings reset. */
export function useAppCommands(deps: AppCommandsDeps) {
  const { vault, active, backlinks, unresolved } = deps.workspace;

  async function exportVaultArchive() {
    if (!vault.value || deps.dataBusy.value) return;
    const stamp = new Date().toISOString().slice(0, 10);
    const destination = await saveDialog({
      defaultPath: `${vault.value.name}-${stamp}.zip`,
      filters: [{ name: "ZIP", extensions: ["zip"] }],
    });
    if (typeof destination !== "string") return;

    deps.dataBusy.value = true;
    try {
      const summary = await api.exportVault(destination);
      deps.notify(
        deps.tFormat("exportDone", { count: summary.files }),
        "success",
      );
    } catch (error) {
      deps.notify(deps.errorMessage(error), "error");
    } finally {
      deps.dataBusy.value = false;
    }
  }

  async function importVaultArchive() {
    if (deps.dataBusy.value) return;
    const archive = await openDialog({
      multiple: false,
      filters: [{ name: "ZIP", extensions: ["zip"] }],
    });
    if (typeof archive !== "string") return;

    const destination = await openDialog({ directory: true, multiple: false });
    if (typeof destination !== "string") return;

    deps.dataBusy.value = true;
    try {
      const summary = await api.importVault(archive, destination);
      deps.notify(
        deps.tFormat("importDone", {
          count: summary.files,
          path: summary.destination,
        }),
        "success",
      );
    } catch (error) {
      deps.notify(deps.errorMessage(error), "error");
    } finally {
      deps.dataBusy.value = false;
    }
  }

  /**
   * Copy the version, platform, webview, vault path, and log tail. The backend
   * builds the report so note content never reaches this string.
   */
  async function copyDiagnostics() {
    if (deps.dataBusy.value) return;
    deps.dataBusy.value = true;
    try {
      const text = await api.diagnostics();
      const copied = await copyText(text);
      deps.notify(
        copied ? deps.t("diagnosticsCopied") : deps.t("copyFailed"),
        copied ? "success" : "error",
      );
    } catch (error) {
      deps.notify(deps.errorMessage(error), "error");
    } finally {
      deps.dataBusy.value = false;
    }
  }

  async function resetSettings() {
    try {
      const defaults = await api.resetSettings();
      deps.applySettings(defaults);
      localStorage.setItem(
        "nodlith.sidebarWidth",
        String(defaults.sidebarWidth),
      );
      localStorage.setItem(
        "nodlith.inspectorWidth",
        String(defaults.inspectorWidth),
      );
      localStorage.setItem(
        "nodlith.sidebarOpen",
        String(defaults.sidebarOpen),
      );
      localStorage.setItem(
        "nodlith.inspectorOpen",
        String(defaults.inspectorOpen),
      );
      deps.modal.value = null;
      deps.notify(deps.t("settingsReset"), "success");
    } catch (error) {
      deps.notify(deps.errorMessage(error), "error");
    }
  }

  /**
   * Drop in-memory caches and rebuild the index from disk. Unsaved edits live
   * in their buffers, so this never touches note content.
   */
  async function clearCache() {
    deps.releaseMediaUrls();
    deps.selectedGraphNode.value = null;
    deps.graph.value = { nodes: [], edges: [] };
    deps.tagGroups.value = [];
    deps.searchResults.value = [];
    deps.trashEntries.value = [];
    backlinks.value = [];
    unresolved.value = [];
    await deps.refreshVault();
    const note: NoteMeta | null = active.value;
    if (note) {
      try {
        backlinks.value = await api.backlinks(note.path);
        unresolved.value = await api.unresolvedLinks(note.path);
      } catch {
        // Keep the empty lists; the notice below is enough.
      }
    }
    deps.notify(deps.t("cacheCleared"), "success");
  }

  async function saveAllAndQuit() {
    if (await deps.saveAllBuffers()) {
      await deps.quitApplication();
    }
  }

  return {
    exportVaultArchive,
    importVaultArchive,
    copyDiagnostics,
    resetSettings,
    clearCache,
    saveAllAndQuit,
  };
}
