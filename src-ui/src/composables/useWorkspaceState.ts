import { computed, ref, type Ref } from "vue";
import { buildTree } from "../lib/tree";
import { createWorkspace } from "../workspace";

/**
 * The workspace plus the derived values the shell reads on every render.
 * Keeping them together avoids recalculating the same tree and dirty sets in
 * several templates while `workspace.ts` remains the single state owner.
 */
export function useWorkspaceState(
  latinStack: Ref<string>,
  arabicStack: Ref<string>,
) {
  const workspace = createWorkspace();
  const { vault, notes, active, content, savedContent, buffers } = workspace;
  const search = ref("");

  const dirty = computed(() => {
    if (!active.value) return false;
    const buffer = buffers[active.value.path];
    return buffer
      ? buffer.content !== buffer.saved
      : content.value !== savedContent.value;
  });
  const dirtyPaths = computed(() =>
    Object.entries(buffers)
      .filter(([, buffer]) => buffer.content !== buffer.saved)
      .map(([path]) => path),
  );
  const dirtyAny = computed(() => dirtyPaths.value.length > 0);

  // Quick-open filtering only affects the palette. The explorer always shows
  // the whole vault, so typing a query never hides files from the tree.
  const paletteNotes = computed(() => {
    const query = search.value.trim().toLowerCase();
    if (!query) return notes.value;
    return notes.value.filter(
      (note) =>
        note.title.toLowerCase().includes(query) ||
        note.relative.toLowerCase().includes(query),
    );
  });
  const tree = computed(() =>
    buildTree(notes.value, vault.value?.folders ?? []),
  );
  const activeLines = computed(() => content.value.split("\n").length);
  const activeBytes = computed(
    () => new TextEncoder().encode(content.value).length,
  );
  const quickResults = computed(() => paletteNotes.value.slice(0, 60));
  const noteFontFamily = computed(
    () =>
      `${latinStack.value}, ${arabicStack.value}, "Noto Sans Arabic", system-ui, sans-serif`,
  );

  return {
    workspace,
    search,
    dirty,
    dirtyPaths,
    dirtyAny,
    paletteNotes,
    tree,
    activeLines,
    activeBytes,
    quickResults,
    noteFontFamily,
  };
}
