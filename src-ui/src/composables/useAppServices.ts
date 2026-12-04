import type { Ref } from "vue";
import type { MessageKey } from "../lib/i18n";
import type {
  AppView,
  Language,
  NoteMeta,
  Theme,
  ToastTone,
  UpdateMode,
  ViewMode,
} from "../types";
import type { Workspace } from "../workspace";
import { useAppCommands } from "./useAppCommands";
import { useAppLifecycle } from "./useAppLifecycle";
import { useEditor } from "./useEditor";
import { useExplorer } from "./useExplorer";
import { useNotes } from "./useNotes";
import { usePanelResize } from "./usePanelResize";
import { useQuickOpen } from "./useQuickOpen";
import { useRecovery } from "./useRecovery";
import { useSession } from "./useSession";
import { useSettings } from "./useSettings";
import { useShortcuts } from "./useShortcuts";
import { useTabs } from "./useTabs";
import { useUpdater } from "./useUpdater";
import { useVault } from "./useVault";
import { useViews } from "./useViews";
import { useWindowChrome } from "./useWindowChrome";

export interface AppServicesDeps {
  workspace: Workspace;
  view: Ref<AppView>;
  lastMode: Ref<ViewMode>;
  modal: Ref<unknown>;
  pendingClose: Ref<NoteMeta | null>;
  language: Ref<Language>;
  theme: Ref<Theme>;
  latinFontId: Ref<string>;
  arabicFontId: Ref<string>;
  sidebarOpen: Ref<boolean>;
  sidebarWidth: Ref<number>;
  inspectorOpen: Ref<boolean>;
  inspectorWidth: Ref<number>;
  dir: Ref<"rtl" | "ltr">;
  search: Ref<string>;
  dirty: Ref<boolean>;
  dirtyPaths: Ref<string[]>;
  dirtyAny: Ref<boolean>;
  previewBody: Ref<HTMLElement | null>;
  appVersion: Ref<string>;
  updaterSupported: Ref<boolean>;
  updateMode: Ref<UpdateMode>;
  autosaveSeconds: Ref<number>;
  updatePrompted: Ref<boolean>;
  lastUpdateCheck: Ref<number | null>;
  whatsNew: Ref<{ version: string; notes: string } | null>;
  dataBusy: Ref<boolean>;
  editorRef: Ref<{
    wrapSelection: (marker: string) => void;
    insertLink: () => void;
  } | null>;
  t: (key: MessageKey) => string;
  tFormat: (key: MessageKey, values: Record<string, string | number>) => string;
  errorMessage: (error: unknown) => string;
  notify: (message: string, tone?: ToastTone) => void;
  disposeToasts: () => void;
  attachAppearance: () => void;
  detachAppearance: () => void;
  isTauri: () => boolean;
}

/**
 * Wires the focused composables together in their required order. App.vue owns
 * the state and the templates; this is the composition root that passes one
 * explicit dependency to each unit and returns the bindings the shell renders.
 */
