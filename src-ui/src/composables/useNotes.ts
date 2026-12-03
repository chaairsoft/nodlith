import type { Ref } from "vue";
import { api } from "../api";
import type { AppError, NoteMeta } from "../types";
import type { MessageKey } from "../lib/i18n";
import type { Workspace } from "../workspace";

export interface NotesDeps {
  workspace: Workspace;
  pendingClose: Ref<NoteMeta | null>;
  modal: Ref<unknown>;
  dirtyPaths: Ref<string[]>;
  notify: (message: string, tone?: "info" | "success" | "warning" | "error") => void;
  t: (key: MessageKey) => string;
  errorMessage: (error: unknown) => string;
  scheduleRecoverySave: () => void;
  openNote: (note: NoteMeta) => Promise<void>;
}

/** Saving, conflict handling, and closing a tab. */
export function useNotes(deps: NotesDeps) {
  const {
    buffers,
    tabs,
    active,
    content,
    savedContent,
    modifiedMillis,
    readOnly,
    conflict,
    vault,
  } = deps.workspace;

  async function saveBuffer(path: string, force = false): Promise<boolean> {
    const buffer = buffers[path];
    if (!buffer || buffer.readOnly) return false;

    const saved = await api.saveNote(
      path,
      buffer.content,
      buffer.modifiedMillis,
      force,
    );
    buffer.saved = buffer.content;
    buffer.modifiedMillis = saved.modifiedMillis;

    if (active.value?.path === path) {
      savedContent.value = buffer.saved;
      modifiedMillis.value = buffer.modifiedMillis;
      conflict.value = false;
    }
    if (vault.value) {
      const note = vault.value.notes.find((item) => item.path === path);
      if (note) note.bytes = saved.bytes;
    }
    return true;
  }

  function closeTabNow(note: NoteMeta) {
    delete buffers[note.path];
    tabs.value = tabs.value.filter((tab) => tab.path !== note.path);
    if (active.value?.path === note.path) {
      active.value = null;
      content.value = "";
      savedContent.value = "";
      const next = tabs.value[tabs.value.length - 1];
      if (next) void deps.openNote(next);
    }
  }

  async function save(force = false): Promise<boolean> {
    if (!active.value || readOnly.value) return false;
    try {
      await saveBuffer(active.value.path, force);
      deps.notify(deps.t("saved"), "success");
      if (deps.pendingClose.value?.path === active.value.path) {
        const note = deps.pendingClose.value;
        deps.pendingClose.value = null;
        deps.modal.value = null;
        closeTabNow(note);
      }
      deps.scheduleRecoverySave();
      return true;
    } catch (error) {
      const err = error as AppError;
      if (err?.kind === "writeConflict") {
        conflict.value = true;
      }
      deps.notify(deps.errorMessage(error), "error");
      return false;
    }
  }

  async function saveAllBuffers(): Promise<boolean> {
    for (const path of deps.dirtyPaths.value) {
      const buffer = buffers[path];
      if (!buffer) continue;
      try {
        const saved = await api.saveNote(
          path,
          buffer.content,
          buffer.modifiedMillis,
          false,
        );
        buffer.saved = buffer.content;
        buffer.modifiedMillis = saved.modifiedMillis;
      } catch (error) {
        deps.notify(deps.errorMessage(error), "error");
        return false;
      }
    }
    return true;
  }

  function closeTab(note: NoteMeta) {
    const buffer = buffers[note.path];
    if (buffer && buffer.content !== buffer.saved) {
      deps.pendingClose.value = note;
      deps.modal.value = "unsaved";
      return;
    }
    closeTabNow(note);
  }

  async function savePendingClose() {
    const note = deps.pendingClose.value;
    const buffer = note ? buffers[note.path] : null;
    if (!note || !buffer) return;
    try {
      const saved = await api.saveNote(
        note.path,
        buffer.content,
        buffer.modifiedMillis,
        false,
      );
      buffer.saved = buffer.content;
      buffer.modifiedMillis = saved.modifiedMillis;
      closeTabNow(note);
      deps.pendingClose.value = null;
      deps.modal.value = null;
    } catch (error) {
      deps.notify(deps.errorMessage(error), "error");
    }
  }

  function discardAndClose() {
    if (deps.pendingClose.value) {
      closeTabNow(deps.pendingClose.value);
      deps.pendingClose.value = null;
    }
    deps.modal.value = null;
  }

  return {
    saveBuffer,
    save,
    saveAllBuffers,
    closeTab,
    closeTabNow,
    savePendingClose,
    discardAndClose,
  };
}
