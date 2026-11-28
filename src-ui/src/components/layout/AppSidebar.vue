<script setup lang="ts">
import { onBeforeUnmount, ref } from "vue";
import FilePlus from "lucide-vue-next/dist/esm/icons/file-plus";
import ChevronsDownUp from "lucide-vue-next/dist/esm/icons/chevrons-down-up";
import FileText from "lucide-vue-next/dist/esm/icons/file-text";
import Folder from "lucide-vue-next/dist/esm/icons/folder";
import FolderPlus from "lucide-vue-next/dist/esm/icons/folder-plus";
import FolderX from "lucide-vue-next/dist/esm/icons/folder-x";
import Info from "lucide-vue-next/dist/esm/icons/info";
import LocateFixed from "lucide-vue-next/dist/esm/icons/locate-fixed";
import Network from "lucide-vue-next/dist/esm/icons/network";
import RefreshCw from "lucide-vue-next/dist/esm/icons/refresh-cw";
import Settings from "lucide-vue-next/dist/esm/icons/settings";
import Tags from "lucide-vue-next/dist/esm/icons/tags";
import Trash2 from "lucide-vue-next/dist/esm/icons/trash-2";
import X from "lucide-vue-next/dist/esm/icons/x";
import TreeNode from "../explorer/TreeNode.vue";
import type { AppView, Language, NoteMeta, VaultSummary } from "../../types";
import type { TreeNode as TreeNodeData } from "../../lib/tree";
import { translate, translateFormat, type MessageKey } from "../../lib/i18n";

const props = defineProps<{
  language: Language;
  width: number;
  vault: VaultSummary | null;
  notes: NoteMeta[];
  tree: TreeNodeData[];
  expanded: Set<string>;
  activePath?: string;
  loading: boolean;
  vaultError: string;
  view: AppView;
  refreshing: boolean;
}>();

const emit = defineEmits<{
  toggle: [path: string];
  open: [note: NoteMeta];
  menu: [{ node: TreeNodeData; x: number; y: number }];
  "close-vault": [];
  refresh: [];
  "new-note": [];
  "new-folder": [];
  hide: [];
  notes: [];
  tags: [];
  graph: [];
  trash: [];
  settings: [];
  about: [];
  "move-on": [{ source: TreeNodeData; target: TreeNodeData }];
  "move-root": [source: TreeNodeData];
  "collapse-all": [];
  "reveal-active": [];
}>();

interface DragCandidate {
  node: TreeNodeData;
  x: number;
  y: number;
}

const candidate = ref<DragCandidate | null>(null);
const dragNode = ref<TreeNodeData | null>(null);
const dropPath = ref<string | null>(null);
const overRoot = ref(false);
let ghost: HTMLElement | null = null;
let suppressClick = false;
let suppressTimer: number | undefined;

function findNode(nodes: TreeNodeData[], path: string): TreeNodeData | null {
  for (const node of nodes) {
    if (node.path === path) return node;
    const child = findNode(node.children, path);
    if (child) return child;
  }
  return null;
}

function onTreePointerDown(event: PointerEvent) {
  if (event.button !== 0 || event.pointerType === "touch") return;
  const row = (event.target as Element | null)?.closest(".tree-row");
  const path = row?.getAttribute("data-tree-path");
  const node = path ? findNode(props.tree, path) : null;
  if (!node) return;

  candidate.value = { node, x: event.clientX, y: event.clientY };
  window.addEventListener("pointermove", onPointerMove, { passive: false });
  window.addEventListener("pointerup", onPointerUp);
  window.addEventListener("pointercancel", onPointerCancel);
}

function onPointerMove(event: PointerEvent) {
  const start = candidate.value;
  if (!start) return;

  if (!dragNode.value) {
    if (Math.hypot(event.clientX - start.x, event.clientY - start.y) < 6) return;
    beginDrag(start.node, event.clientX, event.clientY);
  }
  if (!dragNode.value) return;

  event.preventDefault();
  moveGhost(event.clientX, event.clientY);
  updateTarget(event.clientX, event.clientY);
}

function beginDrag(node: TreeNodeData, x: number, y: number) {
  dragNode.value = node;
  document.body.classList.add("pointer-dragging");
  window.getSelection()?.removeAllRanges();

  ghost = document.createElement("div");
  ghost.className = "drag-ghost";
  ghost.textContent = node.name;
  document.body.append(ghost);
  moveGhost(x, y);
}

function moveGhost(x: number, y: number) {
  if (!ghost) return;
  ghost.style.left = `${x}px`;
  ghost.style.top = `${y}px`;
}

function updateTarget(x: number, y: number) {
  const source = dragNode.value;
  if (!source) return;
  const element = document.elementFromPoint(x, y);
  const row = element?.closest(".tree-row");
  const path = row?.getAttribute("data-tree-path");
  const target = path ? findNode(props.tree, path) : null;

  if (
    target?.isDir &&
    target.path !== source.path &&
    !(source.isDir && target.path.startsWith(`${source.path}/`))
  ) {
    dropPath.value = target.path;
    overRoot.value = false;
    return;
  }

  if (element?.closest(".tree-root-drop")) {
    dropPath.value = null;
    overRoot.value = true;
    return;
  }

  dropPath.value = null;
  overRoot.value = false;
}

