import { computed, nextTick, ref, type Ref } from "vue";
import { api } from "../api";
import { copyText } from "../lib/clipboard";
import { normalizeRelative } from "../lib/links";
import { ancestorsOf } from "../lib/tree";
import type { TreeNode as TreeNodeData } from "../lib/tree";
import type { MessageKey } from "../lib/i18n";
import type { AppView, NoteMeta, ToastTone } from "../types";
import type { Workspace } from "../workspace";

export interface ExplorerDeps {
  workspace: Workspace;
  view: Ref<AppView>;
  modal: Ref<unknown>;
  dirtyAny: Ref<boolean>;
  notify: (message: string, tone?: ToastTone) => void;
  t: (key: MessageKey) => string;
  tFormat: (key: MessageKey, values: Record<string, string | number>) => string;
  errorMessage: (error: unknown) => string;
  openNote: (note: NoteMeta) => Promise<void>;
  saveAllBuffers: () => Promise<boolean>;
  loadTrash: () => Promise<void>;
}

interface FolderResolution {
  relative: string;
  absolute: string | null;
  error: string | null;
}

/**
 * The vault tree: creating, moving, renaming, and deleting entries, the
 * explorer context menu, folder input resolution, and rescans.
 */
export function useExplorer(deps: ExplorerDeps) {
  const {
    vault,
    notes,
    expanded,
    tabs,
    active,
    mode,
    content,
    savedContent,
    modifiedMillis,
    truncated,
    readOnly,
    conflict,
    canUndo,
    canRedo,
    backlinks,
    unresolved,
    buffers,
    noteModes,
  } = deps.workspace;

  const explorerMenu = ref<{ node: TreeNodeData; x: number; y: number } | null>(
    null,
  );
  const pendingDelete = ref<TreeNodeData | null>(null);
  const refreshing = ref(false);
  const newNoteName = ref("");
  const newNoteError = ref("");
  const newNoteFolderText = ref("");
  const newFolderParentText = ref("");
  const newFolderName = ref("");
  const newFolderError = ref("");
  const pendingRename = ref<TreeNodeData | null>(null);
  const renameName = ref("");
  const renameError = ref("");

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

  function resolveFolderInput(value: string): FolderResolution {
    if (!vault.value) {
      return { relative: "", absolute: null, error: deps.t("noVault") };
    }
    const relative = folderInputToRelative(value);
    if (!relative) {
      return { relative: "", absolute: vault.value.root, error: null };
    }
    const match = vault.value.folders.find(
      (folder) => folder.toLowerCase() === relative.toLowerCase(),
    );
    if (!match) {
      return { relative, absolute: null, error: deps.t("folderMissing") };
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
    deps.modal.value = "new-note";
  }

  function openNewNote() {
    openNewNoteIn(null);
  }

  function openNewFolder(parent: string | null) {
    newFolderParentText.value = folderText(parent);
    newFolderName.value = "";
    newFolderError.value = "";
    deps.modal.value = "new-folder";
  }

  const newNoteFolderResolution = computed(() =>
    resolveFolderInput(newNoteFolderText.value),
  );
  const newFolderParentResolution = computed(() =>
    resolveFolderInput(newFolderParentText.value),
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
    return notes.value.filter(
      (note) => note.relative === node.path || note.relative.startsWith(prefix),
    ).length;
  });

  async function createNote() {
    const name = newNoteName.value.trim();
    if (!name) return;
    const folder = resolveFolderInput(newNoteFolderText.value);
    if (folder.error || !folder.absolute) {
      newNoteError.value = folder.error ?? deps.t("folderMissing");
      return;
    }
    try {
      const saved = await api.createNote(name, folder.absolute);
      deps.modal.value = null;
      newNoteName.value = "";
      newNoteError.value = "";
      newNoteFolderText.value = "";
      await refreshVault();
      expandTo(folder.relative);
      const note = notes.value.find((item) => item.path === saved.path);
      if (note) await deps.openNote(note);
    } catch (error) {
      newNoteError.value = deps.errorMessage(error);
    }
  }

  async function createFolder() {
    const name = newFolderName.value.trim();
    if (!name) return;
    const parent = resolveFolderInput(newFolderParentText.value);
    if (parent.error || !parent.absolute) {
      newFolderError.value = parent.error ?? deps.t("folderMissing");
      return;
    }
    try {
      const created = await api.createFolder(parent.absolute, name);
      deps.modal.value = null;
      newFolderName.value = "";
      newFolderError.value = "";
      newFolderParentText.value = "";
      await refreshVault();
      expandTo(vaultRelative(created));
      deps.notify(deps.t("folderCreated"), "success");
    } catch (error) {
      newFolderError.value = deps.errorMessage(error);
    }
  }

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
      deps.notify(deps.t("invalidMove"), "warning");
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
    if (deps.dirtyAny.value && !(await deps.saveAllBuffers())) return;
    try {
      const newPath = await api.moveEntry(oldPath, destination);
      remapOpenEntries(oldPath, newPath, isDir);
      if (destinationRelative) {
        expanded.value = new Set([...expanded.value, destinationRelative]);
      }
      await refreshVault();
      await reloadOpenBuffers();
      deps.notify(
        deps.tFormat("movedTo", {
          path: vaultRelative(newPath) || newPath,
        }),
        "success",
      );
    } catch (error) {
      deps.notify(deps.errorMessage(error), "error");
    }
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
      deps.notify(deps.errorMessage(error), "error");
    }
  }

  async function menuCopyPath() {
    const node = explorerMenu.value?.node;
    closeExplorerMenu();
    if (!node) return;
    const path = node.note?.path ?? absoluteVaultPath(node.path);
    const copied = await copyText(path);
    deps.notify(
      copied ? deps.t("pathCopied") : deps.t("copyFailed"),
      copied ? "success" : "error",
    );
  }

  function menuDelete() {
    const node = explorerMenu.value?.node;
    closeExplorerMenu();
    if (!node) return;
    pendingDelete.value = node;
    deps.modal.value = "delete";
  }

  function menuRename() {
    const node = explorerMenu.value?.node;
    closeExplorerMenu();
    if (!node) return;
    pendingRename.value = node;
    renameName.value = node.name;
    renameError.value = "";
    deps.modal.value = "rename";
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
    if (next) void deps.openNote(next);
  }

  function forgetPrefix(prefix: string) {
    const separator = prefix.includes("\\") ? "\\" : "/";
    const affected = new Set(
      tabs.value
        .filter(
          (tab) =>
            tab.path === prefix || tab.path.startsWith(`${prefix}${separator}`),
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
      if (next) void deps.openNote(next);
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
      try {
        const history = await api.historyState();
        canUndo.value = history.canUndo;
        canRedo.value = history.canRedo;
      } catch {
        // History is a convenience; a failed read must not break the refresh.
      }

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
        deps.notify(deps.t("refreshRemovedDirty"), "warning");
      } else if (!keepMissing && removed > 0) {
        deps.notify(deps.tFormat("refreshRemoved", { count: removed }));
      }
    } catch (error) {
      deps.notify(deps.errorMessage(error), "error");
    } finally {
      refreshing.value = false;
    }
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
      deps.modal.value = null;
      await refreshVault();
      if (deps.view.value === "trash") await deps.loadTrash();
      deps.notify(
        node.isDir ? deps.t("deletedFolder") : deps.t("deleted"),
        "success",
      );
    } catch (error) {
      deps.notify(deps.errorMessage(error), "error");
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

    if (deps.dirtyAny.value && !(await deps.saveAllBuffers())) {
      renameError.value = deps.t("renameSaveFailed");
      return;
    }

    const oldPath = node.note?.path ?? absoluteVaultPath(node.path);
    try {
      const newPath = await api.renameEntry(oldPath, name);
      remapOpenEntries(oldPath, newPath, node.isDir);
      pendingRename.value = null;
      renameError.value = "";
      deps.modal.value = null;
      await refreshVault();
      await reloadOpenBuffers();
      deps.notify(deps.t("renamed"), "success");
    } catch (error) {
      renameError.value = deps.errorMessage(error);
    }
  }

  /**
   * Reverse the last delete, rename, or move. Dirty buffers are saved first
   * because a rename or move remaps open tabs onto the restored paths.
   */
  async function undoLast(): Promise<boolean> {
    if (deps.dirtyAny.value && !(await deps.saveAllBuffers())) return false;
    try {
      const outcome = await api.undoLast();
      if (!outcome) {
        deps.notify(deps.t("nothingToUndo"));
        return false;
      }
      if (
        (outcome.kind === "rename" || outcome.kind === "move") &&
        outcome.fromPath &&
        outcome.toPath
      ) {
        remapOpenEntries(outcome.fromPath, outcome.toPath, outcome.isDir);
      }
      await refreshVault();
      await reloadOpenBuffers();
      if (outcome.kind === "delete") {
        if (deps.view.value === "trash") await deps.loadTrash();
        deps.notify(deps.t("undoDeleted"), "success");
      } else if (outcome.kind === "rename") {
        deps.notify(deps.t("undoRenamed"), "success");
      } else {
        deps.notify(deps.t("undoMoved"), "success");
      }
      return true;
    } catch (error) {
      deps.notify(deps.errorMessage(error), "error");
      return false;
    }
  }

  /**
   * Apply the last undone operation again. A redo delete closes its tabs just
   * like a new delete; rename and move remap their open tabs onto the new path.
   */
  async function redoLast(): Promise<boolean> {
    if (deps.dirtyAny.value && !(await deps.saveAllBuffers())) return false;
    try {
      const outcome = await api.redoLast();
      if (!outcome) {
        deps.notify(deps.t("nothingToRedo"));
        return false;
      }
      if (outcome.kind === "delete" && outcome.fromPath) {
        if (outcome.isDir) forgetPrefix(outcome.fromPath);
        else forgetEntry(outcome.fromPath);
      } else if (outcome.fromPath && outcome.toPath) {
        remapOpenEntries(outcome.fromPath, outcome.toPath, outcome.isDir);
      }
      await refreshVault();
      await reloadOpenBuffers();
      if (outcome.kind === "delete") {
        if (deps.view.value === "trash") await deps.loadTrash();
        deps.notify(deps.t("redoDeleted"), "success");
      } else if (outcome.kind === "rename") {
        deps.notify(deps.t("redoRenamed"), "success");
      } else {
        deps.notify(deps.t("redoMoved"), "success");
      }
      return true;
    } catch (error) {
      deps.notify(deps.errorMessage(error), "error");
      return false;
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

  return {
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
    resolveFolderInput,
    expandTo,
    openNewNoteIn,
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
    forgetEntry,
    forgetPrefix,
    refreshVault,
    confirmDelete,
    remapOpenEntries,
    reloadOpenBuffers,
    confirmRename,
    undoLast,
    redoLast,
    canUndo,
    canRedo,
    revealActiveNote,
    collapseAllFolders,
    toggleDir,
  };
}
