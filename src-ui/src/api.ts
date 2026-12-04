import { Channel, invoke } from "@tauri-apps/api/core";
import type {
  GraphData,
  HistoryState,
  NoteContent,
  UnresolvedLink,
  NoteMeta,
  SavedNote,
  ExportSummary,
  ImportSummary,
  Recovery,
  SearchHit,
  Session,
  TagGroup,
  TrashEntry,
  UiSettings,
  UndoOutcome,
  UpdateCheck,
  UpdateProgress,
  VaultSummary,
} from "./types";

export const api = {
  platform: () => invoke<string>("desktop_platform"),
  defaultVault: () => invoke<string | null>("default_vault"),
  openVault: (path: string) => invoke<VaultSummary>("open_vault", { path }),
  closeVault: () => invoke<void>("close_vault"),
  readNote: (path: string) => invoke<NoteContent>("read_note", { path }),
  saveNote: (
    path: string,
    content: string,
    expectedModifiedMillis: number | null,
    force: boolean,
  ) =>
    invoke<SavedNote>("save_note", {
      path,
      content,
      expectedModifiedMillis,
      force,
    }),
  createNote: (name: string, folder: string | null = null) =>
    invoke<SavedNote>("create_note", { name, folder }),
  trashNote: (path: string) => invoke<TrashEntry>("trash_note", { path }),
  createFolder: (parent: string, name: string) =>
    invoke<string>("create_folder", { parent, name }),
  moveEntry: (path: string, destination: string) =>
    invoke<string>("move_entry", { path, destination }),
  renameEntry: (path: string, name: string) =>
    invoke<string>("rename_entry", { path, name }),
  undoLast: () => invoke<UndoOutcome | null>("undo_last"),
  redoLast: () => invoke<UndoOutcome | null>("redo_last"),
  historyState: () => invoke<HistoryState>("history_state"),
  trashFolder: (path: string) => invoke<TrashEntry>("trash_folder", { path }),
  listTrash: () => invoke<TrashEntry[]>("list_trash"),
  restoreTrash: (id: string) => invoke<string>("restore_trash", { id }),
  purgeTrash: (id: string) => invoke<void>("purge_trash", { id }),
  emptyTrash: () => invoke<number>("empty_trash"),
  readMedia: (path: string) => invoke<ArrayBuffer>("read_media", { path }),
  openLocation: (path: string) => invoke<void>("open_location", { path }),
  search: (query: string) => invoke<SearchHit[]>("search", { query }),
  tags: () => invoke<TagGroup[]>("tags"),
  graph: () => invoke<GraphData>("graph"),
  backlinks: (path: string) => invoke<NoteMeta[]>("backlinks", { path }),
  unresolvedLinks: (path: string) =>
    invoke<UnresolvedLink[]>("unresolved_links", { path }),
  diagnostics: () => invoke<string>("diagnostics"),
  readSettings: () => invoke<UiSettings | null>("read_settings"),
  writeSettings: (settings: UiSettings) =>
    invoke<void>("write_settings", { settings }),
  resetSettings: () => invoke<UiSettings>("reset_settings"),
  updaterReady: () => invoke<boolean>("updater_ready"),
  checkUpdate: () => invoke<UpdateCheck>("check_update"),
  exportVault: (destination: string) =>
    invoke<ExportSummary>("export_vault", { destination }),
  importVault: (archivePath: string, destination: string) =>
    invoke<ImportSummary>("import_vault", { archivePath, destination }),
  readSession: () => invoke<Session | null>("read_session"),
  readRecovery: () => invoke<Recovery | null>("read_recovery"),
  writeRecovery: (recovery: Recovery) =>
    invoke<void>("write_recovery", { recovery }),
  clearRecovery: () => invoke<void>("clear_recovery"),
  writeSession: (session: Session) =>
    invoke<void>("write_session", { session }),
  downloadUpdate: (onEvent: Channel<UpdateProgress>) =>
    invoke<{ version: string }>("download_update", { onEvent }),
  installDownloaded: () => invoke<void>("install_downloaded"),
  cancelUpdate: () => invoke<void>("cancel_update"),
};
