<script setup lang="ts">
import { ref } from "vue";
import MarkdownEditor from "./components/editor/MarkdownEditor.vue";
import AppTitlebar from "./components/layout/AppTitlebar.vue";
import AppToolbar from "./components/layout/AppToolbar.vue";
import AppBody from "./components/layout/AppBody.vue";
import ExplorerContextMenu from "./components/explorer/ExplorerContextMenu.vue";
import DialogHost from "./components/dialogs/DialogHost.vue";
import type { DialogName } from "./components/dialogs/types";
import QuickOpenPalette from "./components/overlays/QuickOpenPalette.vue";
import ToastStack from "./components/overlays/ToastStack.vue";
import { useUpdater } from "./composables/useUpdater";
import { useToasts } from "./composables/useToasts";
import { useSession } from "./composables/useSession";
import { useWindowChrome } from "./composables/useWindowChrome";
import { usePanelResize } from "./composables/usePanelResize";
import { useShortcuts } from "./composables/useShortcuts";
import { useViews } from "./composables/useViews";
import { useSettings } from "./composables/useSettings";
import { useNotes } from "./composables/useNotes";
import { useEditor } from "./composables/useEditor";
import { useExplorer } from "./composables/useExplorer";
import { useVault } from "./composables/useVault";
import { useQuickOpen } from "./composables/useQuickOpen";
import { useAppearance } from "./composables/useAppearance";
import { useTabs } from "./composables/useTabs";
import { useWorkspaceState } from "./composables/useWorkspaceState";
import { useRecovery } from "./composables/useRecovery";
import { useAppCommands } from "./composables/useAppCommands";
import { useAppLifecycle } from "./composables/useAppLifecycle";
import type {
  AppError,
  NoteMeta,
  AppView,
  UpdateMode,
  ViewMode,
} from "./types";

type View = AppView;
type Modal = DialogName;


const {
  language,
  theme,
  effectiveTheme,
  dir,
  t,
  tFormat,
  latinFontOptions,
  arabicFontOptions,
  latinFontId,
  arabicFontId,
  latinStack,
  arabicStack,
  sidebarOpen,
  inspectorOpen,
  sidebarWidth,
  inspectorWidth,
  toggleLanguage,
  toggleTheme,
  attachAppearance,
  detachAppearance,
} = useAppearance();

const view = ref<View>("notes");
const lastMode = ref<ViewMode>(
  localStorage.getItem("nodlith.viewMode") === "preview" ? "preview" : "edit",
);
const {
  workspace,
  search,
  dirty,
  dirtyPaths,
  dirtyAny,
  tree,
  activeLines,
  activeBytes,
  quickResults,
  noteFontFamily,
} = useWorkspaceState(latinStack, arabicStack);
const {
  vault,
  notes,
  expanded,
  active,
  tabs,
  mode,
  backlinks,
  unresolved,
  noteModes,
} = workspace;
const editorRef = ref<InstanceType<typeof MarkdownEditor> | null>(null);
const previewBody = ref<HTMLElement | null>(null);

function setEditorRef(value: unknown) {
  editorRef.value = value as InstanceType<typeof MarkdownEditor> | null;
}

function setPreviewBody(value: unknown) {
  previewBody.value = value as HTMLElement | null;
}
const {
  toasts,
  notify: setNotice,
  dismiss: dismissToast,
  dispose: disposeToasts,
} = useToasts();


const modal = ref<Modal>(null);
const pendingClose = ref<NoteMeta | null>(null);

const appVersion = ref("0.4.0");
const updaterSupported = ref(false);
const updateMode = ref<UpdateMode>("off");
const autosaveSeconds = ref(0);
const updatePrompted = ref(false);
const lastUpdateCheck = ref<number | null>(null);
const whatsNew = ref<{ version: string; notes: string } | null>(null);
const dataBusy = ref(false);

const {
  explorerMenu,
  pendingDelete,
  refreshing,
  newNoteName,
  newNoteError,
  newNoteFolderText,
  newFolderParentText,
  newFolderName,
  newFolderError,
  pendingRename,
  renameName,
  renameError,
  newNoteFolderResolution,
  newFolderParentResolution,
  contextMenuStyle,
  pendingDeleteDirty,
  pendingDeleteNoteCount,
  absoluteVaultPath,
  vaultRelative,
  openNewNote,
  openNewFolder,
  createNote,
  createFolder,
  openExplorerMenu,
  closeExplorerMenu,
  moveNodeOn,
  moveNodeToRoot,
  menuNewNote,
  menuNewFolder,
  menuOpenLocation,
  menuCopyPath,
  menuDelete,
  menuRename,
  refreshVault,
  confirmDelete,
  confirmRename,
  revealActiveNote,
  collapseAllFolders,
  toggleDir,
} = useExplorer({
  workspace,
  view,
  modal,
  dirtyAny,
  notify: setNotice,
  t,
  tFormat,
  errorMessage,
  openNote: (note) => openNote(note),
  saveAllBuffers: () => saveAllBuffers(),
  loadTrash: () => loadTrash(),
});

