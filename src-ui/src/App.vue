<script setup lang="ts">
import {
  computed,
  nextTick,
  onBeforeUnmount,
  onMounted,
  ref,
  watch,
} from "vue";
import { listen } from "@tauri-apps/api/event";
import Eye from "lucide-vue-next/dist/esm/icons/eye";
import FilePlus from "lucide-vue-next/dist/esm/icons/file-plus";
import Copy from "lucide-vue-next/dist/esm/icons/copy";
import Trash2 from "lucide-vue-next/dist/esm/icons/trash-2";
import FolderOpen from "lucide-vue-next/dist/esm/icons/folder-open";
import FolderPlus from "lucide-vue-next/dist/esm/icons/folder-plus";
import Languages from "lucide-vue-next/dist/esm/icons/languages";
import Minimize2 from "lucide-vue-next/dist/esm/icons/minimize-2";
import Moon from "lucide-vue-next/dist/esm/icons/moon";
import PanelLeftClose from "lucide-vue-next/dist/esm/icons/panel-left-close";
import PanelLeftOpen from "lucide-vue-next/dist/esm/icons/panel-left-open";
import PanelRightClose from "lucide-vue-next/dist/esm/icons/panel-right-close";
import PanelRightOpen from "lucide-vue-next/dist/esm/icons/panel-right-open";
import Pencil from "lucide-vue-next/dist/esm/icons/pencil";
import RefreshCw from "lucide-vue-next/dist/esm/icons/refresh-cw";
import Save from "lucide-vue-next/dist/esm/icons/save";
import SquareX from "lucide-vue-next/dist/esm/icons/square-x";
import Search from "lucide-vue-next/dist/esm/icons/search";
import Sun from "lucide-vue-next/dist/esm/icons/sun";
import X from "lucide-vue-next/dist/esm/icons/x";
import { open as openDialog, save as saveDialog } from "@tauri-apps/plugin-dialog";
import MarkdownEditor from "./components/editor/MarkdownEditor.vue";
import FolderPicker from "./components/explorer/FolderPicker.vue";
import GraphView from "./components/graph/GraphView.vue";
import FolderMap from "./components/graph/FolderMap.vue";
import EmptyState from "./components/common/EmptyState.vue";
import AppTitlebar from "./components/layout/AppTitlebar.vue";
import AboutDialog from "./components/dialogs/AboutDialog.vue";
import WhatsNewDialog from "./components/dialogs/WhatsNewDialog.vue";
import RecoveryDialog from "./components/dialogs/RecoveryDialog.vue";
import UpdateDialog from "./components/dialogs/UpdateDialog.vue";
import AppSidebar from "./components/layout/AppSidebar.vue";
import StatusBar from "./components/layout/StatusBar.vue";
import InspectorPane from "./components/layout/InspectorPane.vue";
import TagsView from "./components/views/TagsView.vue";
import TrashView from "./components/views/TrashView.vue";
import SettingsView from "./components/views/SettingsView.vue";
import QuickOpenPalette from "./components/overlays/QuickOpenPalette.vue";
import ToastStack from "./components/overlays/ToastStack.vue";
import { api } from "./api";
import { useUpdater } from "./composables/useUpdater";
import { useToasts } from "./composables/useToasts";
import { useSession } from "./composables/useSession";
import { useWindowChrome } from "./composables/useWindowChrome";
import { usePanelResize } from "./composables/usePanelResize";
import { useShortcuts } from "./composables/useShortcuts";
import { useViews } from "./composables/useViews";
import { createWorkspace, type Workspace } from "./workspace";
import { useSettings } from "./composables/useSettings";
import { useNotes } from "./composables/useNotes";
import { useEditor } from "./composables/useEditor";
import { useExplorer } from "./composables/useExplorer";
import { buildTree, rootDirectories } from "./lib/tree";
import { contentQueryReady } from "./lib/search";
import { externalTabAction } from "./lib/watch";
import { resolveTheme } from "./lib/theme";
import { translate, translateFormat, type MessageKey } from "./lib/i18n";
import type {
  AppError,
  Language,
  NoteMeta,
  AppView,
  FontOption,
  Recovery,
  RecoveryEntry,
  SearchMode,
  Theme,
  UpdateMode,
  ViewMode,
  VaultChange,
} from "./types";

type View = AppView;
type Modal =
  | "about"
  | "new-note"
  | "unsaved"
  | "quit"
  | "close-all"
  | "close-vault"
  | "delete"
  | "new-folder"
  | "rename"
  | "purge"
  | "empty-trash"
  | "reset-settings"
  | "updates-welcome"
  | "update-available"
  | "whats-new"
  | "recovery"
  | null;


const language = ref<Language>(
  (localStorage.getItem("nodlith.language") as Language) || "ar",
);
const theme = ref<Theme>(
  (localStorage.getItem("nodlith.theme") as Theme) || "dark",
);
const systemDark = ref(false);
const effectiveTheme = computed(() =>
  resolveTheme(theme.value, systemDark.value),
);
let systemThemeQuery: MediaQueryList | null = null;
const dir = computed(() => (language.value === "ar" ? "rtl" : "ltr"));
const t = (key: MessageKey) => translate(language.value, key);
const tFormat = (key: MessageKey, values: Record<string, string | number>) =>
  translateFormat(language.value, key, values);

const latinFontOptions: FontOption[] = [
  { id: "inter", label: "Inter", stack: '"Inter"' },
  { id: "ibm-plex-sans", label: "IBM Plex Sans", stack: '"IBM Plex Sans"' },
  { id: "source-sans-3", label: "Source Sans 3", stack: '"Source Sans 3"' },
  { id: "public-sans", label: "Public Sans", stack: '"Public Sans"' },
  { id: "lora", label: "Lora (serif)", stack: '"Lora"' },
  {
    id: "system",
    label: "System UI",
    stack: 'system-ui, -apple-system, "Segoe UI"',
  },
];

const arabicFontOptions: FontOption[] = [
  {
    id: "ibm-plex-arabic",
    label: "IBM Plex Sans Arabic",
    stack: '"IBM Plex Sans Arabic"',
  },
  { id: "noto-sans-arabic", label: "Noto Sans Arabic", stack: '"Noto Sans Arabic"' },
  { id: "cairo", label: "Cairo", stack: '"Cairo"' },
  { id: "tajawal", label: "Tajawal", stack: '"Tajawal"' },
  { id: "vazirmatn", label: "Vazirmatn", stack: '"Vazirmatn"' },
  { id: "amiri", label: "Amiri (serif)", stack: '"Amiri"' },
  {
    id: "system-arabic",
    label: "System Arabic",
    stack: '"Noto Naskh Arabic", "Segoe UI", Tahoma',
  },
];

