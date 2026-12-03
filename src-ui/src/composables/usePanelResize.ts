import type { Ref } from "vue";

export interface PanelResizeDeps {
  sidebarWidth: Ref<number>;
  inspectorWidth: Ref<number>;
  dir: Ref<string>;
}

/** Drag-to-resize for the sidebar and inspector, persisted in localStorage. */
export function usePanelResize(deps: PanelResizeDeps) {
  function beginResize(kind: "sidebar" | "inspector", event: PointerEvent) {
    event.preventDefault();
    const startX = event.clientX;
    const startWidth =
      kind === "sidebar" ? deps.sidebarWidth.value : deps.inspectorWidth.value;
    const sign =
      kind === "sidebar"
        ? deps.dir.value === "rtl"
          ? -1
          : 1
        : deps.dir.value === "rtl"
          ? 1
          : -1;
    const move = (moveEvent: PointerEvent) => {
      const width = startWidth + (moveEvent.clientX - startX) * sign;
      if (kind === "sidebar") {
        deps.sidebarWidth.value = Math.min(380, Math.max(200, width));
      } else {
        deps.inspectorWidth.value = Math.min(420, Math.max(220, width));
      }
    };
    const end = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", end);
      localStorage.setItem("nodlith.sidebarWidth", String(deps.sidebarWidth.value));
      localStorage.setItem(
        "nodlith.inspectorWidth",
        String(deps.inspectorWidth.value),
      );
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", end, { once: true });
  }

  return { beginResize };
}
