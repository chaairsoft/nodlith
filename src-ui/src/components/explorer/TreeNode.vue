<script setup lang="ts">
import ChevronDown from "lucide-vue-next/dist/esm/icons/chevron-down";
import ChevronRight from "lucide-vue-next/dist/esm/icons/chevron-right";
import FileText from "lucide-vue-next/dist/esm/icons/file-text";
import Folder from "lucide-vue-next/dist/esm/icons/folder";
import type { NoteMeta } from "../../types";
import type { TreeNode } from "../../lib/tree";

const props = defineProps<{
  node: TreeNode;
  depth: number;
  expanded: Set<string>;
  activePath?: string;
  dropPath?: string | null;
  dragPath?: string | null;
}>();

const emit = defineEmits<{
  toggle: [path: string];
  open: [note: NoteMeta];
  menu: [{ node: TreeNode; x: number; y: number }];
}>();

function openMenu(event: MouseEvent) {
  emit("menu", { node: props.node, x: event.clientX, y: event.clientY });
}

function activate() {
  if (props.node.isDir) {
    emit("toggle", props.node.path);
  } else if (props.node.note) {
    emit("open", props.node.note);
  }
}
</script>

<template>
  <div>
    <div
      class="tree-row"
      role="treeitem"
      :aria-expanded="node.isDir ? expanded.has(node.path) : undefined"
      tabindex="0"
      :class="{
        selected: node.note && node.note.path === activePath,
        'drop-target': node.isDir && dropPath === node.path,
        dragging: dragPath === node.path,
      }"
      :style="{ paddingInlineStart: `${8 + depth * 14}px` }"
      :title="node.note?.relative || node.path"
      :data-tree-path="node.path"
      :data-tree-dir="node.isDir ? 'true' : 'false'"
      @click="activate"
      @keydown.enter.prevent="activate"
      @keydown.space.prevent="activate"
      @contextmenu.prevent.stop="openMenu"
    >
      <span v-if="node.isDir" class="tree-chevron">
        <ChevronDown v-if="expanded.has(node.path)" :size="13" />
        <ChevronRight v-else :size="13" />
      </span>
      <span v-else class="tree-chevron"></span>
      <span class="tree-icon">
        <Folder v-if="node.isDir" :size="14" />
        <FileText v-else :size="14" />
      </span>
      <span class="tree-name">{{ node.name }}</span>
    </div>
    <template v-if="node.isDir && expanded.has(node.path)">
      <TreeNode
        v-for="child in node.children"
        :key="child.path"
        :node="child"
        :depth="depth + 1"
        :expanded="expanded"
        :active-path="activePath"
        :drop-path="dropPath"
        :drag-path="dragPath"
        @toggle="emit('toggle', $event)"
        @open="emit('open', $event)"
        @menu="emit('menu', $event)"
      />
    </template>
  </div>
</template>

<style scoped>
.tree-row {
  display: flex;
  align-items: center;
  gap: 6px;
  width: 100%;
  height: 28px;
  border: 0;
  border-radius: 5px;
  background: transparent;
  color: var(--text-secondary);
  text-align: start;
  cursor: pointer;
  font-size: 12px;
  user-select: none;
}

.tree-row:hover {
  background: var(--surface-hover);
  color: var(--text);
}

.tree-row:focus-visible {
  outline: 2px solid var(--accent);
  outline-offset: -2px;
}

.tree-row.selected {
  background: var(--accent-soft);
  color: var(--accent);
}

.tree-row.dragging {
  opacity: 0.45;
}

.tree-row.drop-target {
  background: var(--accent-soft);
  outline: 1px dashed var(--accent);
  outline-offset: -2px;
}

.tree-chevron {
  width: 13px;
  flex: 0 0 13px;
  display: inline-grid;
  place-items: center;
  color: var(--text-muted);
}

.tree-icon {
  width: 14px;
  flex: 0 0 14px;
  color: var(--text-muted);
}

.tree-row.selected .tree-icon {
  color: var(--accent);
}

.tree-name {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  unicode-bidi: plaintext;
}
</style>
