<script setup lang="ts">
import { ref } from "vue";
import Minimize2 from "lucide-vue-next/dist/esm/icons/minimize-2";
import RefreshCw from "lucide-vue-next/dist/esm/icons/refresh-cw";
import FolderMap from "../graph/FolderMap.vue";
import GraphView from "../graph/GraphView.vue";
import { translate, translateFormat, type MessageKey } from "../../lib/i18n";
import type {
  GraphData,
  GraphNode,
  Language,
  NoteMeta,
  ResolvedTheme,
} from "../../types";

const props = defineProps<{
  language: Language;
  notes: NoteMeta[];
  folders: string[];
  graph: GraphData;
  graphMode: "folders" | "links";
  graphExpanded: Set<string>;
  selectedGraph: { node: GraphNode; backlinks: GraphNode[] } | null;
  activePath?: string;
  effectiveTheme: ResolvedTheme;
}>();

const emit = defineEmits<{
  "update:graph-mode": [mode: "folders" | "links"];
  "toggle-folder": [path: string];
  select: [id: string];
  open: [note: NoteMeta];
  "open-graph-node": [id: string];
  "reveal-graph-node": [id: string];
  "collapse-folders": [];
}>();

const graphView = ref<{ relayout: () => void } | null>(null);

const t = (key: MessageKey) => translate(props.language, key);
</script>

<template>
  <div class="graph-page">
    <div class="graph-header">
      <div>
        <h2>{{ t("graph") }}</h2>
        <p>
          {{
            translateFormat(language, "graphStats", {
              notes: graph.nodes.length,
              links: graph.edges.length,
            })
          }}
        </p>
      </div>
      <div class="graph-actions">
        <div class="segmented" role="tablist">
          <button
            role="tab"
            :aria-selected="graphMode === 'folders'"
            :class="{ active: graphMode === 'folders' }"
            @click="$emit('update:graph-mode', 'folders')"
          >
            {{ t("graphFolders") }}
          </button>
          <button
            role="tab"
            :aria-selected="graphMode === 'links'"
            :class="{ active: graphMode === 'links' }"
            @click="$emit('update:graph-mode', 'links')"
          >
            {{ t("graphAllLinks") }}
          </button>
        </div>
        <button
          v-if="graphMode === 'folders'"
          class="ghost-button"
          @click="$emit('collapse-folders')"
        >
          <Minimize2 :size="14" /> {{ t("collapseAll") }}
        </button>
        <button v-else class="ghost-button" @click="graphView?.relayout()">
          <RefreshCw :size="14" /> {{ t("relayout") }}
        </button>
      </div>
    </div>
    <FolderMap
      v-if="graphMode === 'folders'"
      :notes="notes"
      :folders="folders"
      :edges="graph.edges"
      :expanded="graphExpanded"
      :active-path="activePath"
      :theme="effectiveTheme"
      :root-label="t('vaultRoot')"
      @toggle-folder="$emit('toggle-folder', $event)"
      @select="$emit('select', $event)"
      @open="$emit('open', $event)"
    />
    <GraphView
      v-else
      ref="graphView"
      :data="graph"
      :theme="effectiveTheme"
      @select="$emit('select', $event)"
    />
    <div v-if="selectedGraph" class="graph-selection">
      <strong>{{ selectedGraph.node.label }}</strong>
      <span>
        {{
          translateFormat(language, "backlinksCount", {
            count: selectedGraph.backlinks.length,
          })
        }}
      </span>
      <div class="graph-selection-actions">
        <button
          class="ghost-button"
          @click="$emit('open-graph-node', selectedGraph.node.id)"
        >
          {{ t("openAction") }}
        </button>
        <button
          class="ghost-button"
          @click="$emit('reveal-graph-node', selectedGraph.node.id)"
        >
          {{ t("revealInExplorer") }}
        </button>
      </div>
      <div v-if="selectedGraph.backlinks.length" class="backlinks">
        <button
          v-for="item in selectedGraph.backlinks"
          :key="item.id"
          class="link-row"
          @click="$emit('open-graph-node', item.id)"
        >
          {{ item.label }}
        </button>
      </div>
    </div>
  </div>
</template>
