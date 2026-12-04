import { ref, type Ref } from "vue";
import { api } from "../api";
import type { NoteMeta } from "../types";
import type { Workspace } from "../workspace";

export interface TabsDeps {
  workspace: Workspace;
  modal: Ref<unknown>;
  pendingClose: Ref<NoteMeta | null>;
  dirtyPaths: Ref<string[]>;
  saveAllBuffers: () => Promise<boolean>;
}

/**
 * Tab strip interaction: pointer drag to reorder tabs and the close-all flow
 * that clears every buffer once the user decides what to do with unsaved edits.
 */
export function useTabs(deps: TabsDeps) {
  const { tabs, active, content, savedContent, modifiedMillis, truncated, readOnly, conflict, backlinks, unresolved, buffers } =
    deps.workspace;

  const draggedTabPath = ref<string | null>(null);
  const tabDropTarget = ref<string | null>(null);
  const tabCandidate = ref<{ path: string; x: number; y: number } | null>(null);
  let suppressTabClick = false;
  let suppressTabTimer: number | undefined;

  function onTabsPointerDown(event: PointerEvent) {
    if (event.button !== 0 || event.pointerType === "touch") return;
    const target = event.target as Element | null;
    if (target?.closest(".tab-close") || target?.closest(".tab-close-all")) return;
    const path = target?.closest(".tab")?.getAttribute("data-tab-path");
    if (!path) return;

    tabCandidate.value = { path, x: event.clientX, y: event.clientY };
    window.addEventListener("pointermove", onTabPointerMove, { passive: false });
    window.addEventListener("pointerup", onTabPointerUp);
    window.addEventListener("pointercancel", onTabPointerCancel);
  }

  function onTabPointerMove(event: PointerEvent) {
    const start = tabCandidate.value;
    if (!start) return;

    if (!draggedTabPath.value) {
      if (Math.hypot(event.clientX - start.x, event.clientY - start.y) < 6) return;
      draggedTabPath.value = start.path;
      document.body.classList.add("pointer-dragging");
      window.getSelection()?.removeAllRanges();
    }

    event.preventDefault();
    const element = document.elementFromPoint(event.clientX, event.clientY);
    const path = element?.closest(".tab")?.getAttribute("data-tab-path");
    tabDropTarget.value =
      path && path !== draggedTabPath.value ? path : null;
  }

  function onTabPointerUp() {
    const source = draggedTabPath.value;
    const target = tabDropTarget.value;
    endTabDrag();
    if (!source) return;

    suppressTabClick = true;
    window.clearTimeout(suppressTabTimer);
    suppressTabTimer = window.setTimeout(() => {
      suppressTabClick = false;
    }, 350);

    if (target) reorderTabs(source, target);
  }

  function onTabPointerCancel() {
    endTabDrag();
  }

  function endTabDrag() {
    tabCandidate.value = null;
    draggedTabPath.value = null;
    tabDropTarget.value = null;
    document.body.classList.remove("pointer-dragging");
    window.removeEventListener("pointermove", onTabPointerMove);
    window.removeEventListener("pointerup", onTabPointerUp);
    window.removeEventListener("pointercancel", onTabPointerCancel);
  }

  function reorderTabs(source: string, target: string) {
    if (source === target) return;
    const sourceIndex = tabs.value.findIndex((tab) => tab.path === source);
    if (sourceIndex === -1) return;
    const [moved] = tabs.value.splice(sourceIndex, 1);
    const targetIndex = tabs.value.findIndex((tab) => tab.path === target);
    if (targetIndex === -1) {
      tabs.value.push(moved);
    } else {
      tabs.value.splice(targetIndex, 0, moved);
    }
  }

  function onTabsClickCapture(event: MouseEvent) {
    if (!suppressTabClick) return;
    event.preventDefault();
    event.stopPropagation();
  }

  function closeAllNow() {
    void api.clearRecovery().catch(() => {});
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
    deps.pendingClose.value = null;
    deps.modal.value = null;
  }

  function requestCloseAll() {
    if (tabs.value.length === 0) return;
    if (deps.dirtyPaths.value.length > 0) {
      deps.modal.value = "close-all";
      return;
    }
    closeAllNow();
  }

  async function saveAllAndCloseAll() {
    if (await deps.saveAllBuffers()) {
      closeAllNow();
    }
  }

  return {
    draggedTabPath,
    tabDropTarget,
    onTabsPointerDown,
    onTabsClickCapture,
    reorderTabs,
    closeAllNow,
    requestCloseAll,
    saveAllAndCloseAll,
  };
}
