import { computed, nextTick, ref, type Ref } from "vue";
import { api } from "../api";
import { contentQueryReady } from "../lib/search";
import { translateFormat, type MessageKey } from "../lib/i18n";
import type {
  AppView,
  GraphData,
  Language,
  NoteMeta,
  SearchHit,
  TagGroup,
  TrashEntry,
  VaultSummary,
} from "../types";

export interface ViewsDeps {
  language: Ref<Language>;
  search: Ref<string>;
  notes: Ref<NoteMeta[]>;
  vault: Ref<VaultSummary | null>;
  expanded: Ref<Set<string>>;
  canRedo: Ref<boolean>;
  view: Ref<AppView>;
  modal: Ref<unknown>;
  notify: (message: string, tone: "info" | "success" | "warning" | "error") => void;
  errorMessage: (error: unknown) => string;
  openNote: (note: NoteMeta) => Promise<void>;
  refreshVault: () => Promise<void>;
  vaultRelative: (path: string) => string;
}

/** Graph, tag, content-search, and trash views. */
export function useViews(deps: ViewsDeps) {
  const graph = ref<GraphData>({ nodes: [], edges: [] });
  const graphMode = ref<"folders" | "links">("folders");
  const graphExpanded = ref<Set<string>>(new Set());
  const graphView = ref<{ relayout: () => void } | null>(null);
  const selectedGraphNode = ref<string | null>(null);

  const searchResults = ref<SearchHit[]>([]);
  const searchLoading = ref(false);
  const tagGroups = ref<TagGroup[]>([]);
  const tagsLoading = ref(false);
  let searchRequest = 0;

  const trashEntries = ref<TrashEntry[]>([]);
  const trashLoading = ref(false);
  const pendingPurge = ref<TrashEntry | null>(null);

  const tFormat = (key: MessageKey, values: Record<string, string | number>) =>
    translateFormat(deps.language.value, key, values);

  const selectedGraph = computed(() => {
    if (!selectedGraphNode.value) return null;
    const node = graph.value.nodes.find(
      (item) => item.id === selectedGraphNode.value,
    );
    if (!node) return null;
    const links = graph.value.edges
      .filter((edge) => edge.target === node.id)
      .map((edge) => graph.value.nodes.find((item) => item.id === edge.source))
      .filter((item): item is NonNullable<typeof item> => Boolean(item));
    return { node, backlinks: links };
  });

  function graphNote(id: string): NoteMeta | undefined {
    return deps.notes.value.find((note) => note.path === id);
  }

  function toggleGraphFolder(path: string) {
    const next = new Set(graphExpanded.value);
    if (next.has(path)) next.delete(path);
    else next.add(path);
    graphExpanded.value = next;
  }

  function collapseGraphFolders() {
    graphExpanded.value = new Set();
  }

  async function revealInExplorer(note: NoteMeta) {
    const parts = note.relative.split("/");
    const next = new Set(deps.expanded.value);
    for (let index = 0; index < parts.length - 1; index += 1) {
      next.add(parts.slice(0, index + 1).join("/"));
    }
    deps.expanded.value = next;
    await deps.openNote(note);
    await nextTick();
    const row = document.querySelector<HTMLElement>(
      `[data-tree-path="${CSS.escape(note.relative)}"]`,
    );
    row?.scrollIntoView({ block: "center" });
  }

  async function openGraphNode(id: string) {
    const note = graphNote(id);
    if (note) await deps.openNote(note);
  }

  async function revealGraphNode(id: string) {
    const note = graphNote(id);
    if (note) await revealInExplorer(note);
  }

  async function showGraph() {
    deps.view.value = "graph";
    try {
      graph.value = await api.graph();
    } catch (error) {
      deps.notify(deps.errorMessage(error), "error");
    }
  }

  function openSearchHit(hit: SearchHit) {
    const note = deps.notes.value.find((item) => item.path === hit.path);
    if (note) void deps.openNote(note);
  }

  /** Search note bodies. Only runs for the content mode of quick open. */
  async function runSearch() {
    const query = deps.search.value.trim();
    if (!deps.vault.value || !contentQueryReady(query)) {
      searchResults.value = [];
      searchLoading.value = false;
      return;
    }
    const request = ++searchRequest;
    searchLoading.value = true;
    try {
      const hits = await api.search(query);
      // Ignore a slow response that a newer query already replaced.
      if (request === searchRequest) searchResults.value = hits;
    } catch (error) {
      if (request === searchRequest) deps.notify(deps.errorMessage(error), "error");
    } finally {
      if (request === searchRequest) searchLoading.value = false;
    }
  }

  async function showTags() {
    deps.view.value = "tags";
    tagsLoading.value = true;
    try {
      tagGroups.value = await api.tags();
    } catch (error) {
      deps.notify(deps.errorMessage(error), "error");
    } finally {
      tagsLoading.value = false;
    }
  }

  async function showTrash() {
    deps.view.value = "trash";
    await loadTrash();
  }

  async function loadTrash() {
    if (!deps.vault.value) {
      trashEntries.value = [];
      return;
    }
    trashLoading.value = true;
    try {
      trashEntries.value = await api.listTrash();
    } catch (error) {
      deps.notify(deps.errorMessage(error), "error");
    } finally {
      trashLoading.value = false;
    }
  }

  async function restoreEntry(entry: TrashEntry) {
    try {
      const restored = await api.restoreTrash(entry.id);
      await deps.refreshVault();
      await loadTrash();
      deps.notify(
        tFormat("restoredTo", {
          path: deps.vaultRelative(restored) || restored,
        }),
        "success",
      );
      const note = deps.notes.value.find((item) => item.path === restored);
      if (note) await deps.openNote(note);
    } catch (error) {
      deps.notify(deps.errorMessage(error), "error");
    }
  }

  function requestPurge(entry: TrashEntry) {
    pendingPurge.value = entry;
    deps.modal.value = "purge";
  }

  async function confirmPurge() {
    const entry = pendingPurge.value;
    if (!entry) return;
    try {
      await api.purgeTrash(entry.id);
      deps.canRedo.value = false;
      pendingPurge.value = null;
      deps.modal.value = null;
      await loadTrash();
    } catch (error) {
      deps.notify(deps.errorMessage(error), "error");
    }
  }

  function requestEmptyTrash() {
    if (trashEntries.value.length > 0) {
      deps.modal.value = "empty-trash";
    }
  }

  async function confirmEmptyTrash() {
    try {
      const count = await api.emptyTrash();
      deps.canRedo.value = false;
      deps.modal.value = null;
      trashEntries.value = [];
      deps.notify(tFormat("trashEmptied", { count }), "success");
    } catch (error) {
      deps.notify(deps.errorMessage(error), "error");
    }
  }

  return {
    graph,
    graphMode,
    graphExpanded,
    graphView,
    selectedGraphNode,
    selectedGraph,
    openGraphNode,
    revealGraphNode,
    toggleGraphFolder,
    collapseGraphFolders,
    showGraph,
    searchResults,
    searchLoading,
    openSearchHit,
    runSearch,
    tagGroups,
    tagsLoading,
    showTags,
    trashEntries,
    trashLoading,
    pendingPurge,
    showTrash,
    loadTrash,
    restoreEntry,
    requestPurge,
    confirmPurge,
    requestEmptyTrash,
    confirmEmptyTrash,
  };
}
