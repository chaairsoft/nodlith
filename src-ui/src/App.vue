<script setup lang="ts">
import {
  computed,
  nextTick,
  onBeforeUnmount,
  onMounted,
  reactive,
  ref,
  watch,
} from "vue";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { listen } from "@tauri-apps/api/event";
import { Channel, invoke } from "@tauri-apps/api/core";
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
import { openUrl } from "@tauri-apps/plugin-opener";
import { getVersion } from "@tauri-apps/api/app";
import { relaunch } from "@tauri-apps/plugin-process";
import MarkdownEditor from "./components/editor/MarkdownEditor.vue";
import FolderPicker from "./components/explorer/FolderPicker.vue";
import GraphView from "./components/graph/GraphView.vue";
import FolderMap from "./components/graph/FolderMap.vue";
import EmptyState from "./components/common/EmptyState.vue";
import AppTitlebar from "./components/layout/AppTitlebar.vue";
import AppSidebar from "./components/layout/AppSidebar.vue";
import StatusBar from "./components/layout/StatusBar.vue";
import InspectorPane from "./components/layout/InspectorPane.vue";
import TagsView from "./components/views/TagsView.vue";
import TrashView from "./components/views/TrashView.vue";
import SettingsView from "./components/views/SettingsView.vue";
import QuickOpenPalette from "./components/overlays/QuickOpenPalette.vue";
import ToastStack from "./components/overlays/ToastStack.vue";
import { api } from "./api";
import { formatBytes } from "./lib/format";
import { ancestorsOf, buildTree, rootDirectories } from "./lib/tree";
import type { TreeNode as TreeNodeData } from "./lib/tree";
import { pushToast, removeToast, toastDuration } from "./lib/toasts";
import {
  imageMimeType,
  normalizeRelative,
  resolveMediaRelative,
  resolvePreviewLink,
} from "./lib/links";
import { renderMarkdown } from "./lib/markdown";
import { formatReleaseNotes, updateFailure, updateIssueKey } from "./lib/update";
import { contentQueryReady } from "./lib/search";
import { restorableFolders, restorableTabs } from "./lib/session";
import { externalTabAction } from "./lib/watch";
import { resolveTheme } from "./lib/theme";
import { translate, translateFormat, type MessageKey } from "./lib/i18n";
import type {
  AppError,
  GraphData,
  Language,
  NoteContent,
  NoteMeta,
  AppView,
  FontOption,
  SearchHit,
  Recovery,
  RecoveryEntry,
  SearchMode,
  Session,
  TagGroup,
  Theme,
  ToastMessage,
  ToastTone,
  TrashEntry,
  UiSettings,
  UpdateFailureReason,
  UpdateMode,
  UpdateProgress,
  UpdateStatus,
  ViewMode,
  UnresolvedLink,
  VaultChange,
  VaultSummary,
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
const mode = ref<ViewMode>("edit");
const lastMode = ref<ViewMode>(
  localStorage.getItem("nodlith.viewMode") === "preview" ? "preview" : "edit",
);
const vault = ref<VaultSummary | null>(null);
const notes = ref<NoteMeta[]>([]);
const expanded = ref<Set<string>>(new Set());
const active = ref<NoteMeta | null>(null);
const editorRef = ref<InstanceType<typeof MarkdownEditor> | null>(null);
const tabs = ref<NoteMeta[]>([]);
const draggedTabPath = ref<string | null>(null);
const tabDropTarget = ref<string | null>(null);
const content = ref("");
const savedContent = ref("");
const modifiedMillis = ref<number | null>(null);
const truncated = ref(false);
const readOnly = ref(false);
const loading = ref(false);
const toasts = ref<ToastMessage[]>([]);
let toastCounter = 0;
const toastTimers = new Map<number, number>();
const vaultError = ref("");
const search = ref("");
const quickOpen = ref(false);
const paletteMode = ref<SearchMode>("files");
const graph = ref<GraphData>({ nodes: [], edges: [] });
const graphMode = ref<"folders" | "links">("folders");
const graphExpanded = ref<Set<string>>(new Set());
const graphView = ref<InstanceType<typeof GraphView> | null>(null);
const selectedGraphNode = ref<string | null>(null);
const backlinks = ref<NoteMeta[]>([]);
const unresolved = ref<UnresolvedLink[]>([]);
const conflict = ref(false);
const newNoteName = ref("");
const newNoteError = ref("");
const newNoteFolderText = ref("");
const explorerMenu = ref<{ node: TreeNodeData; x: number; y: number } | null>(null);
const pendingDelete = ref<TreeNodeData | null>(null);
const pendingPurge = ref<TrashEntry | null>(null);
const trashEntries = ref<TrashEntry[]>([]);
const trashLoading = ref(false);
const refreshing = ref(false);
const newFolderParentText = ref("");
const newFolderName = ref("");
const newFolderError = ref("");
const pendingRename = ref<TreeNodeData | null>(null);
const renameName = ref("");
const renameError = ref("");

const searchResults = ref<SearchHit[]>([]);
const searchLoading = ref(false);
const tagGroups = ref<TagGroup[]>([]);
const tagsLoading = ref(false);

interface BufferState {
  content: string;
  saved: string;
  modifiedMillis: number | null;
  truncated: boolean;
  readOnly: boolean;
  mode: ViewMode;
}
const buffers = reactive<Record<string, BufferState>>({});
const noteModes = reactive<Record<string, ViewMode>>({});
const modal = ref<Modal>(null);
const pendingClose = ref<NoteMeta | null>(null);
let unlistenClose: (() => void) | null = null;
let searchTimer: number | undefined;
let sessionTimer: number | undefined;
let vaultRefreshTimer: number | undefined;
let autosaveTimer: number | undefined;
let recoveryTimer: number | undefined;
let recoveryChecked = false;
let recoverySuppressed = false;
let autosaveNotified = false;
let unlistenVault: (() => void) | null = null;
let unlistenMenuAbout: (() => void) | null = null;
let unlistenMenuSettings: (() => void) | null = null;
let unlistenMenuQuit: (() => void) | null = null;
let sessionRestoring = false;

const html = computed(() => renderMarkdown(content.value));
const previewBody = ref<HTMLElement | null>(null);
const mediaUrls = new Map<string, string>();
let mediaGeneration = 0;
let mediaNotePath: string | null = null;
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
const selectedGraph = computed(() => {
  if (!selectedGraphNode.value) return null;
  const node = graph.value.nodes.find((item) => item.id === selectedGraphNode.value);
  if (!node) return null;
  const links = graph.value.edges
    .filter((edge) => edge.target === node.id)
    .map((edge) => graph.value.nodes.find((item) => item.id === edge.source))
    .filter((item): item is NonNullable<typeof item> => Boolean(item));
  return { node, backlinks: links };
});
function graphNote(id: string): NoteMeta | undefined {
  return notes.value.find((note) => note.path === id);
}

function toggleGraphFolder(path: string) {
  const next = new Set(graphExpanded.value);
  if (next.has(path)) {
    next.delete(path);
  } else {
    next.add(path);
  }
  graphExpanded.value = next;
}

function collapseGraphFolders() {
  graphExpanded.value = new Set();
}

async function revealInExplorer(note: NoteMeta) {
  const parts = note.relative.split("/");
  const next = new Set(expanded.value);
  for (let index = 0; index < parts.length - 1; index += 1) {
    next.add(parts.slice(0, index + 1).join("/"));
  }
  expanded.value = next;
  await openNote(note);
  await nextTick();
  const row = document.querySelector<HTMLElement>(
    `[data-tree-path="${CSS.escape(note.relative)}"]`,
  );
  row?.scrollIntoView({ block: "center" });
}

async function openGraphNode(id: string) {
  const note = graphNote(id);
  if (note) await openNote(note);
}

async function revealGraphNode(id: string) {
  const note = graphNote(id);
  if (note) await revealInExplorer(note);
}

const activeLines = computed(() => content.value.split("\n").length);
const activeBytes = computed(() => new TextEncoder().encode(content.value).length);
const quickResults = computed(() => paletteNotes.value.slice(0, 60));
const noteFontFamily = computed(
  () =>
    `${latinStack.value}, ${arabicStack.value}, "Noto Sans Arabic", system-ui, sans-serif`,
);

const settingsLoaded = ref(false);
const appVersion = ref("0.4.0");
const updaterSupported = ref(false);
const updateMode = ref<UpdateMode>("off");
const autosaveSeconds = ref(0);
const updatePrompted = ref(false);
const lastUpdateCheck = ref<number | null>(null);
const updateChecking = ref(false);
const updateStatus = ref<UpdateStatus>("idle");
const updateIssue = ref<UpdateFailureReason | null>(null);
const updateDetail = ref("");
const pendingUpdateInfo = ref<{
  version: string;
  notes: string;
  size: number | null;
  cached: boolean;
} | null>(null);
const whatsNew = ref<{ version: string; notes: string } | null>(null);
const updateDownloading = ref(false);
const updateBackground = ref(false);
const externalConflicts = ref<Set<string>>(new Set());
const missingTabs = ref<Set<string>>(new Set());
const dataBusy = ref(false);
const recoveryPrompt = ref<Recovery | null>(null);
const autosaveBlocked = new Set<string>();
const updateProgress = ref(0);
const updateDownloadedBytes = ref(0);
const updateTotalBytes = ref(0);
const updateBannerDismissed = ref(false);
let autoCheckTimer: number | undefined;
let settingsTimer: number | undefined;

function currentSettings(): UiSettings {
  return {
    version: 4,
    theme: theme.value,
    language: language.value,
    fontLatin: latinFontId.value,
    fontArabic: arabicFontId.value,
    sidebarOpen: sidebarOpen.value,
    sidebarWidth: sidebarWidth.value,
    inspectorOpen: inspectorOpen.value,
    inspectorWidth: inspectorWidth.value,
    viewMode: lastMode.value,
    lastVault: vault.value?.root ?? null,
    updateMode: updateMode.value,
    autosaveSeconds: autosaveSeconds.value,
    updatePrompted: updatePrompted.value,
    lastUpdateCheck: lastUpdateCheck.value,
  };
}

function applySettings(settings: UiSettings) {
  theme.value = settings.theme;
  language.value = settings.language;
  latinFontId.value = settings.fontLatin;
  arabicFontId.value = settings.fontArabic;
  sidebarOpen.value = settings.sidebarOpen;
  sidebarWidth.value = settings.sidebarWidth;
  inspectorOpen.value = settings.inspectorOpen;
  inspectorWidth.value = settings.inspectorWidth;
  lastMode.value = settings.viewMode === "preview" ? "preview" : "edit";
  updateMode.value = settings.updateMode;
  autosaveSeconds.value = settings.autosaveSeconds ?? 0;
  updatePrompted.value = settings.updatePrompted;
  lastUpdateCheck.value = settings.lastUpdateCheck;
}

async function saveSettingsNow() {
  if (!isTauriRuntime()) return;
  try {
    await api.writeSettings(currentSettings());
  } catch (error) {
    setNotice(errorMessage(error), "error");
  }
}

function currentSession(): Session {
  const modes: Record<string, ViewMode> = {};
  for (const tab of tabs.value) {
    modes[tab.relative] =
      noteModes[tab.path] ??
      (tab.path === active.value?.path ? mode.value : lastMode.value);
  }

  return {
    version: 1,
    tabs: tabs.value.map((tab) => tab.relative),
    active: active.value?.relative ?? null,
    modes,
    expanded: [...expanded.value],
  };
}

async function saveSessionNow() {
  if (!isTauriRuntime() || !vault.value) return;
  try {
    await api.writeSession(currentSession());
  } catch {
    // A lost session is not worth interrupting the user.
  }
}

function scheduleSessionSave() {
  if (!isTauriRuntime() || !vault.value || sessionRestoring) return;
  if (sessionTimer) window.clearTimeout(sessionTimer);
  sessionTimer = window.setTimeout(() => {
    sessionTimer = undefined;
    void saveSessionNow();
  }, 600);
}

/**
 * Restore the tabs, active note, per-tab mode, and expanded folders saved for
 * this vault. Returns false when there is nothing to restore.
 */
async function restoreSession(): Promise<boolean> {
  if (!isTauriRuntime()) return false;

  let session: Session | null = null;
  try {
    session = await api.readSession();
  } catch {
    return false;
  }
  if (!session) return false;

  const notesToOpen = restorableTabs(session, notes.value);
  if (notesToOpen.length === 0) return false;

  sessionRestoring = true;
  try {
    const folders = restorableFolders(session, vault.value?.folders ?? []);
    if (folders.length > 0) expanded.value = new Set(folders);

    for (const note of notesToOpen) {
      const restoredMode = session.modes[note.relative];
      if (restoredMode) noteModes[note.path] = restoredMode;
    }
    for (const note of notesToOpen) {
      await openNote(note);
    }
    const activeNote = notesToOpen.find((note) => note.relative === session.active);
    if (activeNote) await openNote(activeNote);
  } finally {
    sessionRestoring = false;
  }

  return true;
}

function cancelAutoCheck() {
  if (autoCheckTimer !== undefined) {
    window.clearTimeout(autoCheckTimer);
    autoCheckTimer = undefined;
  }
}

function scheduleAutoCheck(delay = 10_000) {
  cancelAutoCheck();
  if (updateMode.value !== "auto" || !updaterSupported.value) return;
  const day = 24 * 60 * 60 * 1000;
  if (lastUpdateCheck.value && Date.now() - lastUpdateCheck.value < day) return;
  autoCheckTimer = window.setTimeout(() => {
    autoCheckTimer = undefined;
    void checkForUpdates(false);
  }, delay);
}

/** Show the release notes once after an update, then forget them. */
function revealWhatsNew() {
  const raw = localStorage.getItem("nodlith.whatsNew");
  if (!raw) return;
  localStorage.removeItem("nodlith.whatsNew");
  try {
    const data = JSON.parse(raw) as { version?: unknown; notes?: unknown };
    if (
      typeof data.version === "string" &&
      data.version === appVersion.value &&
      typeof data.notes === "string" &&
      data.notes.trim()
    ) {
      whatsNew.value = { version: data.version, notes: data.notes };
      modal.value = "whats-new";
    }
  } catch {
    // A stale or corrupted marker is not worth a message.
  }
}

async function initUpdater() {
  if (!isTauriRuntime()) return;
  try {
    appVersion.value = await getVersion();
  } catch {
    // Keep the compiled-in fallback.
  }
  revealWhatsNew();
  try {
    updaterSupported.value = await api.updaterReady();
  } catch {
    updaterSupported.value = false;
  }
  if (import.meta.env.DEV) {
    updaterSupported.value = false;
    updateStatus.value = "disabled";
    return;
  }
  if (!updaterSupported.value) {
    updateStatus.value = "disabled";
    return;
  }
  if (!updatePrompted.value) {
    modal.value = "updates-welcome";
    return;
  }
  if (updateMode.value === "auto") scheduleAutoCheck();
}

function setAutosaveSeconds(seconds: number) {
  autosaveSeconds.value = Math.max(0, Math.min(3600, Math.round(seconds)));
  scheduleSettingsSave();
}

function setUpdateMode(mode: UpdateMode) {
  updateMode.value = mode;
  updatePrompted.value = true;
  scheduleSettingsSave();
  if (mode === "auto") scheduleAutoCheck(2000);
  else cancelAutoCheck();
}

function enableUpdateChecks() {
  setUpdateMode("auto");
  modal.value = null;
}

function declineUpdateChecks() {
  setUpdateMode("off");
  modal.value = null;
}

async function checkForUpdates(manual = false, showDialog = true) {
  if (
    updateStatus.value === "downloading" ||
    updateStatus.value === "ready" ||
    updateStatus.value === "installing"
  ) {
    return;
  }
  if (!updaterSupported.value) {
    if (manual) setNotice(t("updatesUnavailable"), "warning");
    return;
  }
  if (updateChecking.value) return;
  updateChecking.value = true;
  updateStatus.value = "checking";
  try {
    const result = await api.checkUpdate();
    lastUpdateCheck.value = Date.now();
    scheduleSettingsSave();
    updateIssue.value = null;
    updateDetail.value = "";
    if (result.status === "unpublished") {
      // Only prereleases are published, so `releases/latest` has no manifest.
      updateStatus.value = "unpublished";
      if (manual) setNotice(t("updatesUnpublished"), "warning");
      return;
    }
    if (result.status === "current") {
      updateStatus.value = "current";
      pendingUpdateInfo.value = null;
      updateTotalBytes.value = 0;
      updateDownloadedBytes.value = 0;
      if (manual) setNotice(t("upToDate"), "success");
      return;
    }
    pendingUpdateInfo.value = {
      version: result.version,
      notes: result.notes,
      size: result.size,
      cached: result.cached,
    };
    if (result.cached) {
      updateStatus.value = "ready";
      updateTotalBytes.value = result.size ?? 0;
      updateDownloadedBytes.value = result.size ?? 0;
      updateBannerDismissed.value = false;
    } else {
      updateStatus.value = "available";
    }
    if (showDialog) modal.value = "update-available";
  } catch (error) {
    const failed = updateFailure(error);
    updateIssue.value = failed.reason;
    updateDetail.value = failed.detail;
    updateStatus.value = "error";
    if (manual) setNotice(t(updateIssueKey(failed.reason)), "error");
  } finally {
    updateChecking.value = false;
  }
}

const updateBadge = computed(() => {
  if (updateStatus.value === "downloading") {
    return tFormat("updateBadgeDownloading", { percent: updateProgress.value });
  }
  if (updateStatus.value === "ready") return t("updateReadyBadge");
  return "";
});

const updateSizeLabel = computed(() => {
  const bytes =
    updateTotalBytes.value ||
    updateDownloadedBytes.value ||
    pendingUpdateInfo.value?.size ||
    0;
  return bytes > 0 ? formatBytes(bytes) : "";
});

const updateDownloadLabel = computed(() => {
  if (updateDownloadedBytes.value === 0) return t("preparingDownload");
  const downloaded = formatBytes(updateDownloadedBytes.value);
  if (updateTotalBytes.value > 0) {
    return tFormat("downloadingUpdateBytes", {
      downloaded,
      total: formatBytes(updateTotalBytes.value),
      percent: updateProgress.value,
    });
  }
  return tFormat("downloadingUpdateUnknown", { downloaded });
});

function openUpdateDialog() {
  if (
    updateStatus.value === "available" ||
    updateStatus.value === "downloading" ||
    updateStatus.value === "ready"
  ) {
    modal.value = "update-available";
  }
}

function continueUpdateInBackground() {
  updateBackground.value = true;
  modal.value = null;
}

/** Download the update and keep the verified package for installation. */
async function startUpdateDownload() {
  if (!pendingUpdateInfo.value || updateStatus.value === "downloading") return;
  if (dirtyPaths.value.length > 0 && !(await saveAllBuffers())) return;

  updateBackground.value = false;
  updateStatus.value = "downloading";
  updateDownloading.value = true;
  updateProgress.value = 0;
  updateDownloadedBytes.value = 0;
  updateTotalBytes.value = 0;
  updateBannerDismissed.value = false;

  let downloaded = 0;
  let total = 0;
  const channel = new Channel<UpdateProgress>();
  channel.onmessage = (event) => {
    if (event.event === "started") {
      downloaded = 0;
      total = event.contentLength ?? 0;
      updateProgress.value = 0;
      updateDownloadedBytes.value = 0;
      updateTotalBytes.value = total;
    } else if (event.event === "progress") {
      downloaded += event.chunkLength;
      updateDownloadedBytes.value = downloaded;
      if (total > 0) {
        updateProgress.value = Math.min(99, Math.round((downloaded / total) * 100));
      }
    } else {
      updateProgress.value = 100;
      if (total > 0) updateDownloadedBytes.value = total;
    }
  };

  try {
    await api.downloadUpdate(channel);
    updateStatus.value = "ready";
    updateBannerDismissed.value = false;
    if (!updateBackground.value) {
      modal.value = "update-available";
    }
  } catch (error) {
    const failed = updateFailure(error);
    if (failed.reason === "cancelled") {
      updateStatus.value = "idle";
      pendingUpdateInfo.value = null;
      updateBackground.value = false;
      updateDownloadedBytes.value = 0;
      updateTotalBytes.value = 0;
      setNotice(t("updateCancelled"), "warning");
      void checkForUpdates(false, false);
      return;
    }
    updateIssue.value = failed.reason;
    updateDetail.value = failed.detail;
    updateStatus.value = "error";
    setNotice(t("updatesDownloadFailed"), "error");
  } finally {
    updateDownloading.value = false;
  }
}

async function cancelDownload() {
  try {
    await api.cancelUpdate();
  } catch {
    // The download command reports the cancellation; nothing else to do.
  }
}

async function installDownloadedUpdate() {
  // An update relaunches the app, so it must not carry unsaved work away.
  if (dirtyPaths.value.length > 0 && !(await saveAllBuffers())) return;
  await saveSessionNow();
  await saveRecoveryNow();
  await saveSettingsNow();
  if (pendingUpdateInfo.value) {
    localStorage.setItem(
      "nodlith.whatsNew",
      JSON.stringify({
        version: pendingUpdateInfo.value.version,
        notes: pendingUpdateInfo.value.notes,
      }),
    );
  }
  updateStatus.value = "installing";
  try {
    await api.installDownloaded();
    await relaunch();
  } catch (error) {
    const failed = updateFailure(error);
    updateIssue.value = failed.reason;
    updateDetail.value = failed.detail;
    updateStatus.value = "error";
    setNotice(t("updatesDownloadFailed"), "error");
  }
}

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

async function reloadTabFromDisk(tab: NoteMeta) {
  const buffer = buffers[tab.path];
  if (!buffer) return;
  try {
    const loaded = await api.readNote(tab.path);
    buffer.content = loaded.content;
    buffer.saved = loaded.content;
    buffer.modifiedMillis = loaded.modifiedMillis;
    buffer.truncated = loaded.truncated;
    buffer.readOnly = loaded.readOnly;
    if (active.value?.path === tab.path) {
      content.value = loaded.content;
      savedContent.value = loaded.content;
      modifiedMillis.value = loaded.modifiedMillis;
      truncated.value = loaded.truncated;
      readOnly.value = loaded.readOnly;
      if (loaded.readOnly) mode.value = "preview";
    }
  } catch {
    // The file may have vanished between the event and the read.
  }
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

const activeExternal = computed<"conflict" | "missing" | null>(() => {
  const note = active.value;
  if (!note) return null;
  if (missingTabs.value.has(note.path)) return "missing";
  if (externalConflicts.value.has(note.path)) return "conflict";
  return null;
});

function reloadActiveFromDisk() {
  const note = active.value;
  if (!note) return;
  externalConflicts.value = markTab(externalConflicts.value, note.path, false);
  autosaveBlocked.delete(note.path);
  void reloadTabFromDisk(note);
}

async function keepMyVersion() {
  const note = active.value;
  if (!note) return;
  const saved = await save(true);
  if (saved) {
    externalConflicts.value = markTab(externalConflicts.value, note.path, false);
    autosaveBlocked.delete(note.path);
  }
}

function keepEditingMissing() {
  const note = active.value;
  if (!note) return;
  missingTabs.value = markTab(missingTabs.value, note.path, false);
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

function scheduleSettingsSave() {
  if (!settingsLoaded.value || !isTauriRuntime()) return;
  if (settingsTimer) window.clearTimeout(settingsTimer);
  settingsTimer = window.setTimeout(() => {
    settingsTimer = undefined;
    void saveSettingsNow();
  }, 300);
}

async function loadSettings() {
  if (!isTauriRuntime()) {
    settingsLoaded.value = true;
    return;
  }
  try {
    const stored = await api.readSettings();
    if (stored) {
      applySettings(stored);
    } else {
      // First Tauri launch: write the values restored from localStorage so the
      // Rust-side file becomes the source of truth from now on.
      await saveSettingsNow();
    }
  } catch (error) {
    setNotice(errorMessage(error), "error");
  } finally {
    settingsLoaded.value = true;
  }
}

function dismissToast(id: number) {
  const timer = toastTimers.get(id);
  if (timer !== undefined) window.clearTimeout(timer);
  toastTimers.delete(id);
  toasts.value = removeToast(toasts.value, id);
}

function setNotice(message: string, tone: ToastTone = "info") {
  if (!message) return;
  const id = ++toastCounter;
  const { toasts: next, dropped } = pushToast(toasts.value, {
    id,
    message,
    tone,
  });
  for (const toast of dropped) {
    const timer = toastTimers.get(toast.id);
    if (timer !== undefined) window.clearTimeout(timer);
    toastTimers.delete(toast.id);
  }
  toasts.value = next;
  toastTimers.set(
    id,
    window.setTimeout(() => dismissToast(id), toastDuration(tone)),
  );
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
    recoverySuppressed = false;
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

async function openNote(note: NoteMeta) {
  try {
    let buffer = buffers[note.path];
    if (!buffer) {
      const loaded: NoteContent = await api.readNote(note.path);
      buffer = {
        content: loaded.content,
        saved: loaded.content,
        modifiedMillis: loaded.modifiedMillis,
        truncated: loaded.truncated,
        readOnly: loaded.readOnly,
        mode: loaded.readOnly
          ? "preview"
          : (noteModes[note.path] ?? lastMode.value),
      };
      buffers[note.path] = buffer;
    }
    active.value = note;
    content.value = buffer.content;
    savedContent.value = buffer.saved;
    modifiedMillis.value = buffer.modifiedMillis;
    truncated.value = buffer.truncated;
    readOnly.value = buffer.readOnly;
    mode.value = buffer.readOnly ? "preview" : buffer.mode;
    conflict.value = false;
    view.value = "notes";
    if (!tabs.value.some((tab) => tab.path === note.path)) {
      tabs.value.push(note);
    }
    backlinks.value = await api.backlinks(note.path);
    unresolved.value = await api.unresolvedLinks(note.path);
  } catch (error) {
    setNotice(errorMessage(error), "error");
  }
}

function releaseMediaUrls() {
  for (const url of mediaUrls.values()) URL.revokeObjectURL(url);
  mediaUrls.clear();
}

/**
 * Turn vault-relative `<img src>` values into object URLs by reading the bytes
 * through the Rust command. Markdown is untrusted note content, so the backend
 * resolves every path inside the open vault and the renderer only rewrites
 * sources that stayed relative.
 */
async function hydratePreviewMedia() {
  if (!isTauriRuntime()) return;
  const note = active.value;
  const body = previewBody.value;
  if (!note || !body) return;
  if (mode.value === "edit" && !readOnly.value) return;

  if (mediaNotePath !== note.path) {
    mediaNotePath = note.path;
    releaseMediaUrls();
  }

  const generation = ++mediaGeneration;
  for (const image of body.querySelectorAll<HTMLImageElement>("img")) {
    const relative = resolveMediaRelative(
      note.relative,
      image.getAttribute("src") ?? "",
    );
    if (!relative) continue;

    const absolute = absoluteVaultPath(relative);
    const cached = mediaUrls.get(absolute);
    if (cached) {
      image.src = cached;
      continue;
    }

    try {
      const bytes = await api.readMedia(absolute);
      if (generation !== mediaGeneration || !image.isConnected) return;
      const url = URL.createObjectURL(
        new Blob([bytes], { type: imageMimeType(relative) }),
      );
      mediaUrls.set(absolute, url);
      image.src = url;
    } catch {
      if (generation !== mediaGeneration) return;
      image.classList.add("media-missing");
      image.title = t("imageMissing");
    }
  }
}

watch(
  [html, mode, () => active.value?.path],
  () => {
    if (!active.value) {
      mediaNotePath = null;
      releaseMediaUrls();
      return;
    }
    void hydratePreviewMedia();
  },
  { flush: "post" },
);

async function openExternalLink(href: string) {
  if (isTauriRuntime()) {
    try {
      await openUrl(href);
    } catch {
      setNotice(t("linkOpenFailed"), "error");
    }
    return;
  }
  window.open(href, "_blank", "noopener,noreferrer");
}

function scrollToHeading(heading: string) {
  const body = previewBody.value;
  const wanted = heading.trim().toLowerCase();
  if (!body || !wanted) return;
  const headings = body.querySelectorAll<HTMLElement>("h1, h2, h3, h4, h5, h6");
  for (const element of headings) {
    if ((element.textContent ?? "").trim().toLowerCase() === wanted) {
      element.scrollIntoView({ block: "start", behavior: "smooth" });
      return;
    }
  }
}

async function openNoteAt(note: NoteMeta, heading: string) {
  await openNote(note);
  if (heading) {
    await nextTick();
    scrollToHeading(heading);
  }
}

/**
 * Resolve clicks on rendered Markdown: wiki links, links to other notes, and
 * external URLs. The preview is untrusted note content, so every click is
 * intercepted and only known link kinds are followed.
 */
async function onPreviewClick(event: MouseEvent) {
  const anchor = (event.target as Element | null)?.closest("a");
  if (!anchor) return;

  const wiki = anchor.getAttribute("data-wikilink");
  const href = anchor.getAttribute("href") ?? "";
  if (!wiki && !href) return;
  event.preventDefault();
  event.stopPropagation();

  const action = resolvePreviewLink(
    href,
    wiki,
    active.value?.relative ?? "",
    notes.value,
  );

  switch (action.kind) {
    case "blocked":
      setNotice(t("linkBlocked"), "warning");
      return;
    case "external":
      await openExternalLink(action.href);
      return;
    case "heading":
      scrollToHeading(action.heading);
      return;
    case "unresolved":
      setNotice(tFormat("linkUnresolved", { target: action.target }), "warning");
      return;
    case "note":
      if (action.ambiguous) {
        setNotice(
          tFormat("linkAmbiguous", { target: action.note.title }),
          "info",
        );
      }
      await openNoteAt(action.note, action.heading);
      return;
  }
}

function toggleMode() {
  if (!active.value || readOnly.value) return;
  const next = mode.value === "edit" ? "preview" : "edit";
  mode.value = next;
  lastMode.value = next;
  noteModes[active.value.path] = next;
  const buffer = buffers[active.value.path];
  if (buffer) buffer.mode = next;
}

watch(content, (value) => {
  if (active.value && buffers[active.value.path]) {
    buffers[active.value.path].content = value;
  }
});

async function saveBuffer(path: string, force = false): Promise<boolean> {
  const buffer = buffers[path];
  if (!buffer || buffer.readOnly) return false;

  const saved = await api.saveNote(path, buffer.content, buffer.modifiedMillis, force);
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

async function save(force = false): Promise<boolean> {
  if (!active.value || readOnly.value) return false;
  try {
    await saveBuffer(active.value.path, force);
    setNotice(t("saved"), "success");
    if (pendingClose.value?.path === active.value.path) {
      const note = pendingClose.value;
      pendingClose.value = null;
      modal.value = null;
      closeTabNow(note);
    }
    scheduleRecoverySave();
    return true;
  } catch (error) {
    const err = error as AppError;
    if (err?.kind === "writeConflict") {
      conflict.value = true;
    }
    setNotice(errorMessage(error), "error");
    return false;
  }
}

async function saveAllBuffers(): Promise<boolean> {
  for (const path of dirtyPaths.value) {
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
      setNotice(errorMessage(error), "error");
      return false;
    }
  }
  return true;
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

function closeTabNow(note: NoteMeta) {
  delete buffers[note.path];
  tabs.value = tabs.value.filter((tab) => tab.path !== note.path);
  if (active.value?.path === note.path) {
    active.value = null;
    content.value = "";
    savedContent.value = "";
    const next = tabs.value[tabs.value.length - 1];
    if (next) void openNote(next);
  }
}

async function createNote() {
  const name = newNoteName.value.trim();
  if (!name) return;
  const folder = resolveFolderInput(newNoteFolderText.value);
  if (folder.error || !folder.absolute) {
    newNoteError.value = folder.error ?? t("folderMissing");
    return;
  }
  try {
    const saved = await api.createNote(name, folder.absolute);
    modal.value = null;
    newNoteName.value = "";
    newNoteError.value = "";
    newNoteFolderText.value = "";
    await refreshVault();
    expandTo(folder.relative);
    const note = notes.value.find((item) => item.path === saved.path);
    if (note) await openNote(note);
  } catch (error) {
    newNoteError.value = errorMessage(error);
  }
}

async function createFolder() {
  const name = newFolderName.value.trim();
  if (!name) return;
  const parent = resolveFolderInput(newFolderParentText.value);
  if (parent.error || !parent.absolute) {
    newFolderError.value = parent.error ?? t("folderMissing");
    return;
  }
  try {
    const created = await api.createFolder(parent.absolute, name);
    modal.value = null;
    newFolderName.value = "";
    newFolderError.value = "";
    newFolderParentText.value = "";
    await refreshVault();
    expandTo(vaultRelative(created));
    setNotice(t("folderCreated"), "success");
  } catch (error) {
    newFolderError.value = errorMessage(error);
  }
}

async function showGraph() {
  view.value = "graph";
  try {
    graph.value = await api.graph();
  } catch (error) {
    setNotice(errorMessage(error), "error");
  }
}

function closeTab(note: NoteMeta) {
  const buffer = buffers[note.path];
  if (buffer && buffer.content !== buffer.saved) {
    pendingClose.value = note;
    modal.value = "unsaved";
    return;
  }
  closeTabNow(note);
}

async function savePendingClose() {
  const note = pendingClose.value;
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
    pendingClose.value = null;
    modal.value = null;
  } catch (error) {
    setNotice(errorMessage(error), "error");
  }
}

function discardAndClose() {
  if (pendingClose.value) {
    closeTabNow(pendingClose.value);
    pendingClose.value = null;
  }
  modal.value = null;
}

function openSearchHit(hit: SearchHit) {
  const note = notes.value.find((item) => item.path === hit.path);
  if (note) void openNote(note);
}

let searchRequest = 0;

/** Search note bodies. Only runs for the content mode of quick open. */
async function runSearch() {
  const query = search.value.trim();
  if (!vault.value || !contentQueryReady(query)) {
    searchResults.value = [];
    searchLoading.value = false;
    return;
  }
  const request = ++searchRequest;
  searchLoading.value = true;
  try {
    const hits = await api.search(query);
    // Ignore a slow response that a newer query already replaced.
    if (request === searchRequest) searchResults.value = hits;
  } catch (error) {
    if (request === searchRequest) setNotice(errorMessage(error), "error");
  } finally {
    if (request === searchRequest) searchLoading.value = false;
  }
}

async function showTags() {
  view.value = "tags";
  tagsLoading.value = true;
  try {
    tagGroups.value = await api.tags();
  } catch (error) {
    setNotice(errorMessage(error), "error");
  } finally {
    tagsLoading.value = false;
  }
}

async function showTrash() {
  view.value = "trash";
  await loadTrash();
}

async function loadTrash() {
  if (!vault.value) {
    trashEntries.value = [];
    return;
  }
  trashLoading.value = true;
  try {
    trashEntries.value = await api.listTrash();
  } catch (error) {
    setNotice(errorMessage(error), "error");
  } finally {
    trashLoading.value = false;
  }
}



async function restoreEntry(entry: TrashEntry) {
  try {
    const restored = await api.restoreTrash(entry.id);
    await refreshVault();
    await loadTrash();
    setNotice(
      tFormat("restoredTo", {
        path: vaultRelative(restored) || restored,
      }),
      "success",
    );
    const note = notes.value.find((item) => item.path === restored);
    if (note) await openNote(note);
  } catch (error) {
    setNotice(errorMessage(error), "error");
  }
}

function requestPurge(entry: TrashEntry) {
  pendingPurge.value = entry;
  modal.value = "purge";
}

async function confirmPurge() {
  const entry = pendingPurge.value;
  if (!entry) return;
  try {
    await api.purgeTrash(entry.id);
    pendingPurge.value = null;
    modal.value = null;
    await loadTrash();
  } catch (error) {
    setNotice(errorMessage(error), "error");
  }
}

function requestEmptyTrash() {
  if (trashEntries.value.length > 0) {
    modal.value = "empty-trash";
  }
}

async function confirmEmptyTrash() {
  try {
    const count = await api.emptyTrash();
    modal.value = null;
    trashEntries.value = [];
    setNotice(tFormat("trashEmptied", { count }), "success");
  } catch (error) {
    setNotice(errorMessage(error), "error");
  }
}

function toggleLanguage() {
  language.value = language.value === "ar" ? "en" : "ar";
}

function toggleTheme() {
  theme.value = effectiveTheme.value === "dark" ? "light" : "dark";
}

function relativeParent(relative: string): string {
  const slash = relative.lastIndexOf("/");
  return slash === -1 ? "" : relative.slice(0, slash);
}

function defaultFolderText(): string {
  return active.value ? relativeParent(active.value.relative) : "";
}

function folderInputToRelative(value: string): string {
  const trimmed = value.trim();
  if (!trimmed) return "";
  if (vault.value && trimmed.startsWith(vault.value.root)) {
    return normalizeRelative(vaultRelative(trimmed));
  }
  return normalizeRelative(trimmed);
}

function folderText(value: string | null): string {
  return value ? folderInputToRelative(value) : defaultFolderText();
}

interface FolderResolution {
  relative: string;
  absolute: string | null;
  error: string | null;
}

function resolveFolderInput(value: string): FolderResolution {
  if (!vault.value) {
    return { relative: "", absolute: null, error: t("noVault") };
  }
  const relative = folderInputToRelative(value);
  if (!relative) {
    return { relative: "", absolute: vault.value.root, error: null };
  }
  const match = vault.value.folders.find(
    (folder) => folder.toLowerCase() === relative.toLowerCase(),
  );
  if (!match) {
    return { relative, absolute: null, error: t("folderMissing") };
  }
  return { relative: match, absolute: absoluteVaultPath(match), error: null };
}

function expandTo(relative: string) {
  if (!relative) return;
  const next = new Set(expanded.value);
  const parts = relative.split("/");
  for (let index = 1; index <= parts.length; index += 1) {
    next.add(parts.slice(0, index).join("/"));
  }
  expanded.value = next;
}

function openNewNoteIn(folder: string | null) {
  newNoteName.value = "";
  newNoteError.value = "";
  newNoteFolderText.value = folderText(folder);
  modal.value = "new-note";
}

function openNewNote() {
  openNewNoteIn(null);
}

function openNewFolder(parent: string | null) {
  newFolderParentText.value = folderText(parent);
  newFolderName.value = "";
  newFolderError.value = "";
  modal.value = "new-folder";
}

function absoluteVaultPath(relative: string): string {
  if (!vault.value || !relative) return relative;
  const separator = vault.value.root.includes("\\") ? "\\" : "/";
  const root = vault.value.root.replace(/[/\\]+$/, "");
  return `${root}${separator}${relative.split("/").join(separator)}`;
}

function vaultRelative(path: string | null): string {
  if (!vault.value || !path) return "";
  if (path === vault.value.root) return "";
  const relative = path.startsWith(vault.value.root)
    ? path.slice(vault.value.root.length)
    : path;
  return relative.replace(/^[/\\]/, "").split("\\").join("/");
}

const newNoteFolderResolution = computed(() =>
  resolveFolderInput(newNoteFolderText.value),
);
const contextMenuStyle = computed(() => {
  const menu = explorerMenu.value;
  if (!menu) return {};
  const width = 220;
  const height = 245;
  const left = Math.max(8, Math.min(menu.x, window.innerWidth - width - 8));
  const top = Math.max(8, Math.min(menu.y, window.innerHeight - height - 8));
  return { left: `${left}px`, top: `${top}px` };
});
const newFolderParentResolution = computed(() =>
  resolveFolderInput(newFolderParentText.value),
);
const pendingDeleteDirty = computed(() => {
  const node = pendingDelete.value;
  if (!node) return false;
  if (node.note) {
    const buffer = buffers[node.note.path];
    return Boolean(buffer && buffer.content !== buffer.saved);
  }
  if (!node.isDir) return false;
  const prefix = absoluteVaultPath(node.path);
  const separator = prefix.includes("\\") ? "\\" : "/";
  return Object.keys(buffers).some((path) => {
    if (path !== prefix && !path.startsWith(`${prefix}${separator}`)) return false;
    const buffer = buffers[path];
    return buffer.content !== buffer.saved;
  });
});
const pendingDeleteNoteCount = computed(() => {
  const node = pendingDelete.value;
  if (!node) return 0;
  if (!node.isDir) return node.note ? 1 : 0;
  const prefix = `${node.path}/`;
  return notes.value.filter((note) => note.relative === node.path || note.relative.startsWith(prefix)).length;
});

function openExplorerMenu(payload: { node: TreeNodeData; x: number; y: number }) {
  explorerMenu.value = payload;
}

function closeExplorerMenu() {
  explorerMenu.value = null;
}

async function moveNodeOn(payload: {
  source: TreeNodeData;
  target: TreeNodeData;
}) {
  const { source, target } = payload;
  if (!target.isDir || source.path === target.path) return;
  if (source.isDir && target.path.startsWith(`${source.path}/`)) {
    setNotice(t("invalidMove"), "warning");
    return;
  }
  const oldPath = source.note?.path ?? absoluteVaultPath(source.path);
  const destination = absoluteVaultPath(target.path);
  if (parentDirectory(oldPath) === destination) return;
  await moveEntryTo(oldPath, destination, source.isDir, target.path);
}

async function moveNodeToRoot(source: TreeNodeData) {
  if (!vault.value) return;
  const oldPath = source.note?.path ?? absoluteVaultPath(source.path);
  const destination = vault.value.root;
  if (parentDirectory(oldPath) === destination) return;
  await moveEntryTo(oldPath, destination, source.isDir, "");
}

async function moveEntryTo(
  oldPath: string,
  destination: string,
  isDir: boolean,
  destinationRelative: string,
) {
  if (dirtyAny.value && !(await saveAllBuffers())) return;
  try {
    const newPath = await api.moveEntry(oldPath, destination);
    remapOpenEntries(oldPath, newPath, isDir);
    if (destinationRelative) {
      expanded.value = new Set([...expanded.value, destinationRelative]);
    }
    await refreshVault();
    await reloadOpenBuffers();
    setNotice(tFormat("movedTo", { path: vaultRelative(newPath) || newPath }), "success");
  } catch (error) {
    setNotice(errorMessage(error), "error");
  }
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

function parentDirectory(path: string): string {
  const index = Math.max(path.lastIndexOf("/"), path.lastIndexOf("\\"));
  return index > 0 ? path.slice(0, index) : path;
}

function menuNewNote() {
  const node = explorerMenu.value?.node;
  if (!node) return;
  const folder = node.isDir
    ? absoluteVaultPath(node.path)
    : node.note
      ? parentDirectory(node.note.path)
      : absoluteVaultPath(parentDirectory(node.path));
  closeExplorerMenu();
  openNewNoteIn(folder);
}

function menuNewFolder() {
  const node = explorerMenu.value?.node;
  if (!node) return;
  const folder = node.isDir
    ? absoluteVaultPath(node.path)
    : node.note
      ? parentDirectory(node.note.path)
      : absoluteVaultPath(parentDirectory(node.path));
  closeExplorerMenu();
  openNewFolder(folder);
}

async function menuOpenLocation() {
  const node = explorerMenu.value?.node;
  closeExplorerMenu();
  if (!node) return;
  try {
    await api.openLocation(node.note?.path ?? absoluteVaultPath(node.path));
  } catch (error) {
    setNotice(errorMessage(error), "error");
  }
}

async function menuCopyPath() {
  const node = explorerMenu.value?.node;
  closeExplorerMenu();
  if (!node) return;
  const path = node.note?.path ?? absoluteVaultPath(node.path);
  try {
    await navigator.clipboard.writeText(path);
    setNotice(t("pathCopied"), "success");
  } catch {
    const area = document.createElement("textarea");
    area.value = path;
    area.style.position = "fixed";
    area.style.opacity = "0";
    document.body.append(area);
    area.select();
    const copied = document.execCommand("copy");
    area.remove();
    setNotice(copied ? t("pathCopied") : t("copyFailed"), copied ? "success" : "error");
  }
}

function menuDelete() {
  const node = explorerMenu.value?.node;
  closeExplorerMenu();
  if (!node) return;
  pendingDelete.value = node;
  modal.value = "delete";
}

function menuRename() {
  const node = explorerMenu.value?.node;
  closeExplorerMenu();
  if (!node) return;
  pendingRename.value = node;
  renameName.value = node.name;
  renameError.value = "";
  modal.value = "rename";
}

function forgetEntry(path: string) {
  delete buffers[path];
  tabs.value = tabs.value.filter((tab) => tab.path !== path);
  if (active.value?.path !== path) return;
  active.value = null;
  content.value = "";
  savedContent.value = "";
  modifiedMillis.value = null;
  truncated.value = false;
  readOnly.value = false;
  conflict.value = false;
  backlinks.value = [];
  unresolved.value = [];
  const next = tabs.value[tabs.value.length - 1];
  if (next) void openNote(next);
}

function forgetPrefix(prefix: string) {
  const separator = prefix.includes("\\") ? "\\" : "/";
  const affected = new Set(
    tabs.value
      .filter(
        (tab) => tab.path === prefix || tab.path.startsWith(`${prefix}${separator}`),
      )
      .map((tab) => tab.path),
  );
  if (affected.size === 0) return;

  for (const path of affected) delete buffers[path];
  tabs.value = tabs.value.filter((tab) => !affected.has(tab.path));

  if (active.value && affected.has(active.value.path)) {
    active.value = null;
    content.value = "";
    savedContent.value = "";
    modifiedMillis.value = null;
    truncated.value = false;
    readOnly.value = false;
    conflict.value = false;
    backlinks.value = [];
    unresolved.value = [];
    const next = tabs.value[tabs.value.length - 1];
    if (next) void openNote(next);
  }
}

async function refreshVault(keepMissing = false) {
  const root = vault.value?.root;
  if (!root || refreshing.value) return;
  refreshing.value = true;
  try {
    const summary = await api.openVault(root);
    vault.value = summary;
    notes.value = summary.notes;

    const existing = new Set(summary.notes.map((note) => note.path));
    let removed = 0;
    let removedDirty = false;
    for (const tab of [...tabs.value]) {
      if (existing.has(tab.path)) continue;
      const buffer = buffers[tab.path];
      if (buffer && buffer.content !== buffer.saved) {
        removedDirty = true;
        continue;
      }
      if (keepMissing) {
        // The watcher marks the tab as missing and lets the user decide.
        continue;
      }
      forgetEntry(tab.path);
      removed += 1;
    }

    if (!keepMissing && removedDirty) {
      setNotice(t("refreshRemovedDirty"), "warning");
    } else if (!keepMissing && removed > 0) {
      setNotice(tFormat("refreshRemoved", { count: removed }));
    }
  } catch (error) {
    setNotice(errorMessage(error), "error");
  } finally {
    refreshing.value = false;
  }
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

async function confirmDelete() {
  const node = pendingDelete.value;
  if (!node) return;
  try {
    if (node.isDir) {
      const target = absoluteVaultPath(node.path);
      await api.trashFolder(target);
      forgetPrefix(target);
    } else if (node.note) {
      await api.trashNote(node.note.path);
      forgetEntry(node.note.path);
    } else {
      return;
    }
    pendingDelete.value = null;
    modal.value = null;
    await refreshVault();
    if (view.value === "trash") await loadTrash();
    setNotice(node.isDir ? t("deletedFolder") : t("deleted"), "success");
  } catch (error) {
    setNotice(errorMessage(error), "error");
  }
}

function titleFromPath(path: string): string {
  return path.split(/[/\\]/).pop()?.replace(/\.(md|markdown)$/i, "") ?? path;
}

function remapOpenEntries(oldPath: string, newPath: string, isDir: boolean) {
  const separator = oldPath.includes("\\") ? "\\" : "/";
  const remap = (path: string): string | null => {
    if (path === oldPath) return newPath;
    if (isDir) {
      const prefix = `${oldPath}${separator}`;
      if (path.startsWith(prefix)) {
        return `${newPath}${separator}${path.slice(prefix.length)}`;
      }
    }
    return null;
  };

  for (const path of Object.keys(buffers)) {
    const next = remap(path);
    if (!next || next === path) continue;
    buffers[next] = buffers[path];
    delete buffers[path];
  }
  for (const path of Object.keys(noteModes)) {
    const next = remap(path);
    if (!next || next === path) continue;
    noteModes[next] = noteModes[path];
    delete noteModes[path];
  }
  for (const tab of tabs.value) {
    const next = remap(tab.path);
    if (!next || next === tab.path) continue;
    tab.path = next;
    tab.relative = vaultRelative(next);
    if (!isDir) tab.title = titleFromPath(next);
  }
  if (active.value) {
    const next = remap(active.value.path);
    if (next && next !== active.value.path) {
      active.value.path = next;
      active.value.relative = vaultRelative(next);
      if (!isDir) active.value.title = titleFromPath(next);
    }
  }

  if (isDir) {
    const oldRelative = vaultRelative(oldPath);
    const newRelative = vaultRelative(newPath);
    if (oldRelative && newRelative) {
      const next = new Set<string>();
      for (const path of expanded.value) {
        if (path === oldRelative || path.startsWith(`${oldRelative}/`)) {
          next.add(`${newRelative}${path.slice(oldRelative.length)}`);
        } else {
          next.add(path);
        }
      }
      expanded.value = next;
    }
  }
}

async function reloadOpenBuffers() {
  for (const tab of [...tabs.value]) {
    const buffer = buffers[tab.path];
    if (!buffer) continue;
    try {
      const loaded = await api.readNote(tab.path);
      buffer.content = loaded.content;
      buffer.saved = loaded.content;
      buffer.modifiedMillis = loaded.modifiedMillis;
      buffer.truncated = loaded.truncated;
      buffer.readOnly = loaded.readOnly;
      if (active.value?.path === tab.path) {
        content.value = loaded.content;
        savedContent.value = loaded.content;
        modifiedMillis.value = loaded.modifiedMillis;
        truncated.value = loaded.truncated;
        readOnly.value = loaded.readOnly;
        if (loaded.readOnly) mode.value = "preview";
      }
    } catch {
      // The note may have disappeared during a concurrent operation.
    }
  }
}

async function confirmRename() {
  const node = pendingRename.value;
  if (!node) return;
  const name = renameName.value.trim();
  if (!name) return;

  if (dirtyAny.value && !(await saveAllBuffers())) {
    renameError.value = t("renameSaveFailed");
    return;
  }

  const oldPath = node.note?.path ?? absoluteVaultPath(node.path);
  try {
    const newPath = await api.renameEntry(oldPath, name);
    remapOpenEntries(oldPath, newPath, node.isDir);
    pendingRename.value = null;
    renameError.value = "";
    modal.value = null;
    await refreshVault();
    await reloadOpenBuffers();
    setNotice(t("renamed"), "success");
  } catch (error) {
    renameError.value = errorMessage(error);
  }
}

async function revealActiveNote() {
  const note = active.value;
  if (!note) return;
  const next = new Set(expanded.value);
  for (const folder of ancestorsOf(note.relative)) next.add(folder);
  expanded.value = next;
  await nextTick();
  const rows = Array.from(document.querySelectorAll<HTMLElement>(".tree-row"));
  rows.find((row) => row.dataset.treePath === note.relative)?.scrollIntoView({
    block: "nearest",
  });
}

function collapseAllFolders() {
  expanded.value = new Set();
}

function toggleDir(path: string) {
  const next = new Set(expanded.value);
  if (next.has(path)) next.delete(path);
  else next.add(path);
  expanded.value = next;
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

function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

function detectPlatform(): string {
  if (typeof navigator === "undefined") return "unknown";
  const agent = navigator.userAgent;
  if (/mac/i.test(agent)) return "macos";
  if (/win/i.test(agent)) return "windows";
  return "linux";
}

// The user agent is already correct in the webview; the command below confirms
// it. Setting the class here avoids a frame where macOS shows the custom
// window buttons before the native traffic lights.
if (typeof document !== "undefined") {
  document.documentElement.dataset.os = detectPlatform();
}

async function windowAction(action: "minimize" | "maximize") {
  if (!isTauriRuntime()) return;
  const win = getCurrentWindow();
  if (action === "minimize") await win.minimize();
  if (action === "maximize") await win.toggleMaximize();
}

async function requestClose() {
  if (dirtyAny.value) {
    modal.value = "quit";
    return;
  }
  await quitApplication();
}

async function quitApplication() {
  if (!isTauriRuntime()) return;
  if (settingsTimer) {
    window.clearTimeout(settingsTimer);
    settingsTimer = undefined;
  }
  await saveSessionNow();
  if (!recoverySuppressed) await saveRecoveryNow();
  await saveSettingsNow();
  await invoke("quit_app");
}

function beginResize(kind: "sidebar" | "inspector", event: PointerEvent) {
  event.preventDefault();
  const startX = event.clientX;
  const startWidth = kind === "sidebar" ? sidebarWidth.value : inspectorWidth.value;
  const sign =
    kind === "sidebar"
      ? dir.value === "rtl"
        ? -1
        : 1
      : dir.value === "rtl"
        ? 1
        : -1;
  const move = (moveEvent: PointerEvent) => {
    const width = startWidth + (moveEvent.clientX - startX) * sign;
    if (kind === "sidebar") {
      sidebarWidth.value = Math.min(380, Math.max(200, width));
    } else {
      inspectorWidth.value = Math.min(420, Math.max(220, width));
    }
  };
  const end = () => {
    window.removeEventListener("pointermove", move);
    window.removeEventListener("pointerup", end);
    localStorage.setItem("nodlith.sidebarWidth", String(sidebarWidth.value));
    localStorage.setItem("nodlith.inspectorWidth", String(inspectorWidth.value));
  };
  window.addEventListener("pointermove", move);
  window.addEventListener("pointerup", end, { once: true });
}

function editorHasFocus(): boolean {
  const element = document.activeElement;
  return element instanceof HTMLElement && element.closest(".cm-editor") !== null;
}

function onKeydown(event: KeyboardEvent) {
  const mod = event.ctrlKey || event.metaKey;
  const key = event.key.toLowerCase();

  // Inside the editor these keys format text; outside they keep their app
  // shortcuts (Ctrl/Cmd+B sidebar, Ctrl/Cmd+K quick open).
  if (mod && !event.shiftKey && !event.altKey && editorHasFocus()) {
    if (key === "b") {
      event.preventDefault();
      editorRef.value?.wrapSelection("**");
      return;
    }
    if (key === "i") {
      event.preventDefault();
      editorRef.value?.wrapSelection("*");
      return;
    }
    if (key === "k") {
      event.preventDefault();
      editorRef.value?.insertLink();
      return;
    }
  }

  if (mod && key === ",") {
    event.preventDefault();
    view.value = "settings";
  } else if (mod && key === "w") {
    event.preventDefault();
    if (active.value) closeTab(active.value);
  } else if (mod && key === "k") {
    event.preventDefault();
    openQuickOpen();
  } else if (mod && key === "p") {
    event.preventDefault();
    openQuickOpen();
  } else if (mod && key === "o") {
    event.preventDefault();
    void pickVault();
  } else if (mod && key === "n") {
    event.preventDefault();
    openNewNote();
  } else if (mod && key === "b") {
    event.preventDefault();
    sidebarOpen.value = !sidebarOpen.value;
  } else if (mod && event.shiftKey && key === "f") {
    event.preventDefault();
    openQuickOpen("content");
  } else if (mod && event.shiftKey && key === "i") {
    event.preventDefault();
    inspectorOpen.value = !inspectorOpen.value;
  } else if (mod && key === "s") {
    event.preventDefault();
    void save();
  } else if (mod && key === "e" && active.value) {
    event.preventDefault();
    toggleMode();
  } else if (event.key === "Escape") {
    if (explorerMenu.value) {
      closeExplorerMenu();
      return;
    }
    if (quickOpen.value) {
      closeQuickOpen();
      return;
    }
    modal.value = null;
    pendingClose.value = null;
  }
}

function discardAndQuit() {
  recoverySuppressed = true;
  void api.clearRecovery().catch(() => {});
  void quitApplication();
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

watch(
  [tabs, active, expanded, mode],
  () => scheduleSessionSave(),
  { deep: true },
);

watch(content, () => scheduleRecoverySave());
watch(autosaveSeconds, () => restartAutosave());

watch(
  [
    theme,
    language,
    latinFontId,
    arabicFontId,
    sidebarOpen,
    inspectorOpen,
    sidebarWidth,
    inspectorWidth,
    lastMode,
    vault,
    updateMode,
    updatePrompted,
    lastUpdateCheck,
  ],
  () => {
    scheduleSettingsSave();
  },
);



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
    unlistenClose = await getCurrentWindow().onCloseRequested((event) => {
      if (dirtyAny.value) {
        event.preventDefault();
        modal.value = "quit";
      }
    });
    unlistenMenuAbout = await listen("menu://about", () => {
      modal.value = "about";
    });
    unlistenMenuSettings = await listen("menu://settings", () => {
      view.value = "settings";
    });
    unlistenMenuQuit = await listen("menu://quit", () => {
      void requestClose();
    });
  }
  try {
    document.documentElement.dataset.os = isTauriRuntime()
      ? await api.platform()
      : detectPlatform();
  } catch {
    document.documentElement.dataset.os = detectPlatform();
  }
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
  unlistenClose?.();
  unlistenMenuAbout?.();
  unlistenMenuSettings?.();
  unlistenMenuQuit?.();
  if (vaultRefreshTimer) window.clearTimeout(vaultRefreshTimer);
  if (autosaveTimer) window.clearInterval(autosaveTimer);
  if (recoveryTimer) window.clearTimeout(recoveryTimer);
  if (sessionTimer) window.clearTimeout(sessionTimer);
  void saveSessionNow();
  cancelAutoCheck();
  if (searchTimer) window.clearTimeout(searchTimer);
  if (settingsTimer) {
    window.clearTimeout(settingsTimer);
    settingsTimer = undefined;
    void saveSettingsNow();
  }
  for (const timer of toastTimers.values()) window.clearTimeout(timer);
  toastTimers.clear();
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

        <template v-else-if="modal === 'update-available'">
          <h2>
            {{
              updateStatus === "ready"
                ? t("updateReadyTitle")
                : tFormat("updateAvailable", { version: pendingUpdateInfo?.version ?? "" })
            }}
          </h2>
          <p v-if="updateStatus === 'ready'" class="muted">{{ t("updateReadyHint") }}</p>
          <template v-else>
            <p class="muted update-notes">
              {{ formatReleaseNotes(pendingUpdateInfo?.notes ?? "") || t("noReleaseNotes") }}
            </p>
            <p v-if="updateStatus === 'available' && updateSizeLabel" class="muted">
              {{ tFormat("updateSize", { size: updateSizeLabel }) }}
            </p>
            <p class="muted">{{ t("updateRestartHint") }}</p>
          </template>
          <div v-if="updateStatus === 'downloading'" class="update-progress">
            <span :style="{ width: `${updateProgress}%` }"></span>
          </div>
          <p v-if="updateStatus === 'downloading'" class="muted">
            {{ updateDownloadLabel }}
          </p>
          <p v-else-if="updateStatus === 'ready' && updateSizeLabel" class="muted">
            {{ tFormat("updateReadySize", { size: updateSizeLabel }) }}
          </p>
          <div class="modal-actions">
            <template v-if="updateStatus === 'available'">
              <button class="ghost-button" @click="modal = null">{{ t("notNow") }}</button>
              <button class="primary-button" @click="startUpdateDownload">
                {{ t("installUpdate") }}
              </button>
            </template>
            <template v-else-if="updateStatus === 'downloading'">
              <button class="ghost-button" @click="continueUpdateInBackground">
                {{ t("continueInBackground") }}
              </button>
              <button class="ghost-button danger" @click="cancelDownload">
                {{ t("cancelDownload") }}
              </button>
            </template>
            <template v-else-if="updateStatus === 'ready'">
              <button class="ghost-button" @click="modal = null">{{ t("notNow") }}</button>
              <button class="primary-button" @click="installDownloadedUpdate">
                {{ t("installAndRestart") }}
              </button>
            </template>
            <button v-else-if="updateStatus === 'installing'" class="primary-button" disabled>
              {{ t("installAndRestart") }}
            </button>
          </div>
        </template>

        <template v-else-if="modal === 'recovery'">
          <h2>{{ t("recoveryTitle") }}</h2>
          <p class="muted">
            {{ tFormat("recoveryHint", { count: recoveryPrompt?.entries.length ?? 0 }) }}
          </p>
          <div class="modal-actions">
            <button class="ghost-button" @click="discardRecovery">
              {{ t("recoveryDiscard") }}
            </button>
            <button class="primary-button" @click="restoreRecovery">
              {{ t("recoveryRestore") }}
            </button>
          </div>
        </template>

        <template v-else-if="modal === 'whats-new'">
          <h2>{{ tFormat("whatsNewTitle", { version: whatsNew?.version ?? "" }) }}</h2>
          <p class="muted update-notes">
            {{ formatReleaseNotes(whatsNew?.notes ?? "") }}
          </p>
          <div class="modal-actions">
            <button class="primary-button" @click="modal = null">{{ t("gotIt") }}</button>
          </div>
        </template>

        <template v-else-if="modal === 'about'">
          <h2>{{ t("about") }}</h2>
          <p class="about-version">{{ tFormat("aboutVersion", { version: appVersion }) }}</p>
          <p>{{ t("aboutDescription") }}</p>
          <p class="muted">{{ t("aboutPrivacy") }}</p>
          <div class="about-links">
            <button class="link-button" @click="openExternalLink('https://github.com/chaairsoft/nodlith')">
              {{ t("repository") }}
            </button>
            <button class="link-button" @click="openExternalLink('https://github.com/chaairsoft/nodlith/releases')">
              {{ t("releases") }}
            </button>
            <button class="link-button" @click="openExternalLink('https://github.com/chaairsoft/nodlith/issues')">
              {{ t("reportIssue") }}
            </button>
            <button class="link-button" @click="openExternalLink('https://github.com/chaairsoft/nodlith/blob/main/LICENSE')">
              {{ t("license") }}
            </button>
          </div>
          <p class="muted about-meta">
            {{ tFormat("aboutDeveloper", { developer: "chaairsoft" }) }} ·
            {{ t("aboutCopyright") }}
          </p>
          <div class="modal-actions">
            <button class="primary-button" @click="modal = null">{{ t("close") }}</button>
          </div>
        </template>
      </div>
    </div>
  </div>
</template>

