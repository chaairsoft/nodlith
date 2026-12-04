import { ref, watch, type Ref } from "vue";
import { contentQueryReady } from "../lib/search";
import type { NoteMeta, SearchHit, SearchMode } from "../types";

export interface QuickOpenDeps {
  search: Ref<string>;
  searchResults: Ref<SearchHit[]>;
  searchLoading: Ref<boolean>;
  runSearch: () => Promise<void>;
  openNote: (note: NoteMeta) => Promise<void>;
}

/** The quick-open palette state and its content-search debounce. */
export function useQuickOpen(deps: QuickOpenDeps) {
  const quickOpen = ref(false);
  const paletteMode = ref<SearchMode>("files");
  let searchTimer: number | undefined;

  function openQuickOpen(mode: SearchMode = "files") {
    paletteMode.value = mode;
    quickOpen.value = true;
  }

  function closeQuickOpen() {
    quickOpen.value = false;
    paletteMode.value = "files";
    deps.search.value = "";
    deps.searchResults.value = [];
    deps.searchLoading.value = false;
  }

  function openQuickResult(note: NoteMeta) {
    closeQuickOpen();
    void deps.openNote(note);
  }

  watch([deps.search, paletteMode], () => {
    if (searchTimer) window.clearTimeout(searchTimer);
    if (paletteMode.value !== "content") return;
    if (!contentQueryReady(deps.search.value)) {
      deps.searchResults.value = [];
      deps.searchLoading.value = false;
      return;
    }
    searchTimer = window.setTimeout(() => void deps.runSearch(), 180);
  });

  return {
    quickOpen,
    paletteMode,
    openQuickOpen,
    closeQuickOpen,
    openQuickResult,
  };
}
