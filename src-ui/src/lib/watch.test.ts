import { describe, expect, it } from "vitest";
import { externalTabAction } from "./watch";

describe("externalTabAction", () => {
  it("reloads a clean tab", () => {
    expect(externalTabAction("modified", false)).toBe("reload");
    expect(externalTabAction("created", false)).toBe("reload");
  });

  it("asks before touching a dirty tab", () => {
    expect(externalTabAction("modified", true)).toBe("conflict");
    expect(externalTabAction("created", true)).toBe("conflict");
  });

  it("reports a removed file regardless of edits", () => {
    expect(externalTabAction("removed", false)).toBe("missing");
    expect(externalTabAction("removed", true)).toBe("missing");
  });
});
