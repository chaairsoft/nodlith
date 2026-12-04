import type { Ref } from "vue";
import type { AppView, NoteMeta, SearchMode } from "../types";

export interface ShortcutDeps {
  editor: Ref<{
    wrapSelection: (marker: string) => void;
    insertLink: () => void;
  } | null>;
  active: Ref<NoteMeta | null>;
  view: Ref<AppView>;
  sidebarOpen: Ref<boolean>;
  inspectorOpen: Ref<boolean>;
  explorerMenu: Ref<unknown>;
  quickOpen: Ref<boolean>;
  modal: Ref<unknown>;
  pendingClose: Ref<NoteMeta | null>;
  save: () => Promise<boolean>;
  undo: () => Promise<boolean>;
  redo: () => Promise<boolean>;
  closeTab: (note: NoteMeta) => void;
  pickVault: () => void;
  openNewNote: () => void;
  toggleMode: () => void;
  openQuickOpen: (mode?: SearchMode) => void;
  closeQuickOpen: () => void;
  closeExplorerMenu: () => void;
}

/** Global keyboard shortcuts, including the editor-only formatting keys. */
export function useShortcuts(deps: ShortcutDeps) {
  function editorHasFocus(): boolean {
    const element = document.activeElement;
    return (
      element instanceof HTMLElement && element.closest(".cm-editor") !== null
    );
  }

  function onKeydown(event: KeyboardEvent) {
    const mod = event.ctrlKey || event.metaKey;
    const key = event.key.toLowerCase();

    // Inside the editor these keys format text; outside they keep their app
    // shortcuts (Ctrl/Cmd+B sidebar, Ctrl/Cmd+K quick open).
    if (mod && !event.shiftKey && !event.altKey && editorHasFocus()) {
      if (key === "b") {
        event.preventDefault();
        deps.editor.value?.wrapSelection("**");
        return;
      }
      if (key === "i") {
        event.preventDefault();
        deps.editor.value?.wrapSelection("*");
        return;
      }
      if (key === "k") {
        event.preventDefault();
        deps.editor.value?.insertLink();
        return;
      }
    }

    if (mod && key === ",") {
      event.preventDefault();
      deps.view.value = "settings";
    } else if (mod && key === "w") {
      event.preventDefault();
      if (deps.active.value) deps.closeTab(deps.active.value);
    } else if (mod && key === "k") {
      event.preventDefault();
      deps.openQuickOpen();
    } else if (mod && key === "p") {
      event.preventDefault();
      deps.openQuickOpen();
    } else if (mod && key === "o") {
      event.preventDefault();
      deps.pickVault();
    } else if (mod && key === "n") {
      event.preventDefault();
      deps.openNewNote();
    } else if (mod && key === "b") {
      event.preventDefault();
      deps.sidebarOpen.value = !deps.sidebarOpen.value;
    } else if (mod && event.shiftKey && key === "f") {
      event.preventDefault();
      deps.openQuickOpen("content");
    } else if (mod && event.shiftKey && key === "i") {
      event.preventDefault();
      deps.inspectorOpen.value = !deps.inspectorOpen.value;
    } else if (mod && !event.shiftKey && key === "z" && !editorHasFocus()) {
      // Inside the editor, leave undo and redo to the editor.
      event.preventDefault();
      void deps.undo();
    } else if (mod && event.shiftKey && key === "z" && !editorHasFocus()) {
      event.preventDefault();
      void deps.redo();
    } else if (mod && key === "s") {
      event.preventDefault();
      void deps.save();
    } else if (mod && key === "e" && deps.active.value) {
      event.preventDefault();
      deps.toggleMode();
    } else if (event.key === "Escape") {
      if (deps.explorerMenu.value) {
        deps.closeExplorerMenu();
        return;
      }
      if (deps.quickOpen.value) {
        deps.closeQuickOpen();
        return;
      }
      deps.modal.value = null;
      deps.pendingClose.value = null;
    }
  }

  return { onKeydown };
}
