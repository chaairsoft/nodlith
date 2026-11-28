<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref, watch } from "vue";
import cytoscape, { type CoseLayoutOptions, type Core } from "cytoscape";
import type { GraphData } from "../../types";

const props = defineProps<{ data: GraphData; theme: "dark" | "light" }>();
const emit = defineEmits<{ select: [id: string] }>();

const host = ref<HTMLElement | null>(null);
let cy: Core | null = null;
let observer: ResizeObserver | null = null;
let resizeTimer: number | undefined;

const layoutOptions: CoseLayoutOptions = {
  name: "cose",
  animate: false,
  fit: true,
  padding: 28,
  randomize: false,
  nodeRepulsion: () => 3500,
  idealEdgeLength: () => 55,
  edgeElasticity: () => 90,
  gravity: 1.4,
  numIter: 1000,
  initialTemp: 180,
  coolingFactor: 0.95,
  minTemp: 1,
  nodeOverlap: 10,
};

function colors() {
  return props.theme === "dark"
    ? {
        node: "#1f2937",
        border: "#4b5563",
        accent: "#818cf8",
        edge: "#374151",
        label: "#e5e7eb",
        background: "#0d1117",
      }
    : {
        node: "#ffffff",
        border: "#cbd5e1",
        accent: "#4f46e5",
        edge: "#cbd5e1",
        label: "#0f172a",
        background: "#f5f7fa",
      };
}

function clipLabel(label: string): string {
  return label.length > 24 ? `${label.slice(0, 23)}…` : label;
}

function elements(data: GraphData) {
  const degrees = new Map<string, number>();
  for (const edge of data.edges) {
    degrees.set(edge.source, (degrees.get(edge.source) ?? 0) + 1);
    degrees.set(edge.target, (degrees.get(edge.target) ?? 0) + 1);
  }

  return [
    ...data.nodes.map((node) => ({
      data: {
        id: node.id,
        label: clipLabel(node.label),
        degree: degrees.get(node.id) ?? 0,
      },
    })),
    ...data.edges.map((edge) => ({
      data: {
        id: `${edge.source}->${edge.target}`,
        source: edge.source,
        target: edge.target,
      },
    })),
  ];
}

function applyStyle() {
  if (!cy) return;
  const c = colors();
  cy.style([
    {
      selector: "node",
      style: {
        "background-color": c.node,
        "border-color": c.border,
        "border-width": 1.5,
        label: "data(label)",
        color: c.label,
        "font-family": '"IBM Plex Sans Arabic", Inter, sans-serif',
        "font-size": 10,
        "text-valign": "bottom",
        "text-halign": "center",
        "text-margin-y": 5,
        "text-wrap": "ellipsis",
        "text-max-width": "110px",
        "text-background-color": c.background,
        "text-background-opacity": 0.78,
        "text-background-padding": "3px",
        "text-background-shape": "roundrectangle",
        "min-zoomed-font-size": 9,
        width: "mapData(degree, 0, 8, 16, 34)",
        height: "mapData(degree, 0, 8, 16, 34)",
      },
    },
    {
      selector: "node[degree >= 4]",
      style: { "border-color": c.accent, "border-width": 2 },
    },
    {
      selector: "node:selected",
      style: { "background-color": c.accent, "border-color": c.accent },
    },
    {
      selector: "edge",
      style: {
        width: 1.1,
        "line-color": c.edge,
        "target-arrow-color": c.edge,
        "target-arrow-shape": "triangle",
        "arrow-scale": 0.8,
        "curve-style": "bezier",
        opacity: 0.55,
      },
    },
  ]);
}

function relayout() {
  cy?.layout(layoutOptions).run();
}

function fitGraph() {
  if (!cy) return;
  cy.resize();
  cy.fit(undefined, 32);
}

function scheduleFit() {
  if (resizeTimer !== undefined) window.clearTimeout(resizeTimer);
  resizeTimer = window.setTimeout(() => {
    resizeTimer = undefined;
    fitGraph();
  }, 120);
}

function render() {
  if (!cy) return;
  cy.elements().remove();
  cy.add(elements(props.data));
  applyStyle();
  relayout();
}

function start() {
  if (!host.value || cy) return;
  cy = cytoscape({
    container: host.value,
    elements: elements(props.data),
    wheelSensitivity: 0.2,
  });
  // Style first: the layout reads node dimensions, so applying `mapData` sizes
  // after positioning makes the spacing inconsistent.
  applyStyle();
  relayout();
  cy.on("tap", "node", (event) => emit("select", event.target.id()));
  observer = new ResizeObserver(scheduleFit);
  observer.observe(host.value);
}

onMounted(() => {
  // The host is already in the DOM; start immediately, with one frame as a
  // fallback for layouts that settle after mount.
  start();
  requestAnimationFrame(() => {
    if (!cy) start();
  });
});

watch(() => props.data, render, { deep: true });
watch(() => props.theme, applyStyle);

onBeforeUnmount(() => {
  if (resizeTimer !== undefined) window.clearTimeout(resizeTimer);
  observer?.disconnect();
  cy?.destroy();
  cy = null;
});

defineExpose({ relayout });
</script>

<template>
  <div ref="host" class="graph-host"></div>
</template>

<style scoped>
.graph-host {
  flex: 1;
  width: 100%;
  min-height: 280px;
  height: auto;
}
</style>
