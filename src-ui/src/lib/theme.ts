import type { ResolvedTheme, Theme } from "../types";

/**
 * Resolve a stored theme preference to the theme that should be painted.
 * `system` follows the operating system and updates live.
 */
export function resolveTheme(
  preference: Theme,
  systemPrefersDark: boolean,
): ResolvedTheme {
  if (preference === "system") return systemPrefersDark ? "dark" : "light";
  return preference;
}
