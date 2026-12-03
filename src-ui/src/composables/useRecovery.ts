import { ref, watch, type Ref } from "vue";
import { api } from "../api";
import type { MessageKey } from "../lib/i18n";
import type {
  AppError,
  NoteMeta,
  Recovery,
  RecoveryEntry,
  ToastTone,
} from "../types";
import type { Workspace } from "../workspace";

export interface RecoveryDeps {
  workspace: Workspace;
  autosaveSeconds: Ref<number>;
  externalConflicts: Ref<Set<string>>;
  autosaveBlocked: Set<string>;
  modal: Ref<unknown>;
  isTauri: () => boolean;
  notify: (message: string, tone?: ToastTone) => void;
  t: (key: MessageKey) => string;
  tFormat: (key: MessageKey, values: Record<string, string | number>) => string;
  saveBuffer: (path: string) => Promise<boolean>;
  openNote: (note: NoteMeta) => Promise<void>;
}

/**
 * Crash recovery and the autosave loop. Both are best effort: failures never
 * interrupt editing, and the timers are owned here so closing a vault can stop
 * them without touching the note buffers.
 */
export function useRecovery(deps: RecoveryDeps) {
  const {
    vault,
    notes,
    active,
    content,
    buffers,
    tabs,
  } = deps.workspace;

  const recoveryPrompt = ref<Recovery | null>(null);
  let autosaveTimer: number | undefined;
  let recoveryTimer: number | undefined;
  let recoveryChecked = false;
  let autosaveNotified = false;

  function dirtyRecoveryEntries(): RecoveryEntry[] {
    const entries: RecoveryEntry[] = [];
    for (const path of Object.keys(buffers)) {
      const buffer = buffers[path];
      if (buffer.content === buffer.saved || buffer.readOnly) continue;
      const note =
        tabs.value.find((tab) => tab.path === path) ??
        notes.value.find((item) => item.path === path);
      if (!note) continue;
      entries.push({
        path: note.relative,
        content: buffer.content,
        modifiedMillis: buffer.modifiedMillis,
      });
      if (entries.length >= 32) break;
    }
    return entries;
  }

  async function saveRecoveryNow() {
    if (!deps.isTauri() || !vault.value || recoveryPrompt.value) return;
    const entries = dirtyRecoveryEntries();
    try {
      if (entries.length === 0) {
        await api.clearRecovery();
      } else {
        await api.writeRecovery({
          version: 1,
          savedAt: Math.floor(Date.now() / 1000),
          entries,
        });
      }
    } catch {
      // Recovery is best effort; never interrupt editing for it.
    }
  }

  function scheduleRecoverySave() {
    if (!deps.isTauri() || !vault.value || !recoveryChecked) return;
    if (recoveryTimer) window.clearTimeout(recoveryTimer);
    recoveryTimer = window.setTimeout(() => {
      recoveryTimer = undefined;
      void saveRecoveryNow();
    }, 1500);
  }

  function markTab(set: Set<string>, path: string, present: boolean): Set<string> {
    if (present === set.has(path)) return set;
    const next = new Set(set);
    if (present) next.add(path);
    else next.delete(path);
    return next;
  }

  async function autosaveDirtyBuffers() {
    if (!vault.value) return;
    for (const path of Object.keys(buffers)) {
      const buffer = buffers[path];
      if (
        buffer.content === buffer.saved ||
        buffer.readOnly ||
        deps.autosaveBlocked.has(path)
      ) {
        continue;
      }
      try {
        await deps.saveBuffer(path);
        deps.autosaveBlocked.delete(path);
      } catch (error) {
        deps.autosaveBlocked.add(path);
        const err = error as AppError;
        if (err?.kind === "writeConflict") {
          deps.externalConflicts.value = markTab(
            deps.externalConflicts.value,
            path,
            true,
          );
        }
        if (!autosaveNotified) {
          autosaveNotified = true;
          deps.notify(deps.t("autosaveConflict"), "warning");
        }
      }
    }
    await saveRecoveryNow();
  }

  function stopAutosave() {
    if (autosaveTimer) {
      window.clearInterval(autosaveTimer);
      autosaveTimer = undefined;
    }
  }

  function restartAutosave() {
    stopAutosave();
    if (!deps.isTauri() || !vault.value || deps.autosaveSeconds.value <= 0) {
      return;
    }
    autosaveTimer = window.setInterval(() => {
      void autosaveDirtyBuffers();
    }, deps.autosaveSeconds.value * 1000);
  }

  function resetRecoveryCheck() {
    recoveryChecked = false;
  }

  function resetAutosaveNotice() {
    autosaveNotified = false;
  }

  /** Offer unsaved edits from the previous session, if any still differ. */
  async function checkRecovery() {
    recoveryChecked = false;
    let recovery: Recovery | null = null;
    try {
      recovery = await api.readRecovery();
    } catch {
      recoveryChecked = true;
      return;
    }

    const differing: RecoveryEntry[] = [];
    for (const entry of recovery?.entries ?? []) {
      const note = notes.value.find((item) => item.relative === entry.path);
      if (!note) continue;
      try {
        const disk = await api.readNote(note.path);
        if (disk.content !== entry.content) differing.push(entry);
      } catch {
        // The note vanished; its recovery entry is not useful.
      }
    }

    if (differing.length === 0) {
      if (recovery) {
        try {
          await api.clearRecovery();
        } catch {
          // ignore
        }
      }
      recoveryChecked = true;
      return;
    }

    recoveryPrompt.value = { ...recovery!, entries: differing };
    deps.modal.value = "recovery";
    recoveryChecked = true;
  }

  async function restoreRecovery() {
    const recovery = recoveryPrompt.value;
    deps.modal.value = null;
    recoveryPrompt.value = null;
    if (!recovery) return;

    for (const entry of recovery.entries) {
      const note = notes.value.find((item) => item.relative === entry.path);
      if (!note) continue;
      await deps.openNote(note);
      const buffer = buffers[note.path];
      if (!buffer) continue;
      buffer.content = entry.content;
      if (active.value?.path === note.path) content.value = entry.content;
    }

    deps.notify(
      deps.tFormat("recoveryRestored", { count: recovery.entries.length }),
      "success",
    );
    scheduleRecoverySave();
  }

  async function discardRecovery() {
    deps.modal.value = null;
    recoveryPrompt.value = null;
    try {
      await api.clearRecovery();
    } catch {
      // ignore
    }
    deps.notify(deps.t("recoveryDiscarded"), "warning");
  }

  watch(content, () => scheduleRecoverySave());
  watch(deps.autosaveSeconds, () => restartAutosave());

  function disposeRecovery() {
    if (recoveryTimer) {
      window.clearTimeout(recoveryTimer);
      recoveryTimer = undefined;
    }
    stopAutosave();
  }

  return {
    recoveryPrompt,
    saveRecoveryNow,
    scheduleRecoverySave,
    stopAutosave,
    restartAutosave,
    resetRecoveryCheck,
    resetAutosaveNotice,
    checkRecovery,
    restoreRecovery,
    discardRecovery,
    disposeRecovery,
  };
}
