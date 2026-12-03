import type { MessageKey } from "./i18n";
import type { UpdateFailure, UpdateFailureReason } from "../types";

const REASONS: ReadonlySet<string> = new Set([
  "unreachable",
  "invalid",
  "failed",
  "cancelled",
]);

/**
 * Message for a failed update check, grouped by what the user can do about it.
 * The technical detail is never shown in the message itself.
 */
export function updateIssueKey(reason: UpdateFailureReason): MessageKey {
  switch (reason) {
    case "unreachable":
      return "updatesUnreachable";
    case "invalid":
      return "updatesInvalid";
    default:
      return "updateCheckFailed";
  }
}

/**
 * Normalize a rejected command into a failure. Tauri serializes the rejected
 * value, so it is normally `{ reason, detail }`; anything else becomes a
 * generic failure with the raw text kept as detail.
 */
export function updateFailure(error: unknown): UpdateFailure {
  if (typeof error === "object" && error !== null) {
    const candidate = error as { reason?: unknown; detail?: unknown };
    if (typeof candidate.reason === "string" && REASONS.has(candidate.reason)) {
      return {
        reason: candidate.reason as UpdateFailureReason,
        detail: typeof candidate.detail === "string" ? candidate.detail : "",
      };
    }
  }
  return { reason: "failed", detail: typeof error === "string" ? error : "" };
}

/**
 * Turn a release note from the manifest into readable plain text. Manifests
 * written before this existed still carry Markdown headings, backticks, and
 * `-` bullets; the dialog renders one text block, so normalize them here.
 */
export function formatReleaseNotes(notes: string): string {
  return notes
    .replace(/^#{1,6}[ \t]*/gm, "")
    .replace(/\[([^\]]+)\]\(([^)]+)\)/g, "$1 ($2)")
    .replace(/`([^`]+)`/g, "$1")
    .replace(/\*\*([^*]+)\*\*/g, "$1")
    .replace(/__([^_]+)__/g, "$1")
    .replace(/^[ \t]*[-*][ \t]+/gm, "• ")
    .replace(/\n{3,}/g, "\n\n")
    .trim();
}
