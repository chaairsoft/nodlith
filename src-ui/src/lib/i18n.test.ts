import { describe, expect, it } from "vitest";
import ar from "../locales/ar.json";
import en from "../locales/en.json";
import { translate, translateFormat } from "./i18n";

describe("i18n", () => {
  it("keeps Arabic and English keys in sync", () => {
    expect(Object.keys(ar).sort()).toEqual(Object.keys(en).sort());
  });

  it("does not ship empty translations", () => {
    for (const value of Object.values(en)) {
      expect(value.trim().length).toBeGreaterThan(0);
    }
    for (const value of Object.values(ar)) {
      expect(value.trim().length).toBeGreaterThan(0);
    }
  });

  it("translates and interpolates", () => {
    expect(translate("ar", "trash")).toBe("سلة المهملات");
    expect(translateFormat("en", "vaultStats", { count: 2 })).toBe(
      "2 notes · local",
    );
  });
});
