import { describe, expect, it } from "vitest";
import { contentQueryReady } from "./search";

describe("contentQueryReady", () => {
  it("waits for two non-space characters", () => {
    expect(contentQueryReady("a")).toBe(false);
    expect(contentQueryReady(" a ")).toBe(false);
    expect(contentQueryReady("ab")).toBe(true);
    expect(contentQueryReady("  ab  ")).toBe(true);
  });

  it("rejects an empty query", () => {
    expect(contentQueryReady("")).toBe(false);
    expect(contentQueryReady("   ")).toBe(false);
  });
});
