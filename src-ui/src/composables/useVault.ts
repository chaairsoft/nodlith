import { ref, type Ref } from "vue";
import { listen } from "@tauri-apps/api/event";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { api } from "../api";
import { buildTree, rootDirectories } from "../lib/tree";
import { externalTabAction } from "../lib/watch";
import type { MessageKey } from "../lib/i18n";
import type {
  AppView,
  GraphData,
  NoteMeta,
  Recovery,
  SearchHit,
  TagGroup,
  ToastTone,
  TrashEntry,
  VaultChange,
} from "../types";
import type { Workspace } from "../workspace";

export interface VaultDeps {
  workspace: Workspace;
  view: Ref<AppView>;
  modal: Ref<unknown>;
  search: Ref<string>;
  pendingClose: Ref<NoteMeta | null>;
  recoveryPrompt: Ref<Recovery | null>;
  recoverySuppressed: Ref<boolean>;
  graph: Ref<GraphData>;
  selectedGraphNode: Ref<string | null>;
  searchResults: Ref<SearchHit[]>;
  tagGroups: Ref<TagGroup[]>;
  trashEntries: Ref<TrashEntry[]>;
  pendingPurge: Ref<TrashEntry | null>;
  newNoteError: Ref<string>;
  dirtyPaths: Ref<string[]>;
  externalConflicts: Ref<Set<string>>;
  missingTabs: Ref<Set<string>>;
  isTauri: () => boolean;
  notify: (message: string, tone?: ToastTone) => void;
  t: (key: MessageKey) => string;
  errorMessage: (error: unknown) => string;
  restoreSession: () => Promise<boolean>;
  saveSessionNow: () => Promise<void>;
  openNote: (note: NoteMeta) => Promise<void>;
  refreshVault: (keepMissing?: boolean) => Promise<void>;
  reloadTabFromDisk: (tab: NoteMeta) => Promise<void>;
  checkRecovery: () => Promise<void>;
  restartAutosave: () => void;
  stopAutosave: () => void;
  resetRecoveryCheck: () => void;
  resetAutosaveNotice: () => void;
  saveAllBuffers: () => Promise<boolean>;
}

/**
 * Loading and closing a vault, switching vaults, and the file watcher. Closing
 * resets every domain the shell owns so no state from the old vault leaks into
 * the empty state.
 */
