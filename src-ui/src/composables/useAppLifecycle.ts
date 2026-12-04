import { onBeforeUnmount, onMounted, watch, type Ref } from "vue";
import { contentQueryReady } from "../lib/search";
import type { SearchHit, SearchMode, ViewMode, VaultSummary } from "../types";

export interface AppLifecycleDeps {
  attachAppearance: () => void;
  detachAppearance: () => void;
  onKeydown: (event: KeyboardEvent) => void;
  closeExplorerMenu: () => void;
  startWatching: () => Promise<void>;
  stopWatching: () => void;
  attachWindowChrome: () => Promise<void>;
  detachWindowChrome: () => void;
  loadSettings: () => Promise<void>;
  loadVault: () => Promise<void>;
  initUpdater: () => Promise<void>;
  disposeRecovery: () => void;
  cancelSessionSave: () => void;
  saveSessionNow: () => Promise<void>;
  cancelAutoCheck: () => void;
  disposeSettings: () => void;
  disposeToasts: () => void;
  releaseMediaUrls: () => void;
  search: Ref<string>;
  paletteMode: Ref<SearchMode>;
  searchResults: Ref<SearchHit[]>;
  searchLoading: Ref<boolean>;
  runSearch: () => Promise<void>;
  lastMode: Ref<ViewMode>;
  vault: Ref<VaultSummary | null>;
  dirtyAny: Ref<boolean>;
  refreshing: Ref<boolean>;
  isTauri: () => boolean;
  refreshVault: () => Promise<void>;
}

/**
 * The single mount sequence and the global listeners around it. The order is
 * deliberate: settings, then vault, then updater, so each step can read what
 * the previous one restored.
 */
export function useAppLifecycle(deps: AppLifecycleDeps) {
  let searchTimer: number | undefined;
  let windowBlurred = false;

  function onWindowBlur() {
    windowBlurred = true;
  }

  function onWindowFocus() {
    if (!windowBlurred) return;
    windowBlurred = false;
    if (
      !deps.vault.value ||
      !deps.isTauri() ||
      deps.dirtyAny.value ||
      deps.refreshing.value
    ) {
      return;
    }
    void deps.refreshVault();
  }

  watch(deps.lastMode, (value) => {
    localStorage.setItem("nodlith.viewMode", value);
  });

  onMounted(async () => {
    deps.attachAppearance();
    window.addEventListener("keydown", deps.onKeydown);
    window.addEventListener("scroll", deps.closeExplorerMenu, true);
    window.addEventListener("resize", deps.closeExplorerMenu);
    window.addEventListener("blur", onWindowBlur);
    window.addEventListener("focus", onWindowFocus);
    await deps.startWatching();
    await deps.attachWindowChrome();
    await deps.loadSettings();
    await deps.loadVault();
    await deps.initUpdater();
  });

  onBeforeUnmount(() => {
    deps.detachAppearance();
    window.removeEventListener("keydown", deps.onKeydown);
    window.removeEventListener("scroll", deps.closeExplorerMenu, true);
    window.removeEventListener("resize", deps.closeExplorerMenu);
    window.removeEventListener("blur", onWindowBlur);
    window.removeEventListener("focus", onWindowFocus);
    deps.stopWatching();
    deps.detachWindowChrome();
    deps.disposeRecovery();
    deps.cancelSessionSave();
    void deps.saveSessionNow();
    deps.cancelAutoCheck();
    if (searchTimer) window.clearTimeout(searchTimer);
    deps.disposeSettings();
    deps.disposeToasts();
    deps.releaseMediaUrls();
  });

  watch([deps.search, deps.paletteMode], () => {
    if (searchTimer) window.clearTimeout(searchTimer);
    if (deps.paletteMode.value !== "content") return;
    if (!contentQueryReady(deps.search.value)) {
      deps.searchResults.value = [];
      deps.searchLoading.value = false;
      return;
    }
    searchTimer = window.setTimeout(() => void deps.runSearch(), 180);
  });
}
