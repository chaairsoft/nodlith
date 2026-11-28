import type { NoteMeta } from "../types";

export interface FolderMapEdgeInput {
  source: string;
  target: string;
}

export interface FolderMapInput {
  notes: NoteMeta[];
  folders: string[];
  edges: FolderMapEdgeInput[];
  expanded: ReadonlySet<string>;
}

export interface FolderMapNode {
  id: string;
  kind: "folder" | "note";
  label: string;
  /** Folder path for folders (empty for the vault root) or note path. */
  relative?: string;
  count: number;
  x: number;
  y: number;
}

export interface FolderMapEdge {
  id: string;
  source: string;
  target: string;
  weight: number;
}

export interface FolderMapModel {
  nodes: FolderMapNode[];
  edges: FolderMapEdge[];
  /** Number of folder clusters, useful for empty-state handling. */
  groups: number;
}

export const FOLDER_WIDTH = 178;
export const FOLDER_HEIGHT = 52;
const NOTE_SPACING_X = 58;
const NOTE_SPACING_Y = 54;
const NOTE_COLUMNS = 4;
const GROUP_GAP_X = 42;
const GROUP_GAP_Y = 40;
const MAX_ROW_WIDTH = 1180;

const ROOT_FOLDER = "";

export function folderId(path: string): string {
  return `folder:${path}`;
}

function folderParent(path: string): string {
  const slash = path.lastIndexOf("/");
  return slash === -1 ? ROOT_FOLDER : path.slice(0, slash);
}

function folderName(path: string): string {
  if (path === ROOT_FOLDER) return "";
  return path.slice(path.lastIndexOf("/") + 1);
}

function clipLabel(value: string, max = 22): string {
  return value.length > max ? `${value.slice(0, max - 1)}…` : value;
}

interface Group {
  path: string;
  notes: NoteMeta[];
  expanded: boolean;
  width: number;
  height: number;
  x: number;
  y: number;
}

function groupGeometry(noteCount: number, expanded: boolean) {
  if (!expanded || noteCount === 0) {
    return { width: FOLDER_WIDTH, height: FOLDER_HEIGHT };
  }
  const columns = Math.min(NOTE_COLUMNS, noteCount);
  const rows = Math.ceil(noteCount / columns);
  const width = Math.max(FOLDER_WIDTH, columns * NOTE_SPACING_X + 12);
  const height = FOLDER_HEIGHT + 26 + rows * NOTE_SPACING_Y;
  return { width, height };
}

/**
 * Build a deterministic folder map: one cluster per folder, with aggregate
 * folder-to-folder edges while collapsed and note-level edges once a folder is
 * expanded.
 */
export function buildFolderMap(input: FolderMapInput): FolderMapModel {
  const knownFolders = new Set<string>();
  for (const folder of input.folders) {
    if (folder) knownFolders.add(folder);
  }
  for (const note of input.notes) {
    const parent = folderParent(note.relative);
    if (parent) knownFolders.add(parent);
    // Create ancestors so nested folder lists stay complete.
    let ancestor = folderParent(parent);
    while (ancestor) {
      knownFolders.add(ancestor);
      ancestor = folderParent(ancestor);
    }
  }
  const hasRootNotes = input.notes.some(
    (note) => folderParent(note.relative) === ROOT_FOLDER,
  );

  const ancestorsOf = (path: string): string[] => {
    const result: string[] = [];
    let parent = folderParent(path);
    while (parent) {
      result.push(parent);
      parent = folderParent(parent);
    }
    return result;
  };
  // A folder appears once its parent is expanded, which keeps the collapsed
  // map at the top level and reveals the hierarchy one level at a time.
  const isVisible = (path: string) =>
    ancestorsOf(path).every((ancestor) => input.expanded.has(ancestor));

  const visibleFolders = [...knownFolders]
    .filter((path) => isVisible(path))
    .sort();

  const groups: Group[] = [];
  const addGroup = (path: string) => {
    const notes = input.notes.filter(
      (note) => folderParent(note.relative) === path,
    );
    const expanded = input.expanded.has(path);
    const geometry = groupGeometry(notes.length, expanded);
    groups.push({ path, notes, expanded, ...geometry, x: 0, y: 0 });
  };

  if (hasRootNotes) addGroup(ROOT_FOLDER);
  for (const path of visibleFolders) addGroup(path);

  /** Nearest visible folder at or above `path`, used to collapse hidden notes. */
  const ownerFolder = (path: string): string | null => {
    let current = path;
    while (true) {
      if (current === ROOT_FOLDER) return hasRootNotes ? ROOT_FOLDER : null;
      if (isVisible(current)) return current;
      current = folderParent(current);
    }
  };

  // Deterministic shelf packing: left to right, wrapping at MAX_ROW_WIDTH.
  let cursorX = 0;
  let cursorY = 0;
  let rowHeight = 0;
  for (const group of groups) {
    if (cursorX > 0 && cursorX + group.width > MAX_ROW_WIDTH) {
      cursorX = 0;
      cursorY += rowHeight + GROUP_GAP_Y;
      rowHeight = 0;
    }
    group.x = cursorX;
    group.y = cursorY;
    cursorX += group.width + GROUP_GAP_X;
    rowHeight = Math.max(rowHeight, group.height);
  }

  const nodes: FolderMapNode[] = [];
  const visibleNotePaths = new Set<string>();

  for (const group of groups) {
    nodes.push({
      id: folderId(group.path),
      kind: "folder",
      label: folderName(group.path),
      relative: group.path,
      count: group.notes.length,
      x: group.x + group.width / 2,
      y: group.y + FOLDER_HEIGHT / 2,
    });

    if (!group.expanded) continue;

    const columns = Math.min(NOTE_COLUMNS, Math.max(1, group.notes.length));
    const startX =
      group.x + (group.width - columns * NOTE_SPACING_X) / 2 + NOTE_SPACING_X / 2;
    const startY = group.y + FOLDER_HEIGHT + 26 + NOTE_SPACING_Y / 2;

    group.notes.forEach((note, index) => {
      const column = index % columns;
      const row = Math.floor(index / columns);
      visibleNotePaths.add(note.path);
      nodes.push({
        id: note.path,
        kind: "note",
        label: clipLabel(note.title || note.relative),
        relative: note.relative,
        count: 0,
        x: startX + column * NOTE_SPACING_X,
        y: startY + row * NOTE_SPACING_Y,
      });
    });
  }

  const folderOf = new Map<string, string>();
  for (const note of input.notes) {
    folderOf.set(note.path, folderParent(note.relative));
  }

  const endpoint = (notePath: string): string | null => {
    if (visibleNotePaths.has(notePath)) return notePath;
    const folder = folderOf.get(notePath);
    if (folder === undefined) return null;
    const owner = ownerFolder(folder);
    return owner === null ? null : folderId(owner);
  };

  const aggregated = new Map<string, FolderMapEdge>();
  for (const edge of input.edges) {
    if (!folderOf.has(edge.source) || !folderOf.has(edge.target)) continue;
    const source = endpoint(edge.source);
    const target = endpoint(edge.target);
    if (!source || !target || source === target) continue;
    const key = source < target ? `${source}\u0000${target}` : `${target}\u0000${source}`;
    const existing = aggregated.get(key);
    if (existing) {
      existing.weight += 1;
    } else {
      aggregated.set(key, {
        id: key.replace("\u0000", "->"),
        source,
        target,
        weight: 1,
      });
    }
  }

  return { nodes, edges: [...aggregated.values()], groups: groups.length };
}
