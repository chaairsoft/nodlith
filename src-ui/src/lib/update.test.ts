import { describe, expect, it } from "vitest";
import { formatReleaseNotes, updateFailure, updateIssueKey } from "./update";

describe("updateIssueKey", () => {
  it("separates connectivity from a bad response", () => {
    expect(updateIssueKey("unreachable")).toBe("updatesUnreachable");
    expect(updateIssueKey("invalid")).toBe("updatesInvalid");
    expect(updateIssueKey("failed")).toBe("updateCheckFailed");
  });
});

describe("updateFailure", () => {
  it("keeps the reason and detail of a serialized failure", () => {
    expect(updateFailure({ reason: "invalid", detail: "bad json" })).toEqual({
      reason: "invalid",
      detail: "bad json",
    });
  });

  it("falls back to a generic failure for unknown rejections", () => {
    expect(updateFailure("boom")).toEqual({ reason: "failed", detail: "boom" });
    expect(updateFailure(undefined)).toEqual({ reason: "failed", detail: "" });
    expect(updateFailure({ reason: "weird" })).toEqual({ reason: "failed", detail: "" });
  });
});

describe("formatReleaseNotes", () => {
  it("removes heading marks and inline code", () => {
    const notes = "### Added\n\n- Export a vault to `ZIP`.\n- **Fast** search.";
    expect(formatReleaseNotes(notes)).toBe(
      "Added\n\n• Export a vault to ZIP.\n• Fast search.",
    );
  });

  it("keeps links usable without Markdown", () => {
    expect(formatReleaseNotes("See [the notes](https://example.com/a).")).toBe(
      "See the notes (https://example.com/a).",
    );
  });

  it("collapses extra blank lines", () => {
    expect(formatReleaseNotes("a\n\n\n\nb")).toBe("a\n\nb");
  });
});
