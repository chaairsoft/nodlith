import { describe, expect, it } from "vitest";
import {
  TOAST_LIMIT,
  pushToast,
  removeToast,
  toastDuration,
} from "./toasts";
import type { ToastMessage } from "../types";

function toast(id: number, tone: ToastMessage["tone"] = "info"): ToastMessage {
  return { id, message: `toast ${id}`, tone };
}

describe("toastDuration", () => {
  it("keeps errors on screen longest", () => {
    expect(toastDuration("error")).toBeGreaterThan(toastDuration("warning"));
    expect(toastDuration("warning")).toBeGreaterThan(toastDuration("info"));
  });

  it("uses the same duration for info and success", () => {
    expect(toastDuration("success")).toBe(toastDuration("info"));
  });
});

describe("pushToast", () => {
  it("appends a toast when the stack has room", () => {
    const result = pushToast([toast(1)], toast(2));
    expect(result.toasts.map((item) => item.id)).toEqual([1, 2]);
    expect(result.dropped).toEqual([]);
  });

  it("drops the oldest toast once the limit is exceeded", () => {
    const full = Array.from({ length: TOAST_LIMIT }, (_, index) => toast(index));
    const result = pushToast(full, toast(99));

    expect(result.toasts).toHaveLength(TOAST_LIMIT);
    expect(result.toasts[0]?.id).toBe(1);
    expect(result.toasts.at(-1)?.id).toBe(99);
    expect(result.dropped.map((item) => item.id)).toEqual([0]);
  });

  it("honors a custom limit", () => {
    const result = pushToast([toast(1), toast(2)], toast(3), 2);
    expect(result.toasts.map((item) => item.id)).toEqual([2, 3]);
    expect(result.dropped.map((item) => item.id)).toEqual([1]);
  });
});

describe("removeToast", () => {
  it("removes only the matching toast", () => {
    const result = removeToast([toast(1), toast(2), toast(3)], 2);
    expect(result.map((item) => item.id)).toEqual([1, 3]);
  });

  it("ignores unknown ids", () => {
    const list = [toast(1)];
    expect(removeToast(list, 42)).toEqual(list);
  });
});
