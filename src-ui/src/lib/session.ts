import type { NoteMeta, Session } from "../types";

/** Opening more tabs than this on startup slows launch without helping. */
export const MAX_RESTORED_TABS = 20;

/**
 * Notes from the saved session that still exist in the vault, in tab order.
 * Missing or renamed notes are skipped instead of failing the restore.
 */
export function restorableTabs(session: Session, notes: NoteMeta[]): NoteMeta[] {
  const byRelative = new Map(notes.map((note) => [note.relative, note]));
  const seen = new Set<string>();
  const restored: NoteMeta[] = [];

  for (const relative of session.tabs) {
    const note = byRelative.get(relative);
    if (!note || seen.has(note.path)) continue;
    seen.add(note.path);
    restored.push(note);
    if (restored.length >= MAX_RESTORED_TABS) break;
  }

  return restored;
}

/** Expanded folders from the session that still exist in the vault. */
export function restorableFolders(session: Session, folders: string[]): string[] {
  const known = new Set(folders);
  return session.expanded.filter((folder) => known.has(folder));
}
