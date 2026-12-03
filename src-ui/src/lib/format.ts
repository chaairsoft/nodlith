/**
 * A single replacement plus the selection that should follow it.
 * Positions are offsets into the document that was passed in.
 */
export interface FormatEdit {
  from: number;
  to: number;
  text: string;
  selectionStart: number;
  selectionEnd: number;
}

/**
 * Wrap the selection in `prefix`/`suffix`, or remove the markers when the
 * selection is already wrapped. The placeholder is selected so the user can
 * type over it.
 */
export function toggleInlineFormat(
  doc: string,
  from: number,
  to: number,
  prefix: string,
  suffix: string = prefix,
  placeholder = "text",
): FormatEdit {
  const start = Math.min(from, to);
  const end = Math.max(from, to);
  const selected = doc.slice(start, end);
  const wrapped =
    selected.length > 0 &&
    start >= prefix.length &&
    doc.slice(start - prefix.length, start) === prefix &&
    doc.slice(end, end + suffix.length) === suffix;

  if (wrapped) {
    const outerStart = start - prefix.length;
    return {
      from: outerStart,
      to: end + suffix.length,
      text: selected,
      selectionStart: outerStart,
      selectionEnd: outerStart + selected.length,
    };
  }

  const body = selected.length > 0 ? selected : placeholder;
  const bodyStart = start + prefix.length;
  return {
    from: start,
    to: end,
    text: `${prefix}${body}${suffix}`,
    selectionStart: bodyStart,
    selectionEnd: bodyStart + body.length,
  };
}

/**
 * Turn the selection into a Markdown link and select the `url` placeholder so
 * the destination can be typed immediately.
 */
export function insertLink(
  doc: string,
  from: number,
  to: number,
  placeholder = "text",
): FormatEdit {
  const start = Math.min(from, to);
  const end = Math.max(from, to);
  const label = doc.slice(start, end) || placeholder;
  const text = `[${label}](url)`;
  const urlStart = start + label.length + 3;
  return {
    from: start,
    to: end,
    text,
    selectionStart: urlStart,
    selectionEnd: urlStart + 3,
  };
}

/**
 * A compact byte size for download progress: `980 KB`, `45.2 MB`.
 * Uses 1024-based units, the same as the sizes the updater reports.
 */
export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return "0 KB";
  const units = ["B", "KB", "MB", "GB"];
  const exponent = Math.min(
    units.length - 1,
    Math.floor(Math.log(bytes) / Math.log(1024)),
  );
  const value = bytes / 1024 ** exponent;
  const digits = exponent === 0 ? 0 : value >= 100 ? 0 : 1;
  return `${value.toFixed(digits)} ${units[exponent]}`;
}
