import { ref, type Ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { api } from "../api";

export interface WindowChromeDeps {
  isTauri: () => boolean;
  dirtyAny: Ref<boolean>;
  openQuit: () => void;
  openAbout: () => void;
  openSettings: () => void;
  flushSettings: () => void;
  saveSession: () => Promise<void>;
  saveRecovery: () => Promise<void>;
  saveSettings: () => Promise<void>;
}

/**
 * Native window behaviour: platform class, minimize/maximize, the close
 * request, the macOS menu events, and the quit flow. Listeners are attached
 * explicitly so the app keeps one `onMounted` order: settings, vault, updater.
 */
export function useWindowChrome(deps: WindowChromeDeps) {
  const recoverySuppressed = ref(false);
  let unlistenClose: (() => void) | null = null;
  let unlistenAbout: (() => void) | null = null;
  let unlistenPreferences: (() => void) | null = null;
  let unlistenQuit: (() => void) | null = null;

  function detectPlatform(): string {
    if (typeof navigator === "undefined") return "unknown";
    const agent = navigator.userAgent;
    if (/mac/i.test(agent)) return "macos";
    if (/win/i.test(agent)) return "windows";
    return "linux";
  }

  // The user agent is already correct in the webview; `attach` confirms it with
  // the backend. Setting it here avoids a frame where macOS shows the custom
  // window buttons before the native traffic lights.
  if (typeof document !== "undefined") {
    document.documentElement.dataset.os = detectPlatform();
  }

  async function attach() {
    if (!deps.isTauri()) return;
    unlistenClose = await getCurrentWindow().onCloseRequested((event) => {
      if (deps.dirtyAny.value) {
        event.preventDefault();
        deps.openQuit();
      }
    });
    unlistenAbout = await listen("menu://about", () => deps.openAbout());
    unlistenPreferences = await listen("menu://settings", () => deps.openSettings());
    unlistenQuit = await listen("menu://quit", () => {
      void requestClose();
    });
    try {
      document.documentElement.dataset.os = await api.platform();
    } catch {
      document.documentElement.dataset.os = detectPlatform();
    }
  }

  function detach() {
    unlistenClose?.();
    unlistenAbout?.();
    unlistenPreferences?.();
    unlistenQuit?.();
    unlistenClose = null;
    unlistenAbout = null;
    unlistenPreferences = null;
    unlistenQuit = null;
  }

  async function windowAction(action: "minimize" | "maximize") {
    if (!deps.isTauri()) return;
    const win = getCurrentWindow();
    if (action === "minimize") await win.minimize();
    if (action === "maximize") await win.toggleMaximize();
  }

  async function requestClose() {
    if (deps.dirtyAny.value) {
      deps.openQuit();
      return;
    }
    await quitApplication();
  }

  async function quitApplication() {
    if (!deps.isTauri()) return;
    deps.flushSettings();
    await deps.saveSession();
    if (!recoverySuppressed.value) await deps.saveRecovery();
    await deps.saveSettings();
    await invoke("quit_app");
  }

  function discardAndQuit() {
    recoverySuppressed.value = true;
    void api.clearRecovery().catch(() => {});
    void quitApplication();
  }

  return {
    recoverySuppressed,
    attach,
    detach,
    windowAction,
    requestClose,
    quitApplication,
    discardAndQuit,
  };
}
