import type { ToastMessage, ToastTone } from "../types";

export const TOAST_LIMIT = 5;

const DURATIONS: Record<ToastTone, number> = {
  info: 4000,
  success: 4000,
  warning: 6000,
  error: 7000,
};

/** How long a toast stays on screen before it dismisses itself. */
export function toastDuration(tone: ToastTone): number {
  return DURATIONS[tone];
}

/**
 * Append a toast, dropping the oldest entries once the stack exceeds `limit`.
 * Returns the toasts that should no longer be displayed, so callers can clear
 * their timers.
 */
export function pushToast(
  toasts: ToastMessage[],
  toast: ToastMessage,
  limit = TOAST_LIMIT,
): { toasts: ToastMessage[]; dropped: ToastMessage[] } {
  const next = [...toasts, toast];
  if (next.length <= limit) return { toasts: next, dropped: [] };
  const overflow = next.length - limit;
  return { toasts: next.slice(overflow), dropped: next.slice(0, overflow) };
}

/** Remove one toast by id; unknown ids leave the list untouched. */
export function removeToast(
  toasts: ToastMessage[],
  id: number,
): ToastMessage[] {
  return toasts.filter((toast) => toast.id !== id);
}