export function useAppServices(deps: AppServicesDeps) {
  const {
    workspace,
    view,
    lastMode,
    modal,
    pendingClose,
    language,
    theme,
    latinFontId,
    arabicFontId,
    sidebarOpen,
    sidebarWidth,
    inspectorOpen,
    inspectorWidth,
    search,
    dirtyPaths,
    dirtyAny,
    previewBody,
    appVersion,
    updaterSupported,
    updateMode,
    autosaveSeconds,
    updatePrompted,
    lastUpdateCheck,
    whatsNew,
    dataBusy,
    editorRef,
    t,
    tFormat,
    errorMessage,
    notify,
    disposeToasts,
    attachAppearance,
    detachAppearance,
    isTauri,
  } = deps;
  const { vault, notes, expanded, active, tabs, mode, noteModes, canRedo } =
    workspace;

  // Declared before the units that call them back; each callback runs only
  // after setup, so the forward references resolve by then.
  let editor!: ReturnType<typeof useEditor>;
  let notesApi!: ReturnType<typeof useNotes>;
  let recovery!: ReturnType<typeof useRecovery>;
  let vaultApi!: ReturnType<typeof useVault>;

  const explorer = useExplorer({
    workspace,
    view,
    modal,
    dirtyAny,
    notify,
    t,
    tFormat,
    errorMessage,
    openNote: (note) => editor.openNote(note),
    saveAllBuffers: () => notesApi.saveAllBuffers(),
    loadTrash: () => views.loadTrash(),
  });

  editor = useEditor({
    workspace,
    lastMode,
    view,
    previewBody,
    isTauri,
    notify,
    t,
    tFormat,
    errorMessage,
    absoluteVaultPath: explorer.absoluteVaultPath,
    save: (force = false) => notesApi.save(force),
  });

  notesApi = useNotes({
    workspace,
    pendingClose,
    modal,
    dirtyPaths,
    notify,
    t,
    errorMessage,
    scheduleRecoverySave: () => recovery.scheduleRecoverySave(),
    openNote: editor.openNote,
  });

  recovery = useRecovery({
    workspace,
    autosaveSeconds,
    externalConflicts: editor.externalConflicts,
    autosaveBlocked: editor.autosaveBlocked,
    modal,
    isTauri,
    notify,
    t,
    tFormat,
    saveBuffer: notesApi.saveBuffer,
    openNote: editor.openNote,
  });

  const tabsApi = useTabs({
    workspace,
    modal,
    pendingClose,
    dirtyPaths,
    saveAllBuffers: notesApi.saveAllBuffers,
  });

  const session = useSession({
    isTauri,
    vault,
    notes,
    tabs,
    active,
    expanded,
    mode,
    lastMode,
    noteModes,
    openNote: editor.openNote,
  });

  const settings = useSettings({
    isTauri,
    notify,
    errorMessage,
    state: {
      theme,
      language,
      latinFontId,
      arabicFontId,
      sidebarOpen,
      sidebarWidth,
      inspectorOpen,
      inspectorWidth,
      lastMode,
      vault,
      updateMode,
      autosaveSeconds,
      updatePrompted,
      lastUpdateCheck,
    },
  });

  const updater = useUpdater({
    language,
    appVersion,
    updaterSupported,
    updateMode,
    updatePrompted,
    lastUpdateCheck,
    isTauri,
    notify,
    settingsChanged: settings.scheduleSettingsSave,
    saveAll: notesApi.saveAllBuffers,
    saveSession: session.saveSessionNow,
    saveRecovery: recovery.saveRecoveryNow,
    saveSettings: settings.saveSettingsNow,
    openUpdateDialog: () => {
      modal.value = "update-available";
    },
    openUpdatesWelcome: () => {
      modal.value = "updates-welcome";
    },
    openWhatsNew: (entry) => {
      whatsNew.value = entry;
      modal.value = "whats-new";
    },
    closeModal: () => {
      modal.value = null;
    },
  });

  const chrome = useWindowChrome({
    isTauri,
    dirtyAny,
    openQuit: () => {
      modal.value = "quit";
    },
    openAbout: () => {
      modal.value = "about";
    },
    openSettings: () => {
      view.value = "settings";
    },
    flushSettings: settings.flushSettingsTimer,
    saveSession: session.saveSessionNow,
    saveRecovery: recovery.saveRecoveryNow,
    saveSettings: settings.saveSettingsNow,
  });

  const panel = usePanelResize({
    sidebarWidth,
    inspectorWidth,
    dir: deps.dir,
  });

  const views = useViews({
    language,
    search,
    notes,
    vault,
    expanded,
    canRedo,
    view,
    modal,
    notify,
    errorMessage,
    openNote: editor.openNote,
    refreshVault: explorer.refreshVault,
    vaultRelative: explorer.vaultRelative,
  });

  const quick = useQuickOpen({
    search,
    searchResults: views.searchResults,
    searchLoading: views.searchLoading,
    runSearch: views.runSearch,
    openNote: editor.openNote,
  });

  const shortcuts = useShortcuts({
    editor: editorRef,
    active,
    view,
    sidebarOpen,
    inspectorOpen,
    explorerMenu: explorer.explorerMenu,
    quickOpen: quick.quickOpen,
    modal,
    pendingClose,
    save: notesApi.save,
    undo: explorer.undoLast,
    redo: explorer.redoLast,
    closeTab: notesApi.closeTab,
    pickVault: () => vaultApi.pickVault(),
    openNewNote: explorer.openNewNote,
    toggleMode: editor.toggleMode,
    openQuickOpen: quick.openQuickOpen,
    closeQuickOpen: quick.closeQuickOpen,
    closeExplorerMenu: explorer.closeExplorerMenu,
  });

  vaultApi = useVault({
    workspace,
    view,
    modal,
    search,
    pendingClose,
    recoveryPrompt: recovery.recoveryPrompt,
    recoverySuppressed: chrome.recoverySuppressed,
    graph: views.graph,
    selectedGraphNode: views.selectedGraphNode,
    searchResults: views.searchResults,
    tagGroups: views.tagGroups,
    trashEntries: views.trashEntries,
    pendingPurge: views.pendingPurge,
    newNoteError: explorer.newNoteError,
    dirtyPaths,
    externalConflicts: editor.externalConflicts,
    missingTabs: editor.missingTabs,
    isTauri,
    notify,
    t,
    errorMessage,
    restoreSession: session.restoreSession,
    saveSessionNow: session.saveSessionNow,
    openNote: editor.openNote,
    refreshVault: explorer.refreshVault,
    reloadTabFromDisk: editor.reloadTabFromDisk,
    checkRecovery: recovery.checkRecovery,
    restartAutosave: recovery.restartAutosave,
    stopAutosave: recovery.stopAutosave,
    resetRecoveryCheck: recovery.resetRecoveryCheck,
    resetAutosaveNotice: recovery.resetAutosaveNotice,
    saveAllBuffers: notesApi.saveAllBuffers,
  });

  const commands = useAppCommands({
    workspace,
    dataBusy,
    modal,
    graph: views.graph,
    selectedGraphNode: views.selectedGraphNode,
    tagGroups: views.tagGroups,
    searchResults: views.searchResults,
    trashEntries: views.trashEntries,
    notify,
    t,
    tFormat,
    errorMessage,
    applySettings: settings.applySettings,
    releaseMediaUrls: editor.releaseMediaUrls,
    refreshVault: explorer.refreshVault,
    saveAllBuffers: notesApi.saveAllBuffers,
    quitApplication: chrome.quitApplication,
  });

  useAppLifecycle({
    attachAppearance,
    detachAppearance,
    onKeydown: shortcuts.onKeydown,
    closeExplorerMenu: explorer.closeExplorerMenu,
    startWatching: vaultApi.startWatching,
    stopWatching: vaultApi.stopWatching,
    attachWindowChrome: chrome.attach,
    detachWindowChrome: chrome.detach,
    loadSettings: settings.loadSettings,
    loadVault: vaultApi.loadVault,
    initUpdater: updater.initUpdater,
    disposeRecovery: recovery.disposeRecovery,
    cancelSessionSave: session.cancelSessionSave,
    saveSessionNow: session.saveSessionNow,
    cancelAutoCheck: updater.cancelAutoCheck,
    disposeSettings: settings.dispose,
    disposeToasts,
    releaseMediaUrls: editor.releaseMediaUrls,
    lastMode,
    vault,
    dirtyAny,
    refreshing: explorer.refreshing,
    isTauri,
    refreshVault: explorer.refreshVault,
  });

  return {
    ...explorer,
    ...editor,
    ...notesApi,
    ...recovery,
    ...tabsApi,
    ...session,
    ...settings,
    ...updater,
    ...chrome,
    ...panel,
    ...views,
    ...quick,
    ...shortcuts,
    ...vaultApi,
    ...commands,
  };
}
