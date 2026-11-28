import { describe, expect, it } from "vitest";
import { buildFolderMap, folderId, type FolderMapModel } from "./folderMap";
import type { NoteMeta } from "../types";

function note(relative: string, title = relative): NoteMeta {
  return {
    path: `/vault/${relative}`,
    title,
    relative,
    bytes: 1,
    tags: [],
  };
}

function edgeSet(model: FolderMapModel): string[] {
  return model.edges
    .map((edge) => {
      const [a, b] = [edge.source, edge.target].sort();
      return `${a} <-> ${b}:${edge.weight}`;
    })
    .sort();
}

const notes = [
  note("a.md", "Root A"),
  note("projects/p1.md", "P1"),
  note("projects/p2.md", "P2"),
  note("projects/deep/d1.md", "D1"),
  note("archive/x.md", "X"),
];
const folders = ["projects", "projects/deep", "archive"];
const edges = [
  { source: "/vault/a.md", target: "/vault/projects/p1.md" },
  { source: "/vault/projects/p1.md", target: "/vault/projects/p2.md" },
  { source: "/vault/projects/p2.md", target: "/vault/archive/x.md" },
  { source: "/vault/projects/p1.md", target: "/vault/projects/deep/d1.md" },
  { source: "/vault/archive/x.md", target: "/vault/a.md" },
];

describe("buildFolderMap", () => {
  it("shows one cluster per folder when everything is collapsed", () => {
    const model = buildFolderMap({
      notes,
      folders,
      edges,
      expanded: new Set(),
    });

    expect(model.groups).toBe(3);
    expect(model.nodes.every((node) => node.kind === "folder")).toBe(true);
    // Nested folders stay hidden until their parent is expanded.
    expect(model.nodes.map((node) => node.relative).sort()).toEqual([
      "",
      "archive",
      "projects",
    ]);
  });

  it("aggregates folder-to-folder links and skips same-folder links", () => {
    const model = buildFolderMap({
      notes,
      folders,
      edges,
      expanded: new Set(),
    });

    // projects/p1 -> projects/deep/d1 folds into the projects cluster, so it
    // becomes a same-folder link and disappears.
    expect(edgeSet(model)).toEqual([
      "folder: <-> folder:archive:1",
      "folder: <-> folder:projects:1",
      "folder:archive <-> folder:projects:1",
    ]);
  });

  it("reveals notes and note-level links when a folder is expanded", () => {
    const model = buildFolderMap({
      notes,
      folders,
      edges,
      expanded: new Set(["", "projects"]),
    });

    const visibleNotes = model.nodes.filter((node) => node.kind === "note");
    expect(visibleNotes.map((node) => node.relative).sort()).toEqual([
      "a.md",
      "projects/p1.md",
      "projects/p2.md",
    ]);

    expect(edgeSet(model)).toEqual([
      "/vault/a.md <-> /vault/projects/p1.md:1",
      "/vault/a.md <-> folder:archive:1",
      "/vault/projects/p1.md <-> /vault/projects/p2.md:1",
      "/vault/projects/p1.md <-> folder:projects/deep:1",
      "/vault/projects/p2.md <-> folder:archive:1",
    ]);
  });

  it("counts every note in its folder, including nested folders separately", () => {
    const model = buildFolderMap({
      notes,
      folders,
      edges,
      expanded: new Set(),
    });
    const counts = Object.fromEntries(
      model.nodes.map((node) => [node.relative, node.count]),
    );
    expect(counts[""]).toBe(1);
    expect(counts.projects).toBe(2);
    expect(counts.archive).toBe(1);
    expect(counts["projects/deep"]).toBeUndefined();
  });

  it("reveals child folders only when the parent is expanded", () => {
    const model = buildFolderMap({
      notes,
      folders,
      edges,
      expanded: new Set(["projects"]),
    });
    expect(
      model.nodes
        .filter((node) => node.kind === "folder")
        .map((node) => node.relative)
        .sort(),
    ).toEqual(["", "archive", "projects", "projects/deep"]);
  });

  it("places note clusters under their folder chip", () => {
    const model = buildFolderMap({
      notes,
      folders,
      edges,
      expanded: new Set(["projects"]),
    });
    const folder = model.nodes.find((node) => node.id === folderId("projects"))!;
    const children = model.nodes.filter(
      (node) => node.kind === "note" && node.relative?.startsWith("projects/"),
    );
    expect(children).toHaveLength(2);
    for (const child of children) {
      expect(child.y).toBeGreaterThan(folder.y);
    }
  });

  it("is deterministic", () => {
    const input = {
      notes,
      folders,
      edges,
      expanded: new Set(["projects"]),
    };
    expect(buildFolderMap(input)).toEqual(buildFolderMap(input));
  });

  it("handles an empty vault and root-only vaults", () => {
    expect(
      buildFolderMap({ notes: [], folders: [], edges: [], expanded: new Set() }),
    ).toEqual({ nodes: [], edges: [], groups: 0 });

    const rootOnly = buildFolderMap({
      notes: [note("a.md")],
      folders: [],
      edges: [],
      expanded: new Set(),
    });
    expect(rootOnly.groups).toBe(1);
    expect(rootOnly.nodes[0]?.id).toBe(folderId(""));
    expect(rootOnly.edges).toEqual([]);
  });

  it("infers parent folders that are missing from the folder list", () => {
    const collapsed = buildFolderMap({
      notes: [note("a/b/c/note.md", "Deep")],
      folders: [],
      edges: [],
      expanded: new Set(),
    });
    expect(collapsed.nodes.map((node) => node.relative)).toEqual(["a"]);

    const expanded = buildFolderMap({
      notes: [note("a/b/c/note.md", "Deep")],
      folders: [],
      edges: [],
      expanded: new Set(["a", "a/b"]),
    });
    expect(expanded.nodes.map((node) => node.relative).sort()).toEqual([
      "a",
      "a/b",
      "a/b/c",
    ]);
  });

  it("ignores edges that point at unknown notes", () => {
    const model = buildFolderMap({
      notes: [note("a.md")],
      folders: [],
      edges: [{ source: "/vault/a.md", target: "/vault/missing.md" }],
      expanded: new Set([""]),
    });
    expect(model.edges).toEqual([]);
  });
});
