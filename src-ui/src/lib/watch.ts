export type VaultChangeKind = "created" | "modified" | "removed";

export type ExternalTabAction = "reload" | "conflict" | "missing";

/**
 * What to do with an open tab when its file changed outside the app.
 *
 * A removed file wins over dirtiness: the buffer has nowhere left to be saved,
 * so the interface must tell the user instead of reloading or overwriting.
 */
export function externalTabAction(
  kind: VaultChangeKind,
  dirty: boolean,
): ExternalTabAction {
  if (kind === "removed") return "missing";
  return dirty ? "conflict" : "reload";
}
