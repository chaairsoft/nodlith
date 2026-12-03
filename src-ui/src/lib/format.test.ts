import { describe, expect, it } from "vitest";
import { formatBytes, insertLink, toggleInlineFormat } from "./format";

describe("toggleInlineFormat", () => {
  it("wraps the selection and keeps it selected", () => {
    const doc = "hello world";
    expect(toggleInlineFormat(doc, 6, 11, "**")).toEqual({
      from: 6,
      to: 11,
      text: "**world**",
      selectionStart: 8,
      selectionEnd: 13,
    });
  });

  it("uses and selects a placeholder when nothing is selected", () => {
    expect(toggleInlineFormat("abc", 1, 1, "*")).toEqual({
      from: 1,
      to: 1,
      text: "*text*",
      selectionStart: 2,
      selectionEnd: 6,
    });
  });

  it("unwraps when the selection is already wrapped", () => {
    const doc = "say **bold** now";
    expect(toggleInlineFormat(doc, 6, 10, "**")).toEqual({
      from: 4,
      to: 12,
      text: "bold",
      selectionStart: 4,
      selectionEnd: 8,
    });
  });

  it("normalizes a backwards selection", () => {
    expect(toggleInlineFormat("abcdef", 4, 2, "_").from).toBe(2);
    expect(toggleInlineFormat("abcdef", 4, 2, "_").to).toBe(4);
  });
});

describe("insertLink", () => {
  it("links the selected text and selects the url placeholder", () => {
    expect(insertLink("see docs here", 4, 8)).toEqual({
      from: 4,
      to: 8,
      text: "[docs](url)",
      selectionStart: 11,
      selectionEnd: 14,
    });
  });

  it("inserts a placeholder label when nothing is selected", () => {
    const edit = insertLink("", 0, 0);
    expect(edit.text).toBe("[text](url)");
    expect(edit.selectionStart).toBe(7);
  });
});

describe("formatBytes", () => {
  it("keeps small sizes in kilobytes", () => {
    expect(formatBytes(0)).toBe("0 KB");
    expect(formatBytes(980 * 1024)).toBe("980 KB");
  });

  it("uses one decimal for values under a hundred", () => {
    expect(formatBytes(45.2 * 1024 * 1024)).toBe("45.2 MB");
    expect(formatBytes(9.5 * 1024 * 1024)).toBe("9.5 MB");
  });

  it("drops the decimal for large values", () => {
    expect(formatBytes(512 * 1024 * 1024)).toBe("512 MB");
  });

  it("handles bytes below one kilobyte", () => {
    expect(formatBytes(512)).toBe("512 B");
  });
});