function fontStack(options: FontOption[], id: string): string {
  return (options.find((option) => option.id === id) ?? options[0]).stack;
}

const latinFontId = ref(localStorage.getItem("nodlith.fontLatin") || "inter");
const arabicFontId = ref(
  localStorage.getItem("nodlith.fontArabic") || "cairo",
);
const latinStack = computed(() => fontStack(latinFontOptions, latinFontId.value));
const arabicStack = computed(() => fontStack(arabicFontOptions, arabicFontId.value));

const sidebarOpen = ref(localStorage.getItem("nodlith.sidebarOpen") !== "false");
const inspectorOpen = ref(localStorage.getItem("nodlith.inspectorOpen") !== "false");
const sidebarWidth = ref(Number(localStorage.getItem("nodlith.sidebarWidth")) || 260);
const inspectorWidth = ref(Number(localStorage.getItem("nodlith.inspectorWidth")) || 280);

const view = ref<View>("notes");
const lastMode = ref<ViewMode>(
  localStorage.getItem("nodlith.viewMode") === "preview" ? "preview" : "edit",
);
const workspace: Workspace = createWorkspace();
const {
  vault,
  notes,
  expanded,
  active,
  tabs,
  mode,
  content,
  savedContent,
  modifiedMillis,
  truncated,
  readOnly,
  backlinks,
  unresolved,
  conflict,
  buffers,
  noteModes,
} = workspace;
const editorRef = ref<InstanceType<typeof MarkdownEditor> | null>(null);
const previewBody = ref<HTMLElement | null>(null);
const draggedTabPath = ref<string | null>(null);
const tabDropTarget = ref<string | null>(null);
const loading = ref(false);
const {
  toasts,
  notify: setNotice,
  dismiss: dismissToast,
  dispose: disposeToasts,
} = useToasts();
const vaultError = ref("");
const search = ref("");
const quickOpen = ref(false);
const paletteMode = ref<SearchMode>("files");


const modal = ref<Modal>(null);
const pendingClose = ref<NoteMeta | null>(null);
let searchTimer: number | undefined;
let vaultRefreshTimer: number | undefined;
let autosaveTimer: number | undefined;
let recoveryTimer: number | undefined;
let recoveryChecked = false;
let autosaveNotified = false;
let unlistenVault: (() => void) | null = null;

const dirty = computed(() => {
  if (!active.value) return false;
  const buffer = buffers[active.value.path];
  return buffer ? buffer.content !== buffer.saved : content.value !== savedContent.value;
});
const dirtyPaths = computed(() =>
  Object.entries(buffers)
    .filter(([, buffer]) => buffer.content !== buffer.saved)
    .map(([path]) => path),
);
const dirtyAny = computed(() => dirtyPaths.value.length > 0);
// Quick-open filtering only affects the palette. The explorer always shows the
// whole vault, so typing a query never hides files from the tree.
const paletteNotes = computed(() => {
  const query = search.value.trim().toLowerCase();
  if (!query) return notes.value;
  return notes.value.filter(
    (note) =>
      note.title.toLowerCase().includes(query) ||
      note.relative.toLowerCase().includes(query),
  );
});
const tree = computed(() =>
  buildTree(notes.value, vault.value?.folders ?? []),
);
const activeLines = computed(() => content.value.split("\n").length);
const activeBytes = computed(() => new TextEncoder().encode(content.value).length);
const quickResults = computed(() => paletteNotes.value.slice(0, 60));
const noteFontFamily = computed(
  () =>
    `${latinStack.value}, ${arabicStack.value}, "Noto Sans Arabic", system-ui, sans-serif`,
);

const appVersion = ref("0.4.0");
const updaterSupported = ref(false);
const updateMode = ref<UpdateMode>("off");
const autosaveSeconds = ref(0);
const updatePrompted = ref(false);
const lastUpdateCheck = ref<number | null>(null);
const whatsNew = ref<{ version: string; notes: string } | null>(null);
const dataBusy = ref(false);
const recoveryPrompt = ref<Recovery | null>(null);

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
  scheduleRecoverySave,
  openNote,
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
  pickVault,
  openNewNote,
  toggleMode,
  openQuickOpen,
  closeQuickOpen,
  closeExplorerMenu,
});

