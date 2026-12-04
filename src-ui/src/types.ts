export type Language = "en" | "ar";
export type Theme = "dark" | "light" | "system";
/** A theme with `system` already resolved. */
export type ResolvedTheme = "dark" | "light";
export type ViewMode = "edit" | "preview";
export type UpdateMode = "off" | "auto";
export type UpdateStatus =
  | "idle"
  | "checking"
  | "current"
  | "available"
  | "downloading"
  | "ready"
  | "installing"
  | "unpublished"
  | "error"
  | "disabled";

/** Result of the Rust `check_update` command. */
export type UpdateCheck =
  | { status: "current" }
  | { status: "unpublished" }
  | {
      status: "available";
      version: string;
      notes: string;
      size: number | null;
      cached: boolean;
    };

/** Why an update check or install failed, grouped by what the user can do. */
export type UpdateFailureReason = "unreachable" | "invalid" | "failed" | "cancelled";

/** Rejection value of the Rust update commands. */
export type UpdateFailure = { reason: UpdateFailureReason; detail: string };

/** Progress events streamed by the Rust `install_update` command. */
export type UpdateProgress =
  | { event: "started"; contentLength: number | null }
  | { event: "progress"; chunkLength: number }
  | { event: "finished" };
export type AppView = "notes" | "tags" | "graph" | "trash" | "settings";
/** Quick open either filters known notes or searches their content. */
export type SearchMode = "files" | "content";
export type TrashKind = "note" | "folder";

export type ToastTone = "info" | "success" | "warning" | "error";

export interface ToastMessage {
  id: number;
  message: string;
  tone: ToastTone;
}

export interface FontOption {
  id: string;
  label: string;
  stack: string;
}

/** Whether the runtime has operations available in either direction. */
export interface HistoryState {
  canUndo: boolean;
  canRedo: boolean;
}

/** A delete, rename, or move that the runtime can reverse. */
export type UndoKind = "delete" | "rename" | "move";

export interface UndoOutcome {
  kind: UndoKind;
  /** The path before undo, when the entry still exists there. */
  fromPath: string | null;
  /** The path restored by undo. */
  toPath: string | null;
  isDir: boolean;
}

export interface TrashEntry {
  id: string;
  name: string;
  originalPath: string;
  relative: string;
  kind: TrashKind;
  deletedMillis: number;
}

export interface NoteMeta {
  path: string;
  title: string;
  relative: string;
  bytes: number;
  tags: string[];
}

export interface NoteContent {
  path: string;
  title: string;
  content: string;
  bytes: number;
  lines: number;
  truncated: boolean;
  readOnly: boolean;
  modifiedMillis: number | null;
  tags: string[];
}

export interface SavedNote {
  path: string;
  bytes: number;
  modifiedMillis: number | null;
}

export interface VaultSummary {
  root: string;
  name: string;
  noteCount: number;
  warnings: string[];
  notes: NoteMeta[];
  folders: string[];
}

export interface SearchHit {
  path: string;
  title: string;
  relative: string;
  snippet: string;
}

export interface TagGroup {
  tag: string;
  count: number;
  notes: NoteMeta[];
}

export interface UnresolvedLink {
  source: string;
  raw: string;
}

export interface GraphNode {
  id: string;
  label: string;
  x: number;
  y: number;
}

export interface GraphEdge {
  source: string;
  target: string;
}

export interface GraphData {
  nodes: GraphNode[];
  edges: GraphEdge[];
}

export type AppError =
  | { kind: "noVault" }
  | { kind: "vaultNotFound"; path: string }
  | { kind: "notADirectory"; path: string }
  | { kind: "notAFile"; path: string }
  | { kind: "invalidUtf8"; path: string }
  | { kind: "invalidPath"; path: string }
  | { kind: "io"; path: string; detail: string }
  | { kind: "writeConflict"; path: string }
  | { kind: "alreadyExists"; path: string }
  | { kind: "noteNameInvalid"; reason: string }
  | { kind: "undoUnavailable"; reason: string }
  | { kind: "internal"; detail: string };

export interface UiSettings {
  version: number;
  theme: Theme;
  language: Language;
  fontLatin: string;
  fontArabic: string;
  sidebarOpen: boolean;
  sidebarWidth: number;
  inspectorOpen: boolean;
  inspectorWidth: number;
  viewMode: ViewMode;
  lastVault: string | null;
  updateMode: UpdateMode;
  autosaveSeconds: number;
  updatePrompted: boolean;
  lastUpdateCheck: number | null;
}

/** Interface state restored for a vault. */
export interface Session {
  version: number;
  tabs: string[];
  active: string | null;
  modes: Record<string, ViewMode>;
  expanded: string[];
}

/** A change reported by the vault watcher. */
export interface VaultChange {
  kind: "created" | "modified" | "removed";
  paths: string[];
}

export interface ExportSummary {
  files: number;
  bytes: number;
}

export interface ImportSummary {
  files: number;
  bytes: number;
  destination: string;
}

export interface RecoveryEntry {
  path: string;
  content: string;
  modifiedMillis: number | null;
}

export interface Recovery {
  version: number;
  savedAt: number;
  entries: RecoveryEntry[];
}
