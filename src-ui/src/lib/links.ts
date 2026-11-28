import type { NoteMeta } from "../types";

export type LinkKind = "internal" | "external" | "blocked";

const OPENABLE_SCHEME = /^(https?|mailto|tel):/i;
const ANY_SCHEME = /^[a-z][a-z0-9+.-]*:/i;

/** Classify an anchor href from the preview pane. */
export function classifyHref(href: string): LinkKind {
  const value = href.trim();
  if (!value) return "blocked";
  if (value.startsWith("//")) return "external";
  if (value.startsWith("#") || value.startsWith("/") || value.startsWith("./")) {
    return "internal";
  }
  if (ANY_SCHEME.test(value)) {
    return OPENABLE_SCHEME.test(value) ? "external" : "blocked";
  }
  return "internal";
}

/** Normalize a vault-relative path: forward slashes, no `.`/`..`, no `/./`. */
export function normalizeRelative(path: string): string {
  const parts: string[] = [];
  for (const part of path.replace(/\\/g, "/").split("/")) {
    if (!part || part === ".") continue;
    if (part === "..") {
      parts.pop();
      continue;
    }
    parts.push(part);
  }
  return parts.join("/");
}

/** Split `path#heading?query` into its decoded path and heading. */
export function splitHref(href: string): { path: string; heading: string } {
  let value = href.trim();
  if (value.startsWith("<") && value.endsWith(">")) {
    value = value.slice(1, -1);
  }
  const hash = value.indexOf("#");
  const pathPart = hash === -1 ? value : value.slice(0, hash);
  const heading = hash === -1 ? "" : value.slice(hash + 1);
  const query = pathPart.indexOf("?");
  const withoutQuery = query === -1 ? pathPart : pathPart.slice(0, query);
  return {
    path: safeDecode(withoutQuery),
    heading: safeDecode(heading),
  };
}

function safeDecode(value: string): string {
  try {
    return decodeURIComponent(value);
  } catch {
    return value;
  }
}

/**
 * Resolve a link path against the note that contains it.
 *
 * Absolute-looking links (`/notes/a.md`) are vault-root relative, everything
 * else is relative to the containing note's directory.
 */
export function resolveRelative(fromRelative: string, target: string): string {
  const normalizedTarget = target.replace(/\\/g, "/");
  if (normalizedTarget.startsWith("/")) {
    return normalizeRelative(normalizedTarget);
  }
  const fromPath = normalizeRelative(fromRelative);
  const slash = fromPath.lastIndexOf("/");
  const base = slash === -1 ? "" : fromPath.slice(0, slash);
  return normalizeRelative(`${base}/${normalizedTarget}`);
}

function comparable(path: string): string {
  return normalizeRelative(path).toLowerCase();
}

/**
 * Find a note by its vault-relative path. Matching is case-insensitive so links
 * keep working on Windows, where the filesystem is case-insensitive too.
 */
export function findNoteByPath(
  notes: NoteMeta[],
  relative: string,
): NoteMeta | undefined {
  const wanted = comparable(relative);
  if (!wanted) return undefined;
  const direct = notes.find((note) => comparable(note.relative) === wanted);
  if (direct) return direct;
  const withExtension = `${wanted}.md`;
  return notes.find((note) => comparable(note.relative) === withExtension);
}

export interface TitleMatch {
  note?: NoteMeta;
  /** More than one note shares the title and none is in the same folder. */
  ambiguous: boolean;
}

/**
 * Resolve a wiki link title to a note. Prefers a note in the same folder as
 * `fromRelative`, then the shallowest path, and reports ambiguity otherwise.
 */
