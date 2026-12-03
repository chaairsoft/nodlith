import { ref, watch, type Ref } from "vue";
import { api } from "../api";
import { restorableFolders, restorableTabs } from "../lib/session";
import type { NoteMeta, Session, ViewMode, VaultSummary } from "../types";

export interface SessionDeps {
  isTauri: () => boolean;
  vault: Ref<VaultSummary | null>;
  notes: Ref<NoteMeta[]>;
  tabs: Ref<NoteMeta[]>;
  active: Ref<NoteMeta | null>;
  expanded: Ref<Set<string>>;
  mode: Ref<ViewMode>;
  lastMode: Ref<ViewMode>;
  noteModes: Record<string, ViewMode>;
  openNote: (note: NoteMeta) => Promise<void>;
}

/**
 * Persist and restore the open tabs, active note, per-tab mode, and expanded
 * folders for the current vault. Saves are debounced; a lost save is silent
 * because it must never interrupt editing.
 */
export function useSession(deps: SessionDeps) {
  const sessionRestoring = ref(false);
  let sessionTimer: number | undefined;

  function currentSession(): Session {
    const modes: Record<string, ViewMode> = {};
    for (const tab of deps.tabs.value) {
      modes[tab.relative] =
        deps.noteModes[tab.path] ??
        (tab.path === deps.active.value?.path
          ? deps.mode.value
          : deps.lastMode.value);
    }

    return {
      version: 1,
      tabs: deps.tabs.value.map((tab) => tab.relative),
      active: deps.active.value?.relative ?? null,
      modes,
      expanded: [...deps.expanded.value],
    };
  }

  async function saveSessionNow() {
    if (!deps.isTauri() || !deps.vault.value) return;
    try {
      await api.writeSession(currentSession());
    } catch {
      // A lost session is not worth interrupting the user.
    }
  }

  function scheduleSessionSave() {
    if (!deps.isTauri() || !deps.vault.value || sessionRestoring.value) return;
    if (sessionTimer) window.clearTimeout(sessionTimer);
    sessionTimer = window.setTimeout(() => {
      sessionTimer = undefined;
      void saveSessionNow();
    }, 600);
  }

  /**
   * Restore the tabs, active note, per-tab mode, and expanded folders saved for
   * this vault. Returns false when there is nothing to restore.
   */
  async function restoreSession(): Promise<boolean> {
    if (!deps.isTauri()) return false;

    let session: Session | null = null;
    try {
      session = await api.readSession();
    } catch {
      return false;
    }
    if (!session) return false;

    const notesToOpen = restorableTabs(session, deps.notes.value);
    if (notesToOpen.length === 0) return false;

    sessionRestoring.value = true;
    try {
      const folders = restorableFolders(session, deps.vault.value?.folders ?? []);
      if (folders.length > 0) deps.expanded.value = new Set(folders);

      for (const note of notesToOpen) {
        const restoredMode = session.modes[note.relative];
        if (restoredMode) deps.noteModes[note.path] = restoredMode;
      }
      for (const note of notesToOpen) {
        await deps.openNote(note);
      }
      const activeNote = notesToOpen.find((note) => note.relative === session.active);
      if (activeNote) await deps.openNote(activeNote);
    } finally {
      sessionRestoring.value = false;
    }

    return true;
  }

  function cancelSessionSave() {
    if (sessionTimer) {
      window.clearTimeout(sessionTimer);
      sessionTimer = undefined;
    }
  }

  watch(
    [deps.tabs, deps.active, deps.expanded, deps.mode],
    () => scheduleSessionSave(),
    { deep: true },
  );

  return { saveSessionNow, scheduleSessionSave, restoreSession, cancelSessionSave };
}
