import { describe, expect, it } from "vitest";
import {
  classifyHref,
  findNoteByPath,
  findNoteByTitle,
  linkStem,
  imageMimeType,
  normalizeRelative,
  resolveMediaRelative,
  resolvePreviewLink,
  resolveRelative,
  splitHref,
} from "./links";
import type { NoteMeta } from "../types";

function note(relative: string, title = linkStem(relative)): NoteMeta {
  return {
    path: `/vault/${relative}`,
    title,
    relative,
    bytes: 1,
    tags: [],
  };
}

describe("classifyHref", () => {
  it("treats http, https, mailto, and tel as external", () => {
    expect(classifyHref("https://example.com")).toBe("external");
    expect(classifyHref("http://example.com/a?b=1")).toBe("external");
    expect(classifyHref("mailto:hi@example.com")).toBe("external");
    expect(classifyHref("tel:+123")).toBe("external");
    expect(classifyHref("//example.com/path")).toBe("external");
  });

  it("treats relative and root-relative paths as internal", () => {
    expect(classifyHref("note.md")).toBe("internal");
    expect(classifyHref("../note.md")).toBe("internal");
    expect(classifyHref("./note.md")).toBe("internal");
    expect(classifyHref("/folder/note.md")).toBe("internal");
    expect(classifyHref("#heading")).toBe("internal");
  });

  it("blocks executable and data schemes", () => {
    expect(classifyHref("javascript:alert(1)")).toBe("blocked");
    expect(classifyHref("data:text/html,hi")).toBe("blocked");
    expect(classifyHref("file:///etc/passwd")).toBe("blocked");
    expect(classifyHref("")).toBe("blocked");
  });
});

describe("splitHref", () => {
  it("separates the path, heading, and query", () => {
    expect(splitHref("notes/a.md#Intro")).toEqual({
      path: "notes/a.md",
      heading: "Intro",
    });
    expect(splitHref("notes/a.md?raw=1#Intro")).toEqual({
      path: "notes/a.md",
      heading: "Intro",
    });
    expect(splitHref("#Intro")).toEqual({ path: "", heading: "Intro" });
  });

  it("decodes percent-encoded paths and strips angle brackets", () => {
    expect(splitHref("<my%20notes/a%20b.md>")).toEqual({
      path: "my notes/a b.md",
      heading: "",
    });
  });

  it("keeps malformed encodings instead of throwing", () => {
    expect(splitHref("bad%2.md").path).toBe("bad%2.md");
  });
});

describe("normalizeRelative", () => {
  it("collapses separators and dot segments", () => {
    expect(normalizeRelative("a//b/./c.md")).toBe("a/b/c.md");
    expect(normalizeRelative("a/b/../c.md")).toBe("a/c.md");
    expect(normalizeRelative("a\\b\\c.md")).toBe("a/b/c.md");
    expect(normalizeRelative("/a/b.md")).toBe("a/b.md");
    expect(normalizeRelative("../../x.md")).toBe("x.md");
  });
});

describe("resolveRelative", () => {
  it("resolves against the containing folder", () => {
    expect(resolveRelative("daily/2026/a.md", "b.md")).toBe("daily/2026/b.md");
    expect(resolveRelative("daily/a.md", "sub/b.md")).toBe("daily/sub/b.md");
    expect(resolveRelative("daily/a.md", "../b.md")).toBe("b.md");
    expect(resolveRelative("a.md", "b.md")).toBe("b.md");
  });

  it("treats a leading slash as vault-root relative", () => {
    expect(resolveRelative("daily/a.md", "/notes/b.md")).toBe("notes/b.md");
  });
});

describe("findNoteByPath", () => {
  const notes = [note("a.md"), note("Folder/Note.md")];

  it("matches exactly and case-insensitively", () => {
    expect(findNoteByPath(notes, "Folder/Note.md")?.relative).toBe("Folder/Note.md");
    expect(findNoteByPath(notes, "folder/note.md")?.relative).toBe("Folder/Note.md");
  });

  it("accepts a missing .md extension", () => {
    expect(findNoteByPath(notes, "Folder/Note")?.relative).toBe("Folder/Note.md");
  });

  it("returns undefined for unknown paths", () => {
    expect(findNoteByPath(notes, "missing.md")).toBeUndefined();
    expect(findNoteByPath(notes, "")).toBeUndefined();
  });
});

