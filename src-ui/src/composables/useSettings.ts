import { ref, watch, type Ref } from "vue";
import { api } from "../api";
import type {
  Language,
  ToastTone,
  UiSettings,
  UpdateMode,
  ViewMode,
  VaultSummary,
} from "../types";

const SETTINGS_VERSION = 4;

export interface SettingsRefs {
  theme: Ref<string>;
  language: Ref<Language>;
  latinFontId: Ref<string>;
  arabicFontId: Ref<string>;
  sidebarOpen: Ref<boolean>;
  sidebarWidth: Ref<number>;
  inspectorOpen: Ref<boolean>;
  inspectorWidth: Ref<number>;
  lastMode: Ref<ViewMode>;
  vault: Ref<VaultSummary | null>;
  updateMode: Ref<UpdateMode>;
  autosaveSeconds: Ref<number>;
  updatePrompted: Ref<boolean>;
  lastUpdateCheck: Ref<number | null>;
}

export interface SettingsDeps {
  isTauri: () => boolean;
  notify: (message: string, tone: ToastTone) => void;
  errorMessage: (error: unknown) => string;
  state: SettingsRefs;
}

/**
 * Persistence for the settings file. The refs stay with their owners because
 * the explorer, editor, and updater read them directly; this composable only
 * serializes, loads, and debounces them.
 */
export function useSettings(deps: SettingsDeps) {
  const settingsLoaded = ref(false);
  let settingsTimer: number | undefined;

  function currentSettings(): UiSettings {
    const state = deps.state;
    return {
      version: SETTINGS_VERSION,
      theme: state.theme.value as UiSettings["theme"],
      language: state.language.value,
      fontLatin: state.latinFontId.value,
      fontArabic: state.arabicFontId.value,
      sidebarOpen: state.sidebarOpen.value,
      sidebarWidth: state.sidebarWidth.value,
      inspectorOpen: state.inspectorOpen.value,
      inspectorWidth: state.inspectorWidth.value,
      viewMode: state.lastMode.value,
      lastVault: state.vault.value?.root ?? null,
      updateMode: state.updateMode.value,
      autosaveSeconds: state.autosaveSeconds.value,
      updatePrompted: state.updatePrompted.value,
      lastUpdateCheck: state.lastUpdateCheck.value,
    };
  }

  function applySettings(settings: UiSettings) {
    const state = deps.state;
    state.theme.value = settings.theme;
    state.language.value = settings.language;
    state.latinFontId.value = settings.fontLatin;
    state.arabicFontId.value = settings.fontArabic;
    state.sidebarOpen.value = settings.sidebarOpen;
    state.sidebarWidth.value = settings.sidebarWidth;
    state.inspectorOpen.value = settings.inspectorOpen;
    state.inspectorWidth.value = settings.inspectorWidth;
    state.lastMode.value = settings.viewMode === "preview" ? "preview" : "edit";
    state.updateMode.value = settings.updateMode;
    state.autosaveSeconds.value = settings.autosaveSeconds ?? 0;
    state.updatePrompted.value = settings.updatePrompted;
    state.lastUpdateCheck.value = settings.lastUpdateCheck;
  }

  async function saveSettingsNow() {
    if (!deps.isTauri()) return;
    try {
      await api.writeSettings(currentSettings());
    } catch (error) {
      deps.notify(deps.errorMessage(error), "error");
    }
  }

  function scheduleSettingsSave() {
    if (!settingsLoaded.value || !deps.isTauri()) return;
    if (settingsTimer) window.clearTimeout(settingsTimer);
    settingsTimer = window.setTimeout(() => {
      settingsTimer = undefined;
      void saveSettingsNow();
    }, 400);
  }

  function flushSettingsTimer() {
    if (settingsTimer) {
      window.clearTimeout(settingsTimer);
      settingsTimer = undefined;
    }
  }

  async function loadSettings() {
    if (!deps.isTauri()) {
      settingsLoaded.value = true;
      return;
    }
    try {
      const stored = await api.readSettings();
      if (stored) {
        applySettings(stored);
      } else {
        // First Tauri launch: write the values restored from localStorage so
        // the Rust-side file becomes the source of truth from now on.
        await saveSettingsNow();
      }
    } catch (error) {
      deps.notify(deps.errorMessage(error), "error");
    } finally {
      settingsLoaded.value = true;
    }
  }

  function setAutosaveSeconds(seconds: number) {
    deps.state.autosaveSeconds.value = Math.max(
      0,
      Math.min(3600, Math.round(seconds)),
    );
    scheduleSettingsSave();
  }

  function dispose() {
    flushSettingsTimer();
    void saveSettingsNow();
  }

  const state = deps.state;
  watch(
    [
      state.theme,
      state.language,
      state.latinFontId,
      state.arabicFontId,
      state.sidebarOpen,
      state.inspectorOpen,
      state.sidebarWidth,
      state.inspectorWidth,
      state.lastMode,
      state.vault,
      state.updateMode,
      state.updatePrompted,
      state.lastUpdateCheck,
    ],
    () => scheduleSettingsSave(),
  );

  return {
    applySettings,
    saveSettingsNow,
    scheduleSettingsSave,
    setAutosaveSeconds,
    loadSettings,
    flushSettingsTimer,
    dispose,
  };
}
