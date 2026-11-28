import { describe, expect, it } from "vitest";
import { MAX_RESTORED_TABS, restorableFolders, restorableTabs } from "./session";
import type { NoteMeta, Session } from "../types";

function note(relative: string): NoteMeta {
  return {
    path: `/vault/${relative}`,
    title: relative.split("/").pop() ?? relative,
    relative,
    bytes: 1,
    tags: [],
  };
}

function session(overrides: Partial<Session> = {}): Session {
  return {
    version: 1,
    tabs: [],
    active: null,
    modes: {},
    expanded: [],
    ...overrides,
  };
}

describe("restorableTabs", () => {
  it("skips notes that no longer exist and keeps tab order", () => {
    const notes = [note("a.md"), note("b.md")];
    const restored = restorableTabs(
      session({ tabs: ["b.md", "gone.md", "a.md"] }),
      notes,
    );
    expect(restored.map((item) => item.relative)).toEqual(["b.md", "a.md"]);
  });

  it("drops duplicates by absolute path", () => {
    const notes = [note("a.md")];
    expect(restorableTabs(session({ tabs: ["a.md", "a.md"] }), notes)).toHaveLength(1);
  });

  it("stops at the cap", () => {
    const tabs = Array.from({ length: MAX_RESTORED_TABS + 10 }, (_, index) => `n-${index}.md`);
    const notes = tabs.map(note);
    expect(restorableTabs(session({ tabs }), notes)).toHaveLength(MAX_RESTORED_TABS);
  });
});

describe("restorableFolders", () => {
  it("keeps only folders that still exist", () => {
    const restored = restorableFolders(
      session({ expanded: ["notes", "gone"] }),
      ["notes", "other"],
    );
    expect(restored).toEqual(["notes"]);
  });
});