function onPointerUp() {
  const source = dragNode.value;
  const target = dropPath.value ? findNode(props.tree, dropPath.value) : null;
  const toRoot = overRoot.value;
  const wasDragging = Boolean(source);
  endDrag();

  if (!wasDragging || !source) return;
  suppressClick = true;
  window.clearTimeout(suppressTimer);
  suppressTimer = window.setTimeout(() => {
    suppressClick = false;
  }, 350);

  if (target) {
    emit("move-on", { source, target });
  } else if (toRoot) {
    emit("move-root", source);
  }
}

function onPointerCancel() {
  endDrag();
}

function endDrag() {
  candidate.value = null;
  dragNode.value = null;
  dropPath.value = null;
  overRoot.value = false;
  ghost?.remove();
  ghost = null;
  document.body.classList.remove("pointer-dragging");
  window.removeEventListener("pointermove", onPointerMove);
  window.removeEventListener("pointerup", onPointerUp);
  window.removeEventListener("pointercancel", onPointerCancel);
}

function onTreeClickCapture(event: MouseEvent) {
  if (!suppressClick) return;
  event.preventDefault();
  event.stopPropagation();
}

onBeforeUnmount(() => {
  if (suppressTimer) window.clearTimeout(suppressTimer);
  endDrag();
});

const t = (key: MessageKey) => translate(props.language, key);
const tFormat = (key: MessageKey, values: Record<string, string | number>) =>
  translateFormat(props.language, key, values);
</script>

<template>
  <aside class="sidebar" :style="{ width: `${width}px` }">
    <div class="vault-header">
      <div class="vault-avatar"><Folder :size="18" /></div>
      <div class="vault-meta">
        <strong :title="vault?.name || t('noVault')">{{ vault?.name || t("noVault") }}</strong>
        <span v-if="vault">{{ tFormat("vaultStats", { count: notes.length }) }}</span>
      </div>
      <button
        class="vault-action"
        :title="t('hideSidebar')"
        :aria-label="t('hideSidebar')"
        @click="emit('hide')"
      >
        <X :size="13" />
      </button>
    </div>
    <div v-if="vault" class="vault-actions">
      <button
        class="vault-action"
        :title="t('refreshVault')"
        :aria-label="t('refreshVault')"
        :disabled="refreshing"
        @click="emit('refresh')"
      >
        <RefreshCw :size="14" :class="refreshing ? 'spin' : ''" />
      </button>
      <button
        class="vault-action"
        :title="t('closeVault')"
        :aria-label="t('closeVault')"
        @click="emit('close-vault')"
      >
        <FolderX :size="14" />
      </button>
    </div>
    <div class="vault-path">{{ vault?.root || "" }}</div>



    <template v-if="vault">
      <div class="section-label explorer-label">
        <span>{{ t("explorer") }}</span>
        <span class="label-actions">
          <button
            class="label-action"
            :title="t('revealActive')"
            :aria-label="t('revealActive')"
            :disabled="!activePath"
            @click="emit('reveal-active')"
          >
            <LocateFixed :size="12" />
          </button>
          <button
            class="label-action"
            :title="t('collapseAll')"
            :aria-label="t('collapseAll')"
            @click="emit('collapse-all')"
          >
            <ChevronsDownUp :size="12" />
          </button>
        </span>
      </div>
      <div v-if="loading" class="muted">{{ t("scanning") }}</div>
      <div v-else-if="vaultError" class="error-text">{{ vaultError }}</div>
      <div v-else-if="tree.length === 0" class="explorer-empty">
        <span class="muted">{{ t("noNotes") }}</span>
        <div class="explorer-actions">
          <button class="ghost-button" @click="emit('new-note')">
            <FilePlus :size="13" /> {{ t("newNote") }}
          </button>
          <button class="ghost-button" @click="emit('new-folder')">
            <FolderPlus :size="13" /> {{ t("newFolder") }}
          </button>
        </div>
      </div>
      <div
        class="tree"
        v-else
        @pointerdown="onTreePointerDown"
        @click.capture="onTreeClickCapture"
      >
      <TreeNode
        v-for="node in tree"
        :key="node.path"
        :node="node"
        :depth="0"
        :expanded="expanded"
        :active-path="activePath"
        :drop-path="dropPath"
        :drag-path="dragNode?.path ?? null"
        @toggle="emit('toggle', $event)"
        @open="emit('open', $event)"
        @menu="emit('menu', $event)"
      />
    </div>
    <div
      v-if="dragNode"
      class="tree-root-drop"
      :class="{ active: overRoot }"
    >
      <Folder :size="14" />
      {{ t("moveToRoot") }}
      </div>
    </template>
    <div class="section-label">{{ t("library") }}</div>
    <nav class="nav-list">
      <button
        class="nav-row"
        :class="{ selected: view === 'notes' }"
        @click="emit('notes')"
      >
        <FileText :size="15" /> {{ t("notes") }}
      </button>
      <button
        class="nav-row"
        :class="{ selected: view === 'tags' }"
        @click="emit('tags')"
      >
        <Tags :size="15" /> {{ t("tags") }}
      </button>
      <button
        class="nav-row"
        :class="{ selected: view === 'graph' }"
        @click="emit('graph')"
      >
        <Network :size="15" /> {{ t("graph") }}
      </button>
      <button
        class="nav-row"
        :class="{ selected: view === 'trash' }"
        @click="emit('trash')"
      >
        <Trash2 :size="15" /> {{ t("trash") }}
      </button>
      <button
        class="nav-row"
        :class="{ selected: view === 'settings' }"
        @click="emit('settings')"
      >
        <Settings :size="15" /> {{ t("settings") }}
      </button>
      <button class="nav-row" @click="emit('about')">
        <Info :size="15" /> {{ t("about") }}
      </button>
    </nav>
  </aside>
</template>
