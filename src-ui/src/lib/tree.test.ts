import { describe, expect, it } from "vitest";
import { ancestorsOf, buildTree, rootDirectories } from "./tree";
import type { NoteMeta } from "../types";

function note(relative: string): NoteMeta {
  return {
    path: `/vault/${relative}`,
    title: relative.split("/").pop()!.replace(/\.md$/, ""),
    relative,
    bytes: 1,
    tags: [],
  };
}

describe("buildTree", () => {
  it("groups notes into directories with directories first", () => {
    const tree = buildTree([
      note("README.md"),
      note("ar/مرحبا.md"),
      note("ar/لهجات/مصري.md"),
    ]);
    expect(tree[0].isDir).toBe(true);
    expect(tree[0].name).toBe("ar");
    expect(tree[0].children[0].isDir).toBe(true);
    expect(tree[0].children[0].name).toBe("لهجات");
    expect(tree[1].name).toBe("README");
    expect(rootDirectories(tree)).toEqual(["ar"]);
  });

  it("keeps one node per note path", () => {
    const tree = buildTree([note("a.md"), note("a.md")]);
    expect(tree).toHaveLength(1);
    expect(tree[0].note?.relative).toBe("a.md");
  });
});

describe("buildTree folders", () => {
  it("includes empty folders that have no notes", () => {
    const tree = buildTree([], ["Archive", "Projects/Ideas"]);
    expect(tree.map((node) => node.name)).toEqual(["Archive", "Projects"]);
    const projects = tree.find((node) => node.name === "Projects");
    expect(projects?.isDir).toBe(true);
    expect(projects?.children.map((node) => node.name)).toEqual(["Ideas"]);
  });
});

describe("ancestorsOf", () => {
  it("lists the folders that contain a note, outermost first", () => {
    expect(ancestorsOf("a/b/c.md")).toEqual(["a", "a/b"]);
    expect(ancestorsOf("a/c.md")).toEqual(["a"]);
  });

  it("returns nothing for a root note or an empty path", () => {
    expect(ancestorsOf("c.md")).toEqual([]);
    expect(ancestorsOf("")).toEqual([]);
  });

  it("ignores leading and repeated separators", () => {
    expect(ancestorsOf("/a//b/c.md")).toEqual(["a", "a/b"]);
  });
});