export function findNoteByTitle(
  notes: NoteMeta[],
  title: string,
  fromRelative = "",
): TitleMatch {
  const wanted = title.trim().replace(/\.(md|markdown)$/i, "");
  if (!wanted) return { ambiguous: false };
  const needle = wanted.toLowerCase();
  let candidates = notes.filter(
    (note) => note.title.toLowerCase() === needle,
  );
  if (candidates.length === 0) {
    // Fall back to the file name of a path-like wiki link: [[folder/note]].
    const relative = normalizeRelative(wanted);
    const byPath = findNoteByPath(notes, relative);
    return { note: byPath, ambiguous: false };
  }

  if (candidates.length > 1) {
    const folder = normalizeRelative(fromRelative).split("/").slice(0, -1).join("/");
    const sameFolder = candidates.filter((note) => {
      const noteFolder = normalizeRelative(note.relative)
        .split("/")
        .slice(0, -1)
        .join("/");
      return noteFolder === folder;
    });
    if (sameFolder.length === 1) {
      return { note: sameFolder[0], ambiguous: false };
    }
    candidates = [...candidates].sort(
      (a, b) =>
        normalizeRelative(a.relative).split("/").length -
        normalizeRelative(b.relative).split("/").length,
    );
    return { note: candidates[0], ambiguous: true };
  }

  return { note: candidates[0], ambiguous: false };
}

/** File name without its Markdown extension, used as a last-resort match. */
export function linkStem(path: string): string {
  const normalized = normalizeRelative(path);
  const name = normalized.slice(normalized.lastIndexOf("/") + 1);
  return name.replace(/\.(md|markdown)$/i, "");
}

export type PreviewLinkAction =
  | { kind: "external"; href: string }
  | { kind: "blocked" }
  | { kind: "heading"; heading: string }
  | { kind: "note"; note: NoteMeta; heading: string; ambiguous: boolean }
  | { kind: "unresolved"; target: string }
  | { kind: "none" };

/**
 * Decide what a click on a rendered Markdown anchor should do.
 *
 * `wiki` is the raw `[[...]]` target when the anchor came from a wiki link.
 * Everything else resolves relative to `fromRelative`, the path of the note
 * that contains the link.
 */
export function resolvePreviewLink(
  href: string,
  wiki: string | null | undefined,
  fromRelative: string,
  notes: NoteMeta[],
): PreviewLinkAction {
  if (wiki) {
    const { path, heading } = splitHref(wiki);
    const match = findNoteByTitle(notes, path, fromRelative);
    if (!match.note) return { kind: "unresolved", target: path };
    return {
      kind: "note",
      note: match.note,
      heading,
      ambiguous: match.ambiguous,
    };
  }

  const value = href.trim();
  if (!value) return { kind: "none" };

  const kind = classifyHref(value);
  if (kind === "blocked") return { kind: "blocked" };
  if (kind === "external") return { kind: "external", href: value };

  const { path, heading } = splitHref(value);
  if (!path) return { kind: "heading", heading };

  const resolved = resolveRelative(fromRelative, path);
  const byPath = findNoteByPath(notes, resolved);
  if (byPath) return { kind: "note", note: byPath, heading, ambiguous: false };

  const byTitle = findNoteByTitle(notes, linkStem(resolved), fromRelative);
  if (byTitle.note) {
    return {
      kind: "note",
      note: byTitle.note,
      heading,
      ambiguous: byTitle.ambiguous,
    };
  }
  return { kind: "unresolved", target: path };
}

/** Vault-relative path for an image source, or null when it is not local. */
export function resolveMediaRelative(
  fromRelative: string,
  src: string,
): string | null {
  const value = src.trim();
  if (!value || classifyHref(value) !== "internal") return null;
  const { path } = splitHref(value);
  if (!path) return null;
  return resolveRelative(fromRelative, path);
}

const IMAGE_TYPES: Record<string, string> = {
  png: "image/png",
  jpg: "image/jpeg",
  jpeg: "image/jpeg",
  gif: "image/gif",
  webp: "image/webp",
  avif: "image/avif",
  bmp: "image/bmp",
  svg: "image/svg+xml",
  ico: "image/x-icon",
};

/** MIME type for a preview image, defaulting to a sniffable binary type. */
export function imageMimeType(path: string): string {
  const name = path.slice(path.lastIndexOf("/") + 1);
  const dot = name.lastIndexOf(".");
  const extension = dot === -1 ? "" : name.slice(dot + 1).toLowerCase();
  return IMAGE_TYPES[extension] ?? "application/octet-stream";
}
