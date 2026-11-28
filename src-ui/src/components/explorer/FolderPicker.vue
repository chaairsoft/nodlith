<script setup lang="ts">
import { computed, ref, watch } from "vue";
import ChevronDown from "lucide-vue-next/dist/esm/icons/chevron-down";
import ChevronRight from "lucide-vue-next/dist/esm/icons/chevron-right";
import Folder from "lucide-vue-next/dist/esm/icons/folder";
import type { Language } from "../../types";
import { buildTree, type TreeNode } from "../../lib/tree";
import { translate, type MessageKey } from "../../lib/i18n";

const props = defineProps<{
  folders: string[];
  language: Language;
}>();

const model = defineModel<string>({ required: true });

const query = ref("");
const expanded = ref(new Set<string>());

const t = (key: MessageKey) => translate(props.language, key);

interface FolderRow {
  path: string;
  name: string;
  depth: number;
  hasChildren: boolean;
}

const tree = computed(() => buildTree([], props.folders));

function ancestors(path: string): string[] {
  const parts = path.split("/").filter(Boolean);
  const result: string[] = [];
  for (let index = 1; index < parts.length; index += 1) {
    result.push(parts.slice(0, index).join("/"));
  }
  return result;
}

watch(
  () => model.value,
  (value) => {
    if (!value) return;
    const next = new Set(expanded.value);
    for (const ancestor of ancestors(value)) next.add(ancestor);
    expanded.value = next;
  },
  { immediate: true },
);

function flatten(nodes: TreeNode[], depth: number, rows: FolderRow[]) {
  for (const node of nodes) {
    if (!node.isDir) continue;
    rows.push({
      path: node.path,
      name: node.name,
      depth,
      hasChildren: node.children.some((child) => child.isDir),
    });
    if (expanded.value.has(node.path)) {
      flatten(node.children, depth + 1, rows);
    }
  }
}

const rows = computed<FolderRow[]>(() => {
  const result: FolderRow[] = [];
  flatten(tree.value, 0, result);
  return result;
});

const filtered = computed(() => {
  const needle = query.value.trim().toLowerCase();
  if (!needle) return [];
  return props.folders.filter((folder) =>
    folder.toLowerCase().includes(needle),
  );
});

function select(path: string) {
  model.value = path;
}

function toggle(path: string) {
  const next = new Set(expanded.value);
  if (next.has(path)) next.delete(path);
  else next.add(path);
  expanded.value = next;
}
</script>

<template>
  <div class="folder-picker">
    <input
      v-model="query"
      class="folder-filter"
      type="search"
      dir="auto"
      :placeholder="t('filterFolders')"
      :aria-label="t('filterFolders')"
    />

    <div class="folder-tree" role="tree">
      <div
        class="folder-row"
        :class="{ selected: model === '' }"
        role="treeitem"
        :aria-selected="model === ''"
        tabindex="0"
        @click="select('')"
        @keydown.enter.prevent="select('')"
        @keydown.space.prevent="select('')"
      >
        <span class="folder-toggle"></span>
        <Folder :size="14" class="folder-icon" />
        <span class="folder-name">{{ t("vaultRoot") }}</span>
      </div>

      <template v-if="!query.trim()">
        <div
          v-for="row in rows"
          :key="row.path"
          class="folder-row"
          :class="{ selected: model === row.path }"
          role="treeitem"
          :aria-selected="model === row.path"
          :aria-expanded="row.hasChildren ? expanded.has(row.path) : undefined"
          :style="{ paddingInlineStart: `${8 + row.depth * 16}px` }"
          tabindex="0"
          @click="select(row.path)"
          @keydown.enter.prevent="select(row.path)"
          @keydown.space.prevent="select(row.path)"
        >
          <button
            v-if="row.hasChildren"
            class="folder-toggle"
            type="button"
            :aria-label="
              expanded.has(row.path) ? t('collapseFolder') : t('expandFolder')
            "
            @click.stop="toggle(row.path)"
          >
            <ChevronDown v-if="expanded.has(row.path)" :size="12" />
            <ChevronRight v-else :size="12" />
          </button>
          <span v-else class="folder-toggle"></span>
          <Folder :size="14" class="folder-icon" />
          <span class="folder-name">{{ row.name }}</span>
        </div>
      </template>

      <template v-else>
        <div
          v-for="folder in filtered"
          :key="folder"
          class="folder-row"
          :class="{ selected: model === folder }"
          role="treeitem"
          :aria-selected="model === folder"
          tabindex="0"
          @click="select(folder)"
          @keydown.enter.prevent="select(folder)"
          @keydown.space.prevent="select(folder)"
        >
          <span class="folder-toggle"></span>
          <Folder :size="14" class="folder-icon" />
          <span class="folder-name">{{ folder }}</span>
        </div>
        <p v-if="filtered.length === 0" class="folder-empty">
          {{ t("noMatchingFolders") }}
        </p>
      </template>
    </div>
  </div>
</template>

<style scoped>
.folder-picker {
  display: flex;
  flex-direction: column;
  gap: 6px;
  margin-block: 6px 10px;
}

.folder-filter {
  width: 100%;
  height: 30px;
  padding-inline: 9px;
  border: 1px solid var(--border);
  border-radius: 6px;
  background: var(--input-bg);
  color: var(--text);
  font: inherit;
  font-size: 12px;
}

.folder-filter:focus-visible {
  border-color: var(--accent);
  outline: 1px solid var(--accent);
}

.folder-tree {
  max-height: 190px;
  padding: 4px;
  overflow: auto;
  border: 1px solid var(--border);
  border-radius: 6px;
  background: var(--input-bg);
}

.folder-row {
  display: flex;
  align-items: center;
  gap: 6px;
  height: 26px;
  padding-inline: 8px;
  border-radius: 5px;
  color: var(--text-secondary);
  font-size: 12px;
  cursor: pointer;
  user-select: none;
}

.folder-row:hover {
  background: var(--surface-hover);
  color: var(--text);
}

.folder-row:focus-visible {
  outline: 2px solid var(--accent);
  outline-offset: -2px;
}

.folder-row.selected {
  background: var(--accent-soft);
  color: var(--accent);
}

.folder-toggle {
  display: grid;
  flex: 0 0 16px;
  place-items: center;
  width: 16px;
  height: 16px;
  padding: 0;
  border: 0;
  background: transparent;
  color: var(--text-muted);
  cursor: pointer;
}

.folder-icon {
  flex: 0 0 14px;
  color: var(--text-muted);
}

.folder-row.selected .folder-icon {
  color: var(--accent);
}

.folder-name {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  unicode-bidi: plaintext;
}

.folder-empty {
  margin: 6px 8px;
  color: var(--text-muted);
  font-size: 12px;
}
</style>