const {
  html,
  externalConflicts,
  missingTabs,
  autosaveBlocked,
  activeExternal,
  openNote,
  openExternalLink,
  onPreviewClick,
  toggleMode,
  reloadTabFromDisk,
  reloadActiveFromDisk,
  keepMyVersion,
  keepEditingMissing,
  releaseMediaUrls,
} = useEditor({
  workspace,
  lastMode,
  view,
  previewBody,
  isTauri: isTauriRuntime,
  notify: setNotice,
  t,
  tFormat,
  errorMessage,
  absoluteVaultPath,
  save: (force = false) => save(force),
});

const {
  saveBuffer,
  save,
  saveAllBuffers,
  closeTab,
  savePendingClose,
  discardAndClose,
} = useNotes({
  workspace,
  pendingClose,
  modal,
  dirtyPaths,
  notify: setNotice,
  t,
  errorMessage,
  scheduleRecoverySave: () => scheduleRecoverySave(),
  openNote,
});

const {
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
} = useRecovery({
  workspace,
  autosaveSeconds,
  externalConflicts,
  autosaveBlocked,
  modal,
  isTauri: isTauriRuntime,
  notify: setNotice,
  t,
  tFormat,
  saveBuffer,
  openNote,
});

const {
  draggedTabPath,
  tabDropTarget,
  onTabsPointerDown,
  onTabsClickCapture,
  closeAllNow,
  requestCloseAll,
  saveAllAndCloseAll,
} = useTabs({
  workspace,
  modal,
  pendingClose,
  dirtyPaths,
  saveAllBuffers,
});

const { saveSessionNow, restoreSession, cancelSessionSave } =
  useSession({
    isTauri: isTauriRuntime,
    vault,
    notes,
    tabs,
    active,
    expanded,
    mode,
    lastMode,
    noteModes,
    openNote,
  });