const {
  graph,
  graphMode,
  graphExpanded,
  graphView,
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

function markTab(set: Set<string>, path: string, present: boolean): Set<string> {
  if (present === set.has(path)) return set;
  const next = new Set(set);
  if (present) next.add(path);
  else next.delete(path);
  return next;
}

function scheduleVaultRefresh() {
  if (vaultRefreshTimer) window.clearTimeout(vaultRefreshTimer);
  vaultRefreshTimer = window.setTimeout(() => {
    vaultRefreshTimer = undefined;
    void refreshVault(true);
  }, 500);
}

/** React to a change made outside the app. */
async function onVaultChanged(change: VaultChange) {
  // Modified notes we already know about do not need a full rescan; only new or
  // removed paths change the tree. This keeps saving cheap.
  const known = new Set(notes.value.map((note) => note.relative));
  if (change.kind !== "modified" || change.paths.some((path) => !known.has(path))) {
    scheduleVaultRefresh();
  }

  for (const relative of change.paths) {
    const tab = tabs.value.find((item) => item.relative === relative);
    if (!tab) continue;
    const buffer = buffers[tab.path];
    if (!buffer) continue;

    const dirty = buffer.content !== buffer.saved;
    const action = externalTabAction(change.kind, dirty);

    if (action === "missing") {
      missingTabs.value = markTab(missingTabs.value, tab.path, true);
      continue;
    }

    missingTabs.value = markTab(missingTabs.value, tab.path, false);
    if (action === "conflict") {
      externalConflicts.value = markTab(externalConflicts.value, tab.path, true);
      continue;
    }

    externalConflicts.value = markTab(externalConflicts.value, tab.path, false);
    await reloadTabFromDisk(tab);
  }
}

async function exportVaultArchive() {
  if (!vault.value || dataBusy.value) return;
  const stamp = new Date().toISOString().slice(0, 10);
  const destination = await saveDialog({
    defaultPath: `${vault.value.name}-${stamp}.zip`,
    filters: [{ name: "ZIP", extensions: ["zip"] }],
  });
  if (typeof destination !== "string") return;

  dataBusy.value = true;
  try {
    const summary = await api.exportVault(destination);
    setNotice(tFormat("exportDone", { count: summary.files }), "success");
  } catch (error) {
    setNotice(errorMessage(error), "error");
  } finally {
    dataBusy.value = false;
  }
}

async function importVaultArchive() {
  if (dataBusy.value) return;
  const archive = await openDialog({
    multiple: false,
    filters: [{ name: "ZIP", extensions: ["zip"] }],
  });
  if (typeof archive !== "string") return;

  const destination = await openDialog({ directory: true, multiple: false });
  if (typeof destination !== "string") return;

  dataBusy.value = true;
  try {
    const summary = await api.importVault(archive, destination);
    setNotice(
      tFormat("importDone", { count: summary.files, path: summary.destination }),
      "success",
    );
  } catch (error) {
    setNotice(errorMessage(error), "error");
  } finally {
    dataBusy.value = false;
  }
}

function dirtyRecoveryEntries(): RecoveryEntry[] {
  const entries: RecoveryEntry[] = [];
  for (const path of Object.keys(buffers)) {
    const buffer = buffers[path];
    if (buffer.content === buffer.saved || buffer.readOnly) continue;
    const note =
      tabs.value.find((tab) => tab.path === path) ??
      notes.value.find((item) => item.path === path);
    if (!note) continue;
    entries.push({
      path: note.relative,
      content: buffer.content,
      modifiedMillis: buffer.modifiedMillis,
    });
    if (entries.length >= 32) break;
  }
  return entries;
}

async function saveRecoveryNow() {
  if (!isTauriRuntime() || !vault.value || recoveryPrompt.value) return;
  const entries = dirtyRecoveryEntries();
  try {
    if (entries.length === 0) {
      await api.clearRecovery();
    } else {
      await api.writeRecovery({
        version: 1,
        savedAt: Math.floor(Date.now() / 1000),
        entries,
      });
    }
  } catch {
    // Recovery is best effort; never interrupt editing for it.
  }
}

function scheduleRecoverySave() {
  if (!isTauriRuntime() || !vault.value || !recoveryChecked) return;
  if (recoveryTimer) window.clearTimeout(recoveryTimer);
  recoveryTimer = window.setTimeout(() => {
    recoveryTimer = undefined;
    void saveRecoveryNow();
  }, 1500);
}

async function autosaveDirtyBuffers() {
  if (!vault.value) return;
  for (const path of Object.keys(buffers)) {
    const buffer = buffers[path];
    if (buffer.content === buffer.saved || buffer.readOnly || autosaveBlocked.has(path)) {
      continue;
    }
    try {
      await saveBuffer(path);
      autosaveBlocked.delete(path);
    } catch (error) {
      autosaveBlocked.add(path);
      const err = error as AppError;
      if (err?.kind === "writeConflict") {
        externalConflicts.value = markTab(externalConflicts.value, path, true);
      }
      if (!autosaveNotified) {
        autosaveNotified = true;
        setNotice(t("autosaveConflict"), "warning");
      }
    }
  }
  await saveRecoveryNow();
}

function restartAutosave() {
  if (autosaveTimer) {
    window.clearInterval(autosaveTimer);
    autosaveTimer = undefined;
  }
  if (!isTauriRuntime() || !vault.value || autosaveSeconds.value <= 0) return;
  autosaveTimer = window.setInterval(() => {
    void autosaveDirtyBuffers();
  }, autosaveSeconds.value * 1000);
}

/** Offer unsaved edits from the previous session, if any still differ. */
async function checkRecovery() {
  recoveryChecked = false;
  let recovery: Recovery | null = null;
  try {
    recovery = await api.readRecovery();
  } catch {
    recoveryChecked = true;
    return;
  }

  const differing: RecoveryEntry[] = [];
  for (const entry of recovery?.entries ?? []) {
    const note = notes.value.find((item) => item.relative === entry.path);
    if (!note) continue;
    try {
      const disk = await api.readNote(note.path);
      if (disk.content !== entry.content) differing.push(entry);
    } catch {
      // The note vanished; its recovery entry is not useful.
    }
  }

  if (differing.length === 0) {
    if (recovery) {
      try {
        await api.clearRecovery();
      } catch {
        // ignore
      }
    }
    recoveryChecked = true;
    return;
  }

  recoveryPrompt.value = { ...recovery!, entries: differing };
  modal.value = "recovery";
  recoveryChecked = true;
}

async function restoreRecovery() {
  const recovery = recoveryPrompt.value;
  modal.value = null;
  recoveryPrompt.value = null;
  if (!recovery) return;

  for (const entry of recovery.entries) {
    const note = notes.value.find((item) => item.relative === entry.path);
    if (!note) continue;
    await openNote(note);
    const buffer = buffers[note.path];
    if (!buffer) continue;
    buffer.content = entry.content;
    if (active.value?.path === note.path) content.value = entry.content;
  }

  setNotice(tFormat("recoveryRestored", { count: recovery.entries.length }), "success");
  scheduleRecoverySave();
}

async function discardRecovery() {
  modal.value = null;
  recoveryPrompt.value = null;
  try {
    await api.clearRecovery();
  } catch {
    // ignore
  }
  setNotice(t("recoveryDiscarded"), "warning");
}

function requestResetSettings() {
  modal.value = "reset-settings";
}

async function resetSettings() {
  try {
    const defaults = await api.resetSettings();
    applySettings(defaults);
    localStorage.setItem("nodlith.sidebarWidth", String(defaults.sidebarWidth));
    localStorage.setItem("nodlith.inspectorWidth", String(defaults.inspectorWidth));
    localStorage.setItem("nodlith.sidebarOpen", String(defaults.sidebarOpen));
    localStorage.setItem("nodlith.inspectorOpen", String(defaults.inspectorOpen));
    modal.value = null;
    setNotice(t("settingsReset"), "success");
  } catch (error) {
    setNotice(errorMessage(error), "error");
  }
}

/**
 * Drop in-memory caches and rebuild the index from disk. Unsaved edits live in
 * their buffers, so this never touches note content.
 */
async function clearCache() {
  releaseMediaUrls();
  selectedGraphNode.value = null;
  graph.value = { nodes: [], edges: [] };
  tagGroups.value = [];
  searchResults.value = [];
  trashEntries.value = [];
  backlinks.value = [];
  unresolved.value = [];
  await refreshVault();
  const note = active.value;
  if (note) {
    try {
      backlinks.value = await api.backlinks(note.path);
      unresolved.value = await api.unresolvedLinks(note.path);
    } catch {
      // Keep the empty lists; the notice below is enough.
    }
  }
  setNotice(t("cacheCleared"), "success");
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

async function loadVault(path?: string) {
  if (!isTauriRuntime()) {
    // The UI also runs in a plain browser for design work; there is no vault
    // backend there, so show the empty state instead of an invoke error.
    loading.value = false;
    return;
  }
  loading.value = true;
  vaultError.value = "";
  try {
    const root = path ?? (await api.defaultVault());
    if (!root) {
      loading.value = false;
      return;
    }
    const summary = await api.openVault(root);
    vault.value = summary;
    notes.value = summary.notes;
    expanded.value = new Set(
      rootDirectories(buildTree(summary.notes, summary.folders)),
    );
    if (summary.warnings.length) {
      setNotice(`${t("warnings")}: ${summary.warnings[0]}`, "warning");
    }
    if (tabs.value.length === 0 && !active.value) {
      const restored = await restoreSession();
      if (!restored && summary.notes.length > 0) {
        await openNote(summary.notes[0]);
      }
    }
    recoverySuppressed.value = false;
    autosaveNotified = false;
    await checkRecovery();
    restartAutosave();
  } catch (error) {
    vaultError.value = errorMessage(error);
    setNotice(vaultError.value, "error");
  } finally {
    loading.value = false;
  }
}

async function pickVault() {
  try {
    const selected = await openDialog({ directory: true, multiple: false });
    if (typeof selected === "string") {
      await saveSessionNow();
      externalConflicts.value = new Set();
      missingTabs.value = new Set();
      tabs.value = [];
      active.value = null;
      for (const path of Object.keys(buffers)) delete buffers[path];
      backlinks.value = [];
      unresolved.value = [];
      await loadVault(selected);
    }
  } catch (error) {
    setNotice(errorMessage(error), "error");
  }
}

async function saveAllAndQuit() {
  if (await saveAllBuffers()) {
    await quitApplication();
  }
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
  pendingClose.value = null;
  modal.value = null;
}

function requestCloseAll() {
  if (tabs.value.length === 0) return;
  if (dirtyPaths.value.length > 0) {
    modal.value = "close-all";
    return;
  }
  closeAllNow();
}

async function saveAllAndCloseAll() {
  if (await saveAllBuffers()) {
    closeAllNow();
  }
}

async function closeVaultNow() {
  await saveSessionNow();
  if (autosaveTimer) {
    window.clearInterval(autosaveTimer);
    autosaveTimer = undefined;
  }
  recoveryChecked = false;
  recoveryPrompt.value = null;
  void api.clearRecovery().catch(() => {});
  try {
    if (isTauriRuntime()) await api.closeVault();
  } catch (error) {
    setNotice(errorMessage(error), "error");
  }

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
  vault.value = null;
  notes.value = [];
  expanded.value = new Set();
  graph.value = { nodes: [], edges: [] };
  selectedGraphNode.value = null;
  search.value = "";
  searchResults.value = [];
  tagGroups.value = [];
  newNoteError.value = "";
  vaultError.value = "";
  loading.value = false;
  pendingClose.value = null;
  pendingPurge.value = null;
  trashEntries.value = [];
  modal.value = null;
  view.value = "notes";
}

function requestCloseVault() {
  if (!vault.value) return;
  if (dirtyPaths.value.length > 0) {
    modal.value = "close-vault";
    return;
  }
  void closeVaultNow();
}

async function saveAllAndCloseVault() {
  if (await saveAllBuffers()) {
    await closeVaultNow();
  }
}

function toggleLanguage() {
  language.value = language.value === "ar" ? "en" : "ar";
}

function toggleTheme() {
  theme.value = effectiveTheme.value === "dark" ? "light" : "dark";
}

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

function openQuickOpen(mode: SearchMode = "files") {
  paletteMode.value = mode;
  quickOpen.value = true;
}

function closeQuickOpen() {
  quickOpen.value = false;
  paletteMode.value = "files";
  search.value = "";
  searchResults.value = [];
  searchLoading.value = false;
}

function openQuickResult(note: NoteMeta) {
  closeQuickOpen();
  void openNote(note);
}

let windowBlurred = false;

function onWindowBlur() {
  windowBlurred = true;
}

function onWindowFocus() {
  if (!windowBlurred) return;
  windowBlurred = false;
  if (!vault.value || !isTauriRuntime() || dirtyAny.value || refreshing.value) return;
  void refreshVault();
}

function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

watch(
  language,
  (value) => {
    localStorage.setItem("nodlith.language", value);
    document.documentElement.lang = value;
    document.documentElement.dir = value === "ar" ? "rtl" : "ltr";
  },
  { immediate: true },
);

watch(theme, (value) => {
  localStorage.setItem("nodlith.theme", value);
});

watch(
  effectiveTheme,
  (value) => {
    document.documentElement.dataset.theme = value;
  },
  { immediate: true },
);

watch([sidebarOpen, inspectorOpen], () => {
  localStorage.setItem("nodlith.sidebarOpen", String(sidebarOpen.value));
  localStorage.setItem("nodlith.inspectorOpen", String(inspectorOpen.value));
});

watch(
  [latinStack, arabicStack],
  ([latin, arabic]) => {
    const root = document.documentElement;
    root.style.setProperty("--font-latin", latin);
    root.style.setProperty("--font-arabic", arabic);
  },
  { immediate: true },
);

watch(latinFontId, (value) => {
  localStorage.setItem("nodlith.fontLatin", value);
});

watch(arabicFontId, (value) => {
  localStorage.setItem("nodlith.fontArabic", value);
});

watch(lastMode, (value) => {
  localStorage.setItem("nodlith.viewMode", value);
});

watch(content, () => scheduleRecoverySave());
watch(autosaveSeconds, () => restartAutosave());

function onSystemThemeChange(event: MediaQueryListEvent) {
  systemDark.value = event.matches;
}

onMounted(async () => {
  systemThemeQuery = window.matchMedia("(prefers-color-scheme: dark)");
  systemDark.value = systemThemeQuery.matches;
  systemThemeQuery.addEventListener("change", onSystemThemeChange);
  window.addEventListener("keydown", onKeydown);
  window.addEventListener("scroll", closeExplorerMenu, true);
  window.addEventListener("resize", closeExplorerMenu);
  window.addEventListener("blur", onWindowBlur);
  window.addEventListener("focus", onWindowFocus);
  if (isTauriRuntime()) {
    unlistenVault = await listen<VaultChange>("vault:changed", (event) => {
      void onVaultChanged(event.payload);
    });
  }
  await attachWindowChrome();
  await nextTick();
  await loadSettings();
  await loadVault();
  await initUpdater();
});

onBeforeUnmount(() => {
  systemThemeQuery?.removeEventListener("change", onSystemThemeChange);
  systemThemeQuery = null;
  window.removeEventListener("keydown", onKeydown);
  window.removeEventListener("scroll", closeExplorerMenu, true);
  window.removeEventListener("resize", closeExplorerMenu);
  window.removeEventListener("blur", onWindowBlur);
  window.removeEventListener("focus", onWindowFocus);
  unlistenVault?.();
  detachWindowChrome();
  if (vaultRefreshTimer) window.clearTimeout(vaultRefreshTimer);
  if (autosaveTimer) window.clearInterval(autosaveTimer);
  if (recoveryTimer) window.clearTimeout(recoveryTimer);
  cancelSessionSave();
  void saveSessionNow();
  cancelAutoCheck();
  if (searchTimer) window.clearTimeout(searchTimer);
  disposeSettings();
  disposeToasts();
  releaseMediaUrls();
});

watch([search, paletteMode], () => {
  if (searchTimer) window.clearTimeout(searchTimer);
  if (paletteMode.value !== "content") return;
  if (!contentQueryReady(search.value)) {
    searchResults.value = [];
    searchLoading.value = false;
    return;
  }
  searchTimer = window.setTimeout(() => void runSearch(), 180);
});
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

    <div class="toolbar">
      <button
        class="icon-button"
        :title="sidebarOpen ? t('hideSidebar') : t('showSidebar')"
        :aria-label="sidebarOpen ? t('hideSidebar') : t('showSidebar')"
        @click="sidebarOpen = !sidebarOpen"
      >
        <component
          :is="
            sidebarOpen
              ? dir === 'rtl'
                ? PanelRightClose
                : PanelLeftClose
              : dir === 'rtl'
                ? PanelRightOpen
                : PanelLeftOpen
          "
          :size="17"
        />
      </button>
      <div class="breadcrumb">
        <span :title="vault?.name || t('noVault')">{{ vault?.name || t("noVault") }}</span>
        <span class="chevron">{{ dir === "rtl" ? "‹" : "›" }}</span>
        <span :title="active?.title || t('noNote')">{{ active?.title || t("noNote") }}</span>
      </div>
      <div class="toolbar-spacer"></div>
      <button
        class="search-trigger"
        :title="t('quickOpen')"
        :aria-label="t('quickOpen')"
        @click="openQuickOpen()"
      >
        <Search :size="14" class="search-svg" />
        <span class="search-trigger-label">{{ t("quickOpen") }}</span>
        <kbd>Ctrl K</kbd>
      </button>
      <span v-if="vault" class="toolbar-separator" aria-hidden="true"></span>
      <button
        v-if="vault"
        class="icon-button"
        :title="t('newNote')"
        :aria-label="t('newNote')"
        @click="openNewNote"
      >
        <FilePlus :size="17" />
      </button>
      <button
        v-if="vault"
        class="icon-button"
        :title="t('newFolder')"
        :aria-label="t('newFolder')"
        @click="openNewFolder(null)"
      >
        <FolderPlus :size="17" />
      </button>
      <button
        v-if="vault"
        class="icon-button"
        :title="t('openVault')"
        @click="pickVault"
      >
        <FolderOpen :size="17" />
      </button>
      <button class="icon-button" :title="t('language')" @click="toggleLanguage">
        <Languages :size="17" />
      </button>
      <button class="icon-button" :title="t('theme')" @click="toggleTheme">
        <Sun v-if="theme === 'dark'" :size="17" />
        <Moon v-else :size="17" />
      </button>
      <span class="toolbar-separator" aria-hidden="true"></span>
      <button
        class="icon-button"
        :title="inspectorOpen ? t('hideInspector') : t('showInspector')"
        :aria-label="inspectorOpen ? t('hideInspector') : t('showInspector')"
        @click="inspectorOpen = !inspectorOpen"
      >
        <component
          :is="
            inspectorOpen
              ? dir === 'rtl'
                ? PanelLeftClose
                : PanelRightClose
              : dir === 'rtl'
                ? PanelLeftOpen
                : PanelRightOpen
          "
          :size="17"
        />
      </button>
    </div>

    <div
      v-if="updateStatus === 'ready' && !updateBannerDismissed"
      class="update-banner"
      role="status"
    >
      <div class="update-banner-text">
        <strong>{{ t("updateReadyBannerTitle") }}</strong>
        <span>
          {{ tFormat("updateReadyBannerBody", { version: pendingUpdateInfo?.version ?? "" }) }}
        </span>
      </div>
      <div class="update-banner-actions">
        <button class="ghost-button" @click="updateBannerDismissed = true">
          {{ t("later") }}
        </button>
        <button class="primary-button" @click="installDownloadedUpdate">
          {{ t("restartNow") }}
        </button>
      </div>
    </div>

    <div class="body">
      <AppSidebar
        v-if="sidebarOpen"
        :language="language"
        :width="sidebarWidth"
        :vault="vault"
        :notes="notes"
        :tree="tree"
        :expanded="expanded"
        :active-path="active?.path"
        :loading="loading"
        :vault-error="vaultError"
        :view="view"
        :refreshing="refreshing"
        @toggle="toggleDir"
        @open="openNote"
        @menu="openExplorerMenu"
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
      />

      <div
        v-if="sidebarOpen"
        class="resize-handle resize-sidebar"
        @pointerdown="beginResize('sidebar', $event)"
      ></div>

      <main class="main">
        <template v-if="view === 'notes'">
          <div
            class="tabs"
            v-if="tabs.length"
            @pointerdown="onTabsPointerDown"
            @click.capture="onTabsClickCapture"
          >
            <button
              v-for="tab in tabs"
              :key="tab.path"
              class="tab"
              :data-tab-path="tab.path"
              :class="{
                active: active?.path === tab.path,
                dragging: draggedTabPath === tab.path,
                'drop-target': tabDropTarget === tab.path,
              }"
              @click="openNote(tab)"
            >
              <span>{{ tab.title }}</span>
              <span v-if="active?.path === tab.path && dirty" class="tab-dirty">●</span>
              <span class="tab-close" @click.stop="closeTab(tab)"><X :size="12" /></span>
            </button>
            <button
              class="tab-close-all"
              :title="t('closeAll')"
              :aria-label="t('closeAll')"
              @click="requestCloseAll"
            >
              <SquareX :size="14" />
            </button>
          </div>

          <div v-if="active" class="note">
            <div class="note-header">
              <div class="note-heading">
                <h1>{{ active.title }}</h1>
                <span class="badge" :class="{ warning: dirty }">
                  {{ readOnly ? t("readOnly") : dirty ? t("unsaved") : t("saved") }}
                </span>
              </div>
              <div class="note-actions">
                <button
                  v-if="conflict"
                  class="ghost-button danger"
                  @click="save(true)"
                >
                  {{ t("overwrite") }}
                </button>
                <button class="ghost-button" :disabled="readOnly" @click="toggleMode">
                  <Eye v-if="mode === 'edit'" :size="14" />
                  <Pencil v-else :size="14" />
                  {{ mode === "edit" ? t("preview") : t("edit") }}
                </button>
                <button class="primary-button" :disabled="!dirty || readOnly" @click="save()">
                  <Save :size="14" /> {{ t("save") }}
                </button>
              </div>
            </div>
            <div class="note-path">{{ active.path }}</div>
            <div class="note-stats">
              {{ activeBytes }} {{ t("noteBytes") }} · {{ activeLines }} {{ t("noteLines") }}
              <span v-if="truncated"> · {{ t("truncated") }}</span>
            </div>
            <div v-if="activeExternal" class="external-banner">
              <div class="external-text">
                <strong>
                  {{
                    activeExternal === "missing"
                      ? t("noteMissingTitle")
                      : t("externalChangeTitle")
                  }}
                </strong>
                <span>
                  {{
                    activeExternal === "missing"
                      ? t("noteMissingHint")
                      : t("externalChangeHint")
                  }}
                </span>
              </div>
              <div class="external-actions">
                <template v-if="activeExternal === 'missing'">
                  <button class="ghost-button" @click="keepEditingMissing">
                    {{ t("keepEditing") }}
                  </button>
                  <button
                    class="ghost-button danger"
                    @click="active && closeTab(active)"
                  >
                    {{ t("closeTab") }}
                  </button>
                </template>
                <template v-else>
                  <button class="ghost-button" @click="reloadActiveFromDisk">
                    {{ t("reloadFromDisk") }}
                  </button>
                  <button class="ghost-button" @click="keepMyVersion">
                    {{ t("keepMyVersion") }}
                  </button>
                </template>
              </div>
            </div>
            <div class="note-body" :style="{ fontFamily: noteFontFamily }">
              <MarkdownEditor
                v-if="mode === 'edit' && !readOnly"
                ref="editorRef"
                v-model="content"
                :theme="effectiveTheme"
              />
              <article
                v-else
                ref="previewBody"
                class="markdown"
                v-html="html"
                @click="onPreviewClick"
              ></article>
            </div>
          </div>
          <EmptyState
            v-else
            :title="
              !vault
                ? t('noVault')
                : notes.length === 0
                  ? t('vaultEmptyTitle')
                  : t('noNote')
            "
            :description="
              !vault
                ? t('openVaultHint')
                : notes.length === 0
                  ? t('vaultEmptyHint')
                  : t('chooseNote')
            "
          >
            <template #actions>
              <div v-if="vault" class="empty-actions">
                <button class="primary-button" @click="openNewNote">
                  <FilePlus :size="14" /> {{ t("newNote") }}
                </button>
                <button class="ghost-button" @click="openNewFolder(null)">
                  <FolderPlus :size="14" /> {{ t("newFolder") }}
                </button>
              </div>
              <button v-else class="primary-button" @click="pickVault">
                {{ t("openVault") }}
              </button>
            </template>
          </EmptyState>
        </template>

        <TagsView
          v-else-if="view === 'tags'"
          :language="language"
          :loading="tagsLoading"
          :groups="tagGroups"
          @open="openNote"
        />

        <template v-else-if="view === 'graph'">
          <div class="graph-page">
            <div class="graph-header">
              <div>
                <h2>{{ t("graph") }}</h2>
                <p>{{ tFormat("graphStats", { notes: graph.nodes.length, links: graph.edges.length }) }}</p>
              </div>
              <div class="graph-actions">
                <div class="segmented" role="tablist">
                  <button
                    role="tab"
                    :aria-selected="graphMode === 'folders'"
                    :class="{ active: graphMode === 'folders' }"
                    @click="graphMode = 'folders'"
                  >
                    {{ t("graphFolders") }}
                  </button>
                  <button
                    role="tab"
                    :aria-selected="graphMode === 'links'"
                    :class="{ active: graphMode === 'links' }"
                    @click="graphMode = 'links'"
                  >
                    {{ t("graphAllLinks") }}
                  </button>
                </div>
                <button
                  v-if="graphMode === 'folders'"
                  class="ghost-button"
                  @click="collapseGraphFolders"
                >
                  <Minimize2 :size="14" /> {{ t("collapseAll") }}
                </button>
                <button v-else class="ghost-button" @click="graphView?.relayout()">
                  <RefreshCw :size="14" /> {{ t("relayout") }}
                </button>
              </div>
            </div>
            <FolderMap
              v-if="graphMode === 'folders'"
              ref="folderMap"
              :notes="notes"
              :folders="vault?.folders ?? []"
              :edges="graph.edges"
              :expanded="graphExpanded"
              :active-path="active?.path"
              :theme="effectiveTheme"
              :root-label="t('vaultRoot')"
              @toggle-folder="toggleGraphFolder"
              @select="selectedGraphNode = $event"
              @open="openNote"
            />
            <GraphView
              v-else
              ref="graphView"
              :data="graph"
              :theme="effectiveTheme"
              @select="selectedGraphNode = $event"
            />
            <div v-if="selectedGraph" class="graph-selection">
              <strong>{{ selectedGraph.node.label }}</strong>
              <span>{{ tFormat("backlinksCount", { count: selectedGraph.backlinks.length }) }}</span>
              <div class="graph-selection-actions">
                <button
                  class="ghost-button"
                  @click="openGraphNode(selectedGraph.node.id)"
                >
                  {{ t("openAction") }}
                </button>
                <button
                  class="ghost-button"
                  @click="revealGraphNode(selectedGraph.node.id)"
                >
                  {{ t("revealInExplorer") }}
                </button>
              </div>
              <div v-if="selectedGraph.backlinks.length" class="backlinks">
                <button
                  v-for="item in selectedGraph.backlinks"
                  :key="item.id"
                  class="link-row"
                  @click="openGraphNode(item.id)"
                >
                  {{ item.label }}
                </button>
              </div>
            </div>
          </div>
        </template>

        <TrashView
          v-else-if="view === 'trash'"
          :language="language"
          :loading="trashLoading"
          :has-vault="Boolean(vault)"
          :entries="trashEntries"
          @restore="restoreEntry"
          @purge="requestPurge"
          @empty="requestEmptyTrash"
        />

        <SettingsView
          v-else
          v-model:language="language"
          v-model:theme="theme"
          v-model:latin-font-id="latinFontId"
          v-model:arabic-font-id="arabicFontId"
          :vault-root="vault?.root || t('noVault')"
          :latin-font-options="latinFontOptions"
          :arabic-font-options="arabicFontOptions"
          :app-version="appVersion"
          :updater-supported="updaterSupported"
          :update-mode="updateMode"
          :update-checking="updateChecking"
          :update-status="updateStatus"
          :update-issue="updateIssue"
          :update-detail="updateDetail"
          :update-version="pendingUpdateInfo?.version ?? null"
          :data-busy="dataBusy"
          :autosave-seconds="autosaveSeconds"
          @check-updates="checkForUpdates(true)"
          @set-update-mode="setUpdateMode"
          @reset-settings="requestResetSettings"
          @set-autosave="setAutosaveSeconds"
          @export-vault="exportVaultArchive"
          @import-vault="importVaultArchive"
          @clear-cache="clearCache"
        />
      </main>

      <div
        v-if="inspectorOpen"
        class="resize-handle resize-inspector"
        @pointerdown="beginResize('inspector', $event)"
      ></div>

      <InspectorPane
        v-if="inspectorOpen"
        :language="language"
        :width="inspectorWidth"
        :has-vault="Boolean(vault)"
        :active="active"
        :backlinks="backlinks"
        :unresolved="unresolved"
        :bytes="activeBytes"
        :lines="activeLines"
        @close="inspectorOpen = false"
        @open="openNote"
      />
    </div>

    <StatusBar
      :vault-label="vault?.name || t('noVault')"
      :status-label="active ? (dirty ? t('unsaved') : t('saved')) : t('noNote')"
      :notes-label="tFormat('notesCount', { count: notes.length })"
      :theme-label="effectiveTheme === 'dark' ? t('dark') : t('light')"
      :version="appVersion"
      :update-label="updateBadge"
      :update-ready="updateStatus === 'ready'"
      @open-updates="openUpdateDialog"
    />

    <div
      v-if="explorerMenu"
      class="context-backdrop"
      @pointerdown="closeExplorerMenu"
      @contextmenu.prevent="closeExplorerMenu"
    ></div>
    <div
      v-if="explorerMenu"
      class="context-menu"
      :style="contextMenuStyle"
      role="menu"
      @pointerdown.stop
      @contextmenu.prevent
    >
      <button class="context-item" role="menuitem" @click="menuNewNote">
        <FilePlus :size="14" class="context-icon" />
        {{ t("newNoteHere") }}
      </button>
      <button class="context-item" role="menuitem" @click="menuNewFolder">
        <FolderPlus :size="14" class="context-icon" />
        {{ t("newFolderHere") }}
      </button>
      <button class="context-item" role="menuitem" @click="menuOpenLocation">
        <FolderOpen :size="14" class="context-icon" />
        {{ t("openLocation") }}
      </button>
      <button class="context-item" role="menuitem" @click="menuCopyPath">
        <Copy :size="14" class="context-icon" />
        {{ t("copyPath") }}
      </button>
      <div class="context-separator"></div>
      <button class="context-item" role="menuitem" @click="menuRename">
        <Pencil :size="14" class="context-icon" />
        {{ t("rename") }}
      </button>
      <button class="context-item danger" role="menuitem" @click="menuDelete">
        <Trash2 :size="14" class="context-icon" />
        {{ explorerMenu.node.isDir ? t("deleteFolderTitle") : t("deleteNoteTitle") }}
      </button>
    </div>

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

    <div v-if="modal" class="modal-backdrop" @click.self="modal = null; pendingClose = null">
      <div class="modal" role="dialog" aria-modal="true">
        <template v-if="modal === 'new-note'">
          <h2>{{ t("newNote") }}</h2>
          <label class="modal-label">{{ t("destinationFolder") }}</label>
          <FolderPicker
            v-model="newNoteFolderText"
            :folders="vault?.folders ?? []"
            :language="language"
          />
          <p v-if="!newNoteFolderResolution.error" class="muted path-text">
            {{ newNoteFolderResolution.absolute || t("vaultRoot") }}
          </p>
          <p v-if="newNoteFolderResolution.error" class="error-text">
            {{ newNoteFolderResolution.error }}
          </p>
          <label class="modal-label">{{ t("noteName") }}</label>
          <input v-model="newNoteName" dir="auto" autofocus @keydown.enter="createNote" />
          <p v-if="newNoteError" class="error-text">{{ newNoteError }}</p>
          <div class="modal-actions">
            <button class="ghost-button" @click="modal = null">{{ t("cancel") }}</button>
            <button class="primary-button" @click="createNote">{{ t("create") }}</button>
          </div>
        </template>

        <template v-else-if="modal === 'new-folder'">
          <h2>{{ t("newFolder") }}</h2>
          <label class="modal-label">{{ t("destinationFolder") }}</label>
          <FolderPicker
            v-model="newFolderParentText"
            :folders="vault?.folders ?? []"
            :language="language"
          />
          <p v-if="!newFolderParentResolution.error" class="muted path-text">
            {{ newFolderParentResolution.absolute || t("vaultRoot") }}
          </p>
          <p v-if="newFolderParentResolution.error" class="error-text">
            {{ newFolderParentResolution.error }}
          </p>
          <label class="modal-label">{{ t("folderName") }}</label>
          <input
            v-model="newFolderName"
            dir="auto"
            autofocus
            @keydown.enter="createFolder"
          />
          <p v-if="newFolderError" class="error-text">{{ newFolderError }}</p>
          <div class="modal-actions">
            <button class="ghost-button" @click="modal = null">{{ t("cancel") }}</button>
            <button class="primary-button" @click="createFolder">{{ t("create") }}</button>
          </div>
        </template>

        <template v-else-if="modal === 'rename'">
          <h2>{{ t("rename") }}</h2>
          <p class="muted">
            {{ pendingRename?.isDir ? t("folderName") : t("noteName") }}
          </p>
          <input
            v-model="renameName"
            dir="auto"
            autofocus
            @keydown.enter="confirmRename"
          />
          <p v-if="dirtyAny" class="muted">{{ t("renameDirtyHint") }}</p>
          <p v-if="renameError" class="error-text">{{ renameError }}</p>
          <div class="modal-actions">
            <button
              class="ghost-button"
              @click="modal = null; pendingRename = null"
            >
              {{ t("cancel") }}
            </button>
            <button class="primary-button" @click="confirmRename">
              {{ t("rename") }}
            </button>
          </div>
        </template>

        <template v-else-if="modal === 'unsaved'">
          <h2>{{ t("unsaved") }}</h2>
          <p>{{ pendingClose?.title }}</p>
          <p class="muted">{{ t("quitHint") }}</p>
          <div class="modal-actions">
            <button class="ghost-button" @click="modal = null; pendingClose = null">{{ t("cancel") }}</button>
            <button class="ghost-button danger" @click="discardAndClose">{{ t("discardQuit") }}</button>
            <button class="primary-button" @click="savePendingClose">{{ t("save") }}</button>
          </div>
        </template>

        <template v-else-if="modal === 'purge'">
          <h2>{{ t("purgeTitle") }}</h2>
          <p>{{ pendingPurge?.name }}</p>
          <p class="muted path-text">{{ pendingPurge?.relative }}</p>
          <p class="muted">{{ t("purgeHint") }}</p>
          <div class="modal-actions">
            <button class="ghost-button" @click="modal = null; pendingPurge = null">
              {{ t("cancel") }}
            </button>
            <button class="ghost-button danger" @click="confirmPurge">
              {{ t("deleteForever") }}
            </button>
          </div>
        </template>

        <template v-else-if="modal === 'empty-trash'">
          <h2>{{ t("emptyTrashTitle") }}</h2>
          <p>{{ tFormat("emptyTrashHint", { count: trashEntries.length }) }}</p>
          <div class="modal-actions">
            <button class="ghost-button" @click="modal = null">{{ t("cancel") }}</button>
            <button class="ghost-button danger" @click="confirmEmptyTrash">
              {{ t("emptyTrash") }}
            </button>
          </div>
        </template>

        <template v-else-if="modal === 'delete'">
          <h2>
            {{ pendingDelete?.isDir ? t("deleteFolderTitle") : t("deleteNoteTitle") }}
          </h2>
          <p>{{ pendingDelete?.name }}</p>
          <p v-if="pendingDelete?.isDir" class="muted">
            {{ tFormat("deleteFolderHint", { count: pendingDeleteNoteCount }) }}
          </p>
          <template v-else>
            <p class="muted path-text">{{ pendingDelete?.note?.relative }}</p>
            <p class="muted">{{ t("deleteNoteHint") }}</p>
          </template>
          <p v-if="pendingDeleteDirty" class="error-text">{{ t("unsaved") }}</p>
          <div class="modal-actions">
            <button class="ghost-button" @click="modal = null; pendingDelete = null">
              {{ t("cancel") }}
            </button>
            <button class="ghost-button danger" @click="confirmDelete">
              {{ pendingDelete?.isDir ? t("deleteFolderAction") : t("deleteAction") }}
            </button>
          </div>
        </template>

        <template v-else-if="modal === 'close-vault'">
          <h2>{{ t("closeVault") }}</h2>
          <p>{{ tFormat("closeVaultUnsaved", { count: dirtyPaths.length }) }}</p>
          <p class="muted">{{ t("closeVaultHint") }}</p>
          <div class="modal-actions">
            <button class="ghost-button" @click="modal = null">{{ t("cancel") }}</button>
            <button class="ghost-button danger" @click="closeVaultNow">
              {{ t("discardAndCloseVault") }}
            </button>
            <button class="primary-button" @click="saveAllAndCloseVault">
              {{ t("saveAllCloseVault") }}
            </button>
          </div>
        </template>

        <template v-else-if="modal === 'close-all'">
          <h2>{{ t("closeAll") }}</h2>
          <p>{{ tFormat("closeAllUnsaved", { count: dirtyPaths.length }) }}</p>
          <p class="muted">{{ t("closeAllHint") }}</p>
          <div class="modal-actions">
            <button class="ghost-button" @click="modal = null">{{ t("cancel") }}</button>
            <button class="ghost-button danger" @click="closeAllNow">{{ t("discardAll") }}</button>
            <button class="primary-button" @click="saveAllAndCloseAll">{{ t("saveAllClose") }}</button>
          </div>
        </template>

        <template v-else-if="modal === 'quit'">
          <h2>{{ t("quitTitle") }}</h2>
          <p>{{ dirtyPaths.length }} {{ t("unsaved") }}</p>
          <p class="muted">{{ t("quitHint") }}</p>
          <div class="modal-actions">
            <button class="ghost-button" @click="modal = null">{{ t("cancel") }}</button>
            <button class="ghost-button danger" @click="discardAndQuit">{{ t("discardQuit") }}</button>
            <button class="primary-button" @click="saveAllAndQuit">{{ t("saveAllQuit") }}</button>
          </div>
        </template>

        <template v-else-if="modal === 'reset-settings'">
          <h2>{{ t("resetSettings") }}</h2>
          <p class="muted">{{ t("resetSettingsHint") }}</p>
          <div class="modal-actions">
            <button class="ghost-button" @click="modal = null">{{ t("cancel") }}</button>
            <button class="ghost-button danger" @click="resetSettings">{{ t("reset") }}</button>
          </div>
        </template>

        <template v-else-if="modal === 'updates-welcome'">
          <h2>{{ t("updateWelcomeTitle") }}</h2>
          <p class="muted">{{ t("updateWelcomeBody") }}</p>
          <div class="modal-actions">
            <button class="ghost-button" @click="declineUpdateChecks">{{ t("notNow") }}</button>
            <button class="primary-button" @click="enableUpdateChecks">{{ t("enable") }}</button>
          </div>
        </template>

        <UpdateDialog
          v-else-if="modal === 'update-available'"
          :language="language"
          :status="updateStatus"
          :version="pendingUpdateInfo?.version ?? ''"
          :notes="pendingUpdateInfo?.notes ?? ''"
          :size-label="updateSizeLabel"
          :download-label="updateDownloadLabel"
          :progress="updateProgress"
          @close="modal = null"
          @download="startUpdateDownload"
          @background="continueUpdateInBackground"
          @cancel="cancelDownload"
          @install="installDownloadedUpdate"
        />
        <RecoveryDialog
          v-else-if="modal === 'recovery'"
          :language="language"
          :count="recoveryPrompt?.entries.length ?? 0"
          @restore="restoreRecovery"
          @discard="discardRecovery"
        />

        <WhatsNewDialog
          v-else-if="modal === 'whats-new'"
          :language="language"
          :version="whatsNew?.version ?? ''"
          :notes="whatsNew?.notes ?? ''"
          @close="modal = null"
        />

        <AboutDialog
          v-else-if="modal === 'about'"
          :language="language"
          :version="appVersion"
          @close="modal = null"
          @open-link="openExternalLink"
        />
      </div>
    </div>
  </div>
</template>

