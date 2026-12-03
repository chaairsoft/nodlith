import { ref } from "vue";
import { pushToast, removeToast, toastDuration } from "../lib/toasts";
import type { ToastMessage, ToastTone } from "../types";

/**
 * The toast stack and its dismissal timers. `notify` accepts an empty message
 * so callers can pass a value they already trimmed.
 */
export function useToasts() {
  const toasts = ref<ToastMessage[]>([]);
  let counter = 0;
  const timers = new Map<number, number>();

  function dismiss(id: number) {
    const timer = timers.get(id);
    if (timer !== undefined) window.clearTimeout(timer);
    timers.delete(id);
    toasts.value = removeToast(toasts.value, id);
  }

  function notify(message: string, tone: ToastTone = "info") {
    if (!message) return;
    const id = ++counter;
    const { toasts: next, dropped } = pushToast(toasts.value, {
      id,
      message,
      tone,
    });
    for (const toast of dropped) {
      const timer = timers.get(toast.id);
      if (timer !== undefined) window.clearTimeout(timer);
      timers.delete(toast.id);
    }
    toasts.value = next;
    timers.set(
      id,
      window.setTimeout(() => dismiss(id), toastDuration(tone)),
    );
  }

  function dispose() {
    for (const timer of timers.values()) window.clearTimeout(timer);
    timers.clear();
  }

  return { toasts, notify, dismiss, dispose };
}