const {
  applySettings,
  saveSettingsNow,
  scheduleSettingsSave,
  setAutosaveSeconds,
  loadSettings,
  flushSettingsTimer,
  dispose: disposeSettings,
} = useSettings({
  isTauri: isTauriRuntime,
  notify: setNotice,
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

const {
  updateChecking,
  updateStatus,
  updateIssue,
  updateDetail,
  pendingUpdateInfo,
  updateProgress,
  updateBannerDismissed,
  updateBadge,
  updateSizeLabel,
  updateDownloadLabel,
  initUpdater,
  cancelAutoCheck,
  setUpdateMode,
  enableUpdateChecks,
  declineUpdateChecks,
  checkForUpdates,
  openUpdateDialog,
  continueUpdateInBackground,
  startUpdateDownload,
  cancelDownload,
  installDownloadedUpdate,
} = useUpdater({
  language,
  appVersion,
  updaterSupported,
  updateMode,
  updatePrompted,
  lastUpdateCheck,
  isTauri: isTauriRuntime,
  notify: setNotice,
  settingsChanged: scheduleSettingsSave,
  saveAll: saveAllBuffers,
  saveSession: saveSessionNow,
  saveRecovery: saveRecoveryNow,
  saveSettings: saveSettingsNow,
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

const {
  recoverySuppressed,
  attach: attachWindowChrome,
  detach: detachWindowChrome,
  windowAction,
  requestClose,
  quitApplication,
  discardAndQuit,
} = useWindowChrome({
  isTauri: isTauriRuntime,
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
  flushSettings: flushSettingsTimer,
  saveSession: saveSessionNow,
  saveRecovery: saveRecoveryNow,
  saveSettings: saveSettingsNow,
});

const { beginResize } = usePanelResize({ sidebarWidth, inspectorWidth, dir });

const {
  graph,
  graphMode,
  graphExpanded,
  selectedGraphNode,
  selectedGraph,
  openGraphNode,
  revealGraphNode,
  toggleGraphFolder,
  collapseGraphFolders,
  showGraph,
  searchResults,
  searchLoading,
  openSearchHit,
  runSearch,
  tagGroups,
  tagsLoading,
  showTags,
  trashEntries,
  trashLoading,
  pendingPurge,
  showTrash,
  loadTrash,
  restoreEntry,
  requestPurge,
  confirmPurge,
  requestEmptyTrash,
  confirmEmptyTrash,
} = useViews({
  language,
  search,
  notes,
  vault,
  expanded,
  view,
  modal,
  notify: setNotice,
  errorMessage,
  openNote,
  refreshVault,
  vaultRelative,
});

const {
  quickOpen,
  paletteMode,
  openQuickOpen,
  closeQuickOpen,
  openQuickResult,
} = useQuickOpen({
  search,
  searchResults,
  searchLoading,
  runSearch,
  openNote,
});

const { onKeydown } = useShortcuts({
  editor: editorRef,
  active,
  view,
  sidebarOpen,
  inspectorOpen,
  explorerMenu,
  quickOpen,
  modal,
  pendingClose,
  save,
  closeTab,
  pickVault: () => pickVault(),
  openNewNote,
  toggleMode,
  openQuickOpen,
  closeQuickOpen,
  closeExplorerMenu,
});

const {
  loading,
  vaultError,
  loadVault,
  pickVault,
  closeVaultNow,
  requestCloseVault,
  saveAllAndCloseVault,
  startWatching,
  stopWatching,
} = useVault({
  workspace,
  view,
  modal,
  search,
  pendingClose,
  recoveryPrompt,
  recoverySuppressed,
  graph,
  selectedGraphNode,
  searchResults,
  tagGroups,
  trashEntries,
  pendingPurge,
  newNoteError,
  dirtyPaths,
  externalConflicts,
  missingTabs,
  isTauri: isTauriRuntime,
  notify: setNotice,
  t,
  errorMessage,
  restoreSession,
  saveSessionNow,
  openNote,
  refreshVault,
  reloadTabFromDisk,
  checkRecovery,
  restartAutosave,
  stopAutosave,
  resetRecoveryCheck,
  resetAutosaveNotice,
  saveAllBuffers,
});

const {
  exportVaultArchive,
  importVaultArchive,
  resetSettings,
  clearCache,
  saveAllAndQuit,
} = useAppCommands({
  workspace,
  dataBusy,
  modal,
  graph,
  selectedGraphNode,
  tagGroups,
  searchResults,
  trashEntries,
  notify: setNotice,
  t,
  tFormat,
  errorMessage,
  applySettings,
  releaseMediaUrls,
  refreshVault,
  saveAllBuffers,
  quitApplication,
});

useAppLifecycle({
  attachAppearance,
  detachAppearance,
  onKeydown,
  closeExplorerMenu,
  startWatching,
  stopWatching,
  attachWindowChrome,
  detachWindowChrome,
  loadSettings,
  loadVault,
  initUpdater,
  disposeRecovery,
  cancelSessionSave,
  saveSessionNow,
  cancelAutoCheck,
  disposeSettings,
  disposeToasts,
  releaseMediaUrls,
  lastMode,
  vault,
  dirtyAny,
  refreshing,
  isTauri: isTauriRuntime,
  refreshVault,
});

function requestResetSettings() {
  modal.value = "reset-settings";
}

/** Cancel a dialog, clearing the state that belongs to it. */
function cancelModal(which: DialogName) {
  modal.value = null;
  switch (which) {
    case "rename":
      pendingRename.value = null;
      break;
    case "unsaved":
      pendingClose.value = null;
      break;
    case "purge":
      pendingPurge.value = null;
      break;
    case "delete":
      pendingDelete.value = null;
      break;
  }
}

/** The backdrop closes the dialog but only clears the pending tab close. */
function closeModalBackdrop() {
  modal.value = null;
  pendingClose.value = null;
}

function errorMessage(error: unknown): string {
  const err = error as AppError;
  if (!err || typeof err !== "object") return String(error);
  switch (err.kind) {
    case "noVault":
      return t("noVault");
    case "vaultNotFound":
      return `Vault not found: ${err.path}`;
    case "notADirectory":
      return `Not a folder: ${err.path}`;
    case "notAFile":
      return `Not a file: ${err.path}`;
    case "invalidUtf8":
      return `Not UTF-8: ${err.path}`;
    case "invalidPath":
      return `Outside the vault: ${err.path}`;
    case "writeConflict":
      return t("conflict");
    case "alreadyExists":
      return `Already exists: ${err.path}`;
    case "noteNameInvalid":
      return err.reason;
    case "io":
      return `${err.path}: ${err.detail}`;
    case "internal":
      return err.detail;
    default:
      return String(error);
  }
}

function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}
</script>

<template>
  <div class="app" :dir="dir" :data-theme="effectiveTheme">
    <AppTitlebar
      :close-label="t('close')"
      :minimize-label="t('minimize')"
      :maximize-label="t('maximize')"
      @minimize="windowAction('minimize')"
      @maximize="windowAction('maximize')"
      @close="requestClose"
    />

    <AppToolbar
      :language="language"
      :dir="dir"
      :theme="theme"
      :sidebar-open="sidebarOpen"
      :inspector-open="inspectorOpen"
      :vault-name="vault?.name || ''"
      :active-title="active?.title || ''"
      :has-vault="Boolean(vault)"
      :update-status="updateStatus"
      :update-banner-dismissed="updateBannerDismissed"
      :pending-update-version="pendingUpdateInfo?.version ?? ''"
      @toggle-sidebar="sidebarOpen = !sidebarOpen"
      @open-quick-open="openQuickOpen()"
      @new-note="openNewNote"
      @new-folder="openNewFolder(null)"
      @pick-vault="pickVault"
      @toggle-language="toggleLanguage"
      @toggle-theme="toggleTheme"
      @toggle-inspector="inspectorOpen = !inspectorOpen"
      @dismiss-update="updateBannerDismissed = true"
      @install-update="installDownloadedUpdate"
    />

    <AppBody
      :workspace="workspace"
      :language="language"
      :effective-theme="effectiveTheme"
      :theme="theme"
      :sidebar-open="sidebarOpen"
      :inspector-open="inspectorOpen"
      :sidebar-width="sidebarWidth"
      :inspector-width="inspectorWidth"
      :vault="vault"
      :notes="notes"
      :tree="tree"
      :expanded="expanded"
      :active="active"
      :loading="loading"
      :vault-error="vaultError"
      :view="view"
      :refreshing="refreshing"
      :tags-loading="tagsLoading"
      :tag-groups="tagGroups"
      :trash-loading="trashLoading"
      :trash-entries="trashEntries"
      :graph="graph"
      :graph-mode="graphMode"
      :graph-expanded="graphExpanded"
      :selected-graph="selectedGraph"
      :dirty="dirty"
      :html="html"
      :active-external="activeExternal"
      :active-bytes="activeBytes"
      :active-lines="activeLines"
      :note-font-family="noteFontFamily"
      :dragged-tab-path="draggedTabPath"
      :tab-drop-target="tabDropTarget"
      :set-editor-ref="setEditorRef"
      :set-preview-body="setPreviewBody"
      :latin-font-id="latinFontId"
      :arabic-font-id="arabicFontId"
      :latin-font-options="latinFontOptions"
      :arabic-font-options="arabicFontOptions"
      :app-version="appVersion"
      :updater-supported="updaterSupported"
      :update-mode="updateMode"
      :update-checking="updateChecking"
      :update-status="updateStatus"
      :update-issue="updateIssue"
      :update-detail="updateDetail"
      :pending-update-version="pendingUpdateInfo?.version ?? null"
      :data-busy="dataBusy"
      :autosave-seconds="autosaveSeconds"
      :backlinks="backlinks"
      :unresolved="unresolved"
      :update-badge="updateBadge"
      @toggle-dir="toggleDir"
      @open-note="openNote"
      @open-menu="openExplorerMenu"
      @close-vault="requestCloseVault"
      @refresh="refreshVault()"
      @new-note="openNewNote"
      @new-folder="openNewFolder(null)"
      @hide="sidebarOpen = false"
      @notes="view = 'notes'"
      @tags="showTags"
      @graph="showGraph"
      @trash="showTrash"
      @settings="view = 'settings'"
      @about="modal = 'about'"
      @collapse-all="collapseAllFolders"
      @reveal-active="revealActiveNote"
      @move-on="moveNodeOn"
      @move-root="moveNodeToRoot"
      @resize="(side, event) => beginResize(side, event)"
      @close-tab="closeTab"
      @request-close-all="requestCloseAll"
      @save="save"
      @toggle-mode="toggleMode"
      @keep-editing-missing="keepEditingMissing"
      @reload-active="reloadActiveFromDisk"
      @keep-my-version="keepMyVersion"
      @preview-click="onPreviewClick"
      @open-new-note="openNewNote"
      @open-new-folder="openNewFolder(null)"
      @pick-vault="pickVault"
      @tabs-pointerdown="onTabsPointerDown"
      @tabs-click-capture="onTabsClickCapture"
      @update:graph-mode="graphMode = $event"
      @toggle-folder="toggleGraphFolder"
      @select-graph="selectedGraphNode = $event"
      @open-graph-node="openGraphNode"
      @reveal-graph-node="revealGraphNode"
      @collapse-folders="collapseGraphFolders"
      @restore="restoreEntry"
      @purge="requestPurge"
      @empty-trash="requestEmptyTrash"
      @update:language="language = $event"
      @update:theme="theme = $event"
      @update:latin-font-id="latinFontId = $event"
      @update:arabic-font-id="arabicFontId = $event"
      @check-updates="checkForUpdates(true)"
      @set-update-mode="setUpdateMode"
      @reset-settings="requestResetSettings"
      @set-autosave="setAutosaveSeconds"
      @export-vault="exportVaultArchive"
      @import-vault="importVaultArchive"
      @clear-cache="clearCache"
      @close-inspector="inspectorOpen = false"
      @open-updates="openUpdateDialog"
    />

    <ExplorerContextMenu
      :language="language"
      :menu="explorerMenu"
      :style="contextMenuStyle"
      @close="closeExplorerMenu"
      @new-note="menuNewNote"
      @new-folder="menuNewFolder"
      @open-location="menuOpenLocation"
      @copy-path="menuCopyPath"
      @rename="menuRename"
      @delete="menuDelete"
    />

    <QuickOpenPalette
      v-if="quickOpen"
      v-model:query="search"
      v-model:mode="paletteMode"
      :files="quickResults"
      :hits="searchResults"
      :loading="searchLoading"
      :language="language"
      @select-note="openQuickResult"
      @select-hit="openSearchHit"
      @close="closeQuickOpen"
    />

    <ToastStack :toasts="toasts" :language="language" @dismiss="dismissToast" />

    <DialogHost
      :modal="modal"
      :language="language"
      :folders="vault?.folders ?? []"
      :new-note-name="newNoteName"
      :new-note-folder-text="newNoteFolderText"
      :new-note-error="newNoteError"
      :new-note-resolution="newNoteFolderResolution"
      :new-folder-name="newFolderName"
      :new-folder-parent-text="newFolderParentText"
      :new-folder-error="newFolderError"
      :new-folder-parent-resolution="newFolderParentResolution"
      :rename-is-dir="Boolean(pendingRename?.isDir)"
      :rename-name="renameName"
      :rename-error="renameError"
      :dirty-any="dirtyAny"
      :pending-close-title="pendingClose?.title ?? ''"
      :pending-purge-name="pendingPurge?.name ?? ''"
      :pending-purge-relative="pendingPurge?.relative ?? ''"
      :trash-count="trashEntries.length"
      :pending-delete-name="pendingDelete?.name ?? ''"
      :pending-delete-is-dir="Boolean(pendingDelete?.isDir)"
      :pending-delete-relative="pendingDelete?.note?.relative ?? ''"
      :pending-delete-note-count="pendingDeleteNoteCount"
      :pending-delete-dirty="pendingDeleteDirty"
      :dirty-count="dirtyPaths.length"
      :update-status="updateStatus"
      :update-version="pendingUpdateInfo?.version ?? ''"
      :update-notes="pendingUpdateInfo?.notes ?? ''"
      :update-size-label="updateSizeLabel"
      :update-download-label="updateDownloadLabel"
      :update-progress="updateProgress"
      :recovery-count="recoveryPrompt?.entries.length ?? 0"
      :whats-new-version="whatsNew?.version ?? ''"
      :whats-new-notes="whatsNew?.notes ?? ''"
      :app-version="appVersion"
      @backdrop="closeModalBackdrop"
      @cancel="cancelModal"
      @create-note="createNote"
      @create-folder="createFolder"
      @confirm-rename="confirmRename"
      @confirm-purge="confirmPurge"
      @confirm-empty-trash="confirmEmptyTrash"
      @confirm-delete="confirmDelete"
      @discard-close="discardAndClose"
      @save-close="savePendingClose"
      @close-vault-now="closeVaultNow"
      @save-close-vault="saveAllAndCloseVault"
      @close-all-now="closeAllNow"
      @save-close-all="saveAllAndCloseAll"
      @discard-quit="discardAndQuit"
      @save-quit="saveAllAndQuit"
      @reset-settings="resetSettings"
      @enable-updates="enableUpdateChecks"
      @decline-updates="declineUpdateChecks"
      @update-close="modal = null"
      @update-download="startUpdateDownload"
      @update-background="continueUpdateInBackground"
      @update-cancel="cancelDownload"
      @update-install="installDownloadedUpdate"
      @recovery-restore="restoreRecovery"
      @recovery-discard="discardRecovery"
      @about-open-link="openExternalLink"
    />

  </div>
</template>