describe("findNoteByTitle", () => {
  const notes = [
    note("projects/alpha.md", "Alpha"),
    note("archive/alpha.md", "Alpha"),
    note("projects/beta.md", "Beta"),
  ];

  it("finds a unique title", () => {
    const match = findNoteByTitle(notes, "Beta");
    expect(match.note?.relative).toBe("projects/beta.md");
    expect(match.ambiguous).toBe(false);
  });

  it("prefers a note in the same folder for duplicate titles", () => {
    const match = findNoteByTitle(notes, "Alpha", "projects/note.md");
    expect(match.note?.relative).toBe("projects/alpha.md");
    expect(match.ambiguous).toBe(false);
  });

  it("reports ambiguity when duplicates are elsewhere", () => {
    const match = findNoteByTitle(notes, "Alpha", "elsewhere/note.md");
    expect(match.note?.relative).toBe("projects/alpha.md");
    expect(match.ambiguous).toBe(true);
  });

  it("falls back to a path-like title", () => {
    const match = findNoteByTitle(notes, "archive/alpha");
    expect(match.note?.relative).toBe("archive/alpha.md");
    expect(match.ambiguous).toBe(false);
  });

  it("ignores an .md suffix and unknown titles", () => {
    expect(findNoteByTitle(notes, "Beta.md").note?.relative).toBe(
      "projects/beta.md",
    );
    expect(findNoteByTitle(notes, "Missing").note).toBeUndefined();
    expect(findNoteByTitle(notes, "   ").note).toBeUndefined();
  });
});

describe("resolvePreviewLink", () => {
  const notes = [
    note("projects/alpha.md", "Alpha"),
    note("archive/alpha.md", "Alpha"),
    note("projects/beta.md", "Beta"),
    note("daily/today.md", "Today"),
  ];

  it("resolves relative Markdown links against the current note", () => {
    const action = resolvePreviewLink("beta.md", null, "projects/alpha.md", notes);
    expect(action).toMatchObject({ kind: "note", heading: "", ambiguous: false });
    if (action.kind === "note") expect(action.note.relative).toBe("projects/beta.md");
  });

  it("resolves links that climb out of the folder and carry a heading", () => {
    const action = resolvePreviewLink("../daily/today.md#Plan", null, "projects/beta.md", notes);
    expect(action).toMatchObject({ kind: "note", heading: "Plan" });
    if (action.kind === "note") expect(action.note.relative).toBe("daily/today.md");
  });

  it("resolves wiki links and reports duplicate titles", () => {
    const action = resolvePreviewLink("#", "Alpha", "elsewhere/note.md", notes);
    expect(action).toMatchObject({ kind: "note", ambiguous: true });
    if (action.kind === "note") expect(action.note.title).toBe("Alpha");
  });

  it("resolves wiki links with an alias-free heading against the same folder", () => {
    const action = resolvePreviewLink("#", "Alpha#Intro", "projects/x.md", notes);
    expect(action).toMatchObject({ kind: "note", heading: "Intro", ambiguous: false });
    if (action.kind === "note") expect(action.note.relative).toBe("projects/alpha.md");
  });

  it("reports unresolved wiki and Markdown links", () => {
    expect(resolvePreviewLink("#", "Missing", "", notes)).toEqual({
      kind: "unresolved",
      target: "Missing",
    });
    expect(resolvePreviewLink("missing.md", null, "projects/alpha.md", notes)).toEqual({
      kind: "unresolved",
      target: "missing.md",
    });
  });

  it("classifies external, blocked, and anchor-only links", () => {
    expect(resolvePreviewLink("https://example.com", null, "", notes)).toEqual({
      kind: "external",
      href: "https://example.com",
    });
    expect(resolvePreviewLink("javascript:alert(1)", null, "", notes)).toEqual({
      kind: "blocked",
    });
    expect(resolvePreviewLink("#Intro", null, "projects/alpha.md", notes)).toEqual({
      kind: "heading",
      heading: "Intro",
    });
    expect(resolvePreviewLink("", null, "", notes)).toEqual({ kind: "none" });
  });
});

describe("resolveMediaRelative", () => {
  it("resolves vault-relative image sources", () => {
    expect(resolveMediaRelative("daily/today.md", "img/pic.png")).toBe(
      "daily/img/pic.png",
    );
    expect(resolveMediaRelative("daily/today.md", "../assets/a%20b.jpg")).toBe(
      "assets/a b.jpg",
    );
    expect(resolveMediaRelative("daily/today.md", "/media/x.webp")).toBe(
      "media/x.webp",
    );
  });

  it("ignores remote, inline, and already-resolved sources", () => {
    expect(resolveMediaRelative("a.md", "https://example.com/x.png")).toBeNull();
    expect(resolveMediaRelative("a.md", "data:image/png;base64,AAAA")).toBeNull();
    expect(resolveMediaRelative("a.md", "blob:http://localhost/123")).toBeNull();
    expect(resolveMediaRelative("a.md", "")).toBeNull();
  });
});

describe("imageMimeType", () => {
  it("maps common image extensions", () => {
    expect(imageMimeType("a.png")).toBe("image/png");
    expect(imageMimeType("dir/b.JPG")).toBe("image/jpeg");
    expect(imageMimeType("c.svg")).toBe("image/svg+xml");
    expect(imageMimeType("d.webp")).toBe("image/webp");
  });

  it("falls back for unknown extensions", () => {
    expect(imageMimeType("file.xyz")).toBe("application/octet-stream");
    expect(imageMimeType("noextension")).toBe("application/octet-stream");
  });
});
