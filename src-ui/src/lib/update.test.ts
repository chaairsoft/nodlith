import { describe, expect, it } from "vitest";
import { updateFailure, updateIssueKey } from "./update";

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