export function useVault(deps: VaultDeps) {
  const {
    vault,
    notes,
    expanded,
    active,
    tabs,
    content,
    savedContent,
    modifiedMillis,
    truncated,
    readOnly,
    conflict,
    backlinks,
    unresolved,
    canUndo,
    canRedo,
    buffers,
  } = deps.workspace;

  const loading = ref(false);
  const vaultError = ref("");
  let vaultRefreshTimer: number | undefined;
  let unlistenVault: (() => void) | null = null;

  async function loadVault(path?: string) {
    if (!deps.isTauri()) {
      // The UI also runs in a plain browser for design work; there is no vault
      // backend there, so show the empty state instead of an invoke error.
      loading.value = false;
      return;
    }
    loading.value = true;
    vaultError.value = "";
    try {
      const root = path ?? (await api.defaultVault());
      if (!root) {
        loading.value = false;
        return;
      }
      const summary = await api.openVault(root);
      vault.value = summary;
      notes.value = summary.notes;
      canUndo.value = false;
      canRedo.value = false;
      expanded.value = new Set(
        rootDirectories(buildTree(summary.notes, summary.folders)),
      );
      if (summary.warnings.length) {
        deps.notify(`${deps.t("warnings")}: ${summary.warnings[0]}`, "warning");
      }
      if (tabs.value.length === 0 && !active.value) {
        const restored = await deps.restoreSession();
        if (!restored && summary.notes.length > 0) {
          await deps.openNote(summary.notes[0]);
        }
      }
      deps.recoverySuppressed.value = false;
      deps.resetAutosaveNotice();
      await deps.checkRecovery();
      deps.restartAutosave();
    } catch (error) {
      vaultError.value = deps.errorMessage(error);
      deps.notify(vaultError.value, "error");
    } finally {
      loading.value = false;
    }
  }

  async function pickVault() {
    try {
      const selected = await openDialog({ directory: true, multiple: false });
      if (typeof selected === "string") {
        await deps.saveSessionNow();
        deps.externalConflicts.value = new Set();
        deps.missingTabs.value = new Set();
        tabs.value = [];
        active.value = null;
        for (const path of Object.keys(buffers)) delete buffers[path];
        backlinks.value = [];
        unresolved.value = [];
        await loadVault(selected);
      }
    } catch (error) {
      deps.notify(deps.errorMessage(error), "error");
    }
  }

  async function closeVaultNow() {
    await deps.saveSessionNow();
    deps.stopAutosave();
    deps.resetRecoveryCheck();
    deps.recoveryPrompt.value = null;
    void api.clearRecovery().catch(() => {});
    try {
      if (deps.isTauri()) await api.closeVault();
    } catch (error) {
      deps.notify(deps.errorMessage(error), "error");
    }

    for (const path of Object.keys(buffers)) delete buffers[path];
    tabs.value = [];
    active.value = null;
    content.value = "";
    savedContent.value = "";
    modifiedMillis.value = null;
    truncated.value = false;
    readOnly.value = false;
    conflict.value = false;
    backlinks.value = [];
    unresolved.value = [];
    vault.value = null;
    notes.value = [];
    expanded.value = new Set();
    canUndo.value = false;
    canRedo.value = false;
    deps.graph.value = { nodes: [], edges: [] };
    deps.selectedGraphNode.value = null;
    deps.search.value = "";
    deps.searchResults.value = [];
    deps.tagGroups.value = [];
    deps.newNoteError.value = "";
    vaultError.value = "";
    loading.value = false;
    deps.pendingClose.value = null;
    deps.pendingPurge.value = null;
    deps.trashEntries.value = [];
    deps.modal.value = null;
    deps.view.value = "notes";
  }

  function requestCloseVault() {
    if (!vault.value) return;
    if (deps.dirtyPaths.value.length > 0) {
      deps.modal.value = "close-vault";
      return;
    }
    void closeVaultNow();
  }

  async function saveAllAndCloseVault() {
    if (await deps.saveAllBuffers()) {
      await closeVaultNow();
    }
  }

  function markTab(set: Set<string>, path: string, present: boolean): Set<string> {
    if (present === set.has(path)) return set;
    const next = new Set(set);
    if (present) next.add(path);
    else next.delete(path);
    return next;
  }

  function scheduleVaultRefresh() {
    if (vaultRefreshTimer) window.clearTimeout(vaultRefreshTimer);
    vaultRefreshTimer = window.setTimeout(() => {
      vaultRefreshTimer = undefined;
      void deps.refreshVault(true);
    }, 500);
  }

  /** React to a change made outside the app. */
  async function onVaultChanged(change: VaultChange) {
    // Modified notes we already know about do not need a full rescan; only new or
    // removed paths change the tree. This keeps saving cheap.
    const known = new Set(notes.value.map((note) => note.relative));
    if (
      change.kind !== "modified" ||
      change.paths.some((path) => !known.has(path))
    ) {
      scheduleVaultRefresh();
    }

    for (const relative of change.paths) {
      const tab = tabs.value.find((item) => item.relative === relative);
      if (!tab) continue;
      const buffer = buffers[tab.path];
      if (!buffer) continue;

      const dirty = buffer.content !== buffer.saved;
      const action = externalTabAction(change.kind, dirty);

      if (action === "missing") {
        deps.missingTabs.value = markTab(
          deps.missingTabs.value,
          tab.path,
          true,
        );
        continue;
      }

      deps.missingTabs.value = markTab(deps.missingTabs.value, tab.path, false);
      if (action === "conflict") {
        deps.externalConflicts.value = markTab(
          deps.externalConflicts.value,
          tab.path,
          true,
        );
        continue;
      }

      deps.externalConflicts.value = markTab(
        deps.externalConflicts.value,
        tab.path,
        false,
      );
      await deps.reloadTabFromDisk(tab);
    }
  }

  async function startWatching() {
    if (!deps.isTauri()) return;
    unlistenVault = await listen<VaultChange>("vault:changed", (event) => {
      void onVaultChanged(event.payload);
    });
  }

  function stopWatching() {
    unlistenVault?.();
    unlistenVault = null;
    if (vaultRefreshTimer) {
      window.clearTimeout(vaultRefreshTimer);
      vaultRefreshTimer = undefined;
    }
  }

  return {
    loading,
    vaultError,
    loadVault,
    pickVault,
    closeVaultNow,
    requestCloseVault,
    saveAllAndCloseVault,
    startWatching,
    stopWatching,
  };
}
