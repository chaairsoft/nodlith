<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref, watch } from "vue";
import cytoscape, {
  type Core,
  type ElementDefinition,
  type PresetLayoutOptions,
} from "cytoscape";
import type { NoteMeta } from "../../types";
import {
  buildFolderMap,
  FOLDER_HEIGHT,
  FOLDER_WIDTH,
  type FolderMapEdgeInput,
} from "../../lib/folderMap";

const props = defineProps<{
  notes: NoteMeta[];
  folders: string[];
  edges: FolderMapEdgeInput[];
  expanded: Set<string>;
  activePath?: string;
  theme: "dark" | "light";
  rootLabel: string;
}>();

const emit = defineEmits<{
  "toggle-folder": [path: string];
  select: [path: string];
  open: [note: NoteMeta];
}>();

const host = ref<HTMLElement | null>(null);
let cy: Core | null = null;
let observer: ResizeObserver | null = null;
let resizeTimer: number | undefined;

function colors() {
  return props.theme === "dark"
    ? {
        note: "#1f2937",
        noteBorder: "#4b5563",
        accent: "#818cf8",
        edge: "#374151",
        label: "#e5e7eb",
        folderFill: "rgba(129, 140, 248, 0.09)",
        folderBorder: "#4b5563",
        folderLabel: "#cbd5e1",
        background: "#0d1117",
      }
    : {
        note: "#ffffff",
        noteBorder: "#cbd5e1",
        accent: "#4f46e5",
        edge: "#cbd5e1",
        label: "#0f172a",
        folderFill: "rgba(79, 70, 229, 0.06)",
        folderBorder: "#b9c3d1",
        folderLabel: "#334155",
        background: "#f5f7fa",
      };
}

function folderLabel(path: string, count: number): string {
  // Show the path for nested folders so two folders named "archive" stay
  // distinguishable; the vault root has no path and needs the translated name.
  return `${path || props.rootLabel} (${count})`;
}

function elements(): ElementDefinition[] {
  const model = buildFolderMap({
    notes: props.notes,
    folders: props.folders,
    edges: props.edges,
    expanded: props.expanded,
  });

  const nodes: ElementDefinition[] = model.nodes.map((node) => ({
    data: {
      id: node.id,
      label:
        node.kind === "folder"
          ? folderLabel(node.relative ?? "", node.count)
          : node.label,
      kind: node.kind,
      relative: node.relative ?? "",
      count: node.count,
    },
    position: { x: node.x, y: node.y },
    classes: [
      node.kind,
      node.kind === "folder" && props.expanded.has(node.relative ?? "")
        ? "expanded"
        : "",
      node.kind === "note" && node.id === props.activePath ? "active" : "",
    ]
      .filter(Boolean)
      .join(" "),
  }));

  const links: ElementDefinition[] = model.edges.map((edge) => ({
    data: {
      id: edge.id,
      source: edge.source,
      target: edge.target,
      weight: edge.weight,
    },
  }));

  return [...nodes, ...links];
}

function applyStyle() {
  if (!cy) return;
  const c = colors();
  cy.style([
    {
      selector: "node.folder",
      style: {
        shape: "roundrectangle",
        width: FOLDER_WIDTH,
        height: FOLDER_HEIGHT,
        "background-color": c.folderFill,
        "border-color": c.folderBorder,
        "border-width": 1.2,
        "border-style": "dashed",
        label: "data(label)",
        color: c.folderLabel,
        "font-family": '"IBM Plex Sans Arabic", Inter, sans-serif',
        "font-size": 11,
        "text-valign": "center",
        "text-halign": "center",
        "text-wrap": "ellipsis",
        "text-max-width": `${FOLDER_WIDTH - 18}px`,
        "z-index": 1,
      },
    },
    {
      selector: "node.folder.expanded",
      style: {
        "border-style": "solid",
        "background-color": c.folderFill,
      },
    },
    {
      selector: "node.note",
      style: {
        shape: "ellipse",
        width: 18,
        height: 18,
        "background-color": c.note,
        "border-color": c.noteBorder,
        "border-width": 1.5,
        label: "data(label)",
        color: c.label,
        "font-family": '"IBM Plex Sans Arabic", Inter, sans-serif',
        "font-size": 9.5,
        "text-valign": "bottom",
        "text-halign": "center",
        "text-margin-y": 5,
        "text-wrap": "ellipsis",
        "text-max-width": "96px",
        "text-background-color": c.background,
        "text-background-opacity": 0.82,
        "text-background-padding": "2px",
        "text-background-shape": "roundrectangle",
        "min-zoomed-font-size": 8,
        "z-index": 2,
      },
    },
    {
      selector: "node.note.active",
      style: {
        "background-color": c.accent,
        "border-color": c.accent,
        width: 22,
        height: 22,
      },
    },
    {
      selector: "edge",
      style: {
        "line-color": c.edge,
        "target-arrow-color": c.edge,
        "target-arrow-shape": "triangle",
        "arrow-scale": 0.7,
        "curve-style": "bezier",
        width: "mapData(weight, 1, 8, 1, 4.5)",
        opacity: 0.45,
      },
    },
  ]);
}

const presetLayout: PresetLayoutOptions = {
  name: "preset",
  fit: true,
  padding: 32,
  animate: false,
};

function rebuild(fit: boolean) {
  if (!cy) return;
  cy.elements().remove();
  cy.add(elements());
  applyStyle();
  cy.layout({ ...presetLayout, fit }).run();
}

function relayout() {
  rebuild(true);
}

function scheduleFit() {
  if (resizeTimer !== undefined) window.clearTimeout(resizeTimer);
  resizeTimer = window.setTimeout(() => {
    resizeTimer = undefined;
    if (!cy) return;
    cy.resize();
    cy.fit(undefined, 32);
  }, 120);
}

function start() {
  if (!host.value || cy) return;
  cy = cytoscape({
    container: host.value,
    elements: elements(),
    wheelSensitivity: 0.2,
    minZoom: 0.2,
    maxZoom: 3,
    // Without an explicit layout Cytoscape runs a grid layout asynchronously,
    // which overwrites the deterministic preset positions.
    layout: presetLayout,
  });
  applyStyle();

  cy.on("tap", "node", (event) => {
    const node = event.target;
    if (node.data("kind") === "folder") {
      emit("toggle-folder", String(node.data("relative") ?? ""));
    } else {
      emit("select", node.id());
    }
  });

  cy.on("dbltap", "node", (event) => {
    const node = event.target;
    if (node.data("kind") !== "note") return;
    const note = props.notes.find((item) => item.path === node.id());
    if (note) emit("open", note);
  });

  observer = new ResizeObserver(scheduleFit);
  observer.observe(host.value);
}

watch(
  () => [props.notes, props.folders, props.edges, props.expanded],
  () => rebuild(true),
  { deep: true },
);

watch(
  () => props.activePath,
  (path) => {
    if (!cy) return;
    cy.nodes(".active").removeClass("active");
    if (path) cy.getElementById(path).addClass("active");
  },
);

watch(() => props.theme, applyStyle);

onMounted(start);

onBeforeUnmount(() => {
  if (resizeTimer !== undefined) window.clearTimeout(resizeTimer);
  observer?.disconnect();
  cy?.destroy();
  cy = null;
});

defineExpose({ relayout });
</script>

<template>
  <div ref="host" class="folder-map-host"></div>
</template>

<style scoped>
.folder-map-host {
  flex: 1;
  width: 100%;
  min-height: 280px;
}
</style>
