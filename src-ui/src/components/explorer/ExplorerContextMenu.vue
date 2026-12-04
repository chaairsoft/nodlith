<script setup lang="ts">
import Copy from "lucide-vue-next/dist/esm/icons/copy";
import FilePlus from "lucide-vue-next/dist/esm/icons/file-plus";
import FolderOpen from "lucide-vue-next/dist/esm/icons/folder-open";
import FolderPlus from "lucide-vue-next/dist/esm/icons/folder-plus";
import Pencil from "lucide-vue-next/dist/esm/icons/pencil";
import Trash2 from "lucide-vue-next/dist/esm/icons/trash-2";
import { translate, type MessageKey } from "../../lib/i18n";
import type { TreeNode } from "../../lib/tree";
import type { Language } from "../../types";

const props = defineProps<{
  language: Language;
  menu: { node: TreeNode; x: number; y: number } | null;
  style: Record<string, string | undefined>;
}>();

defineEmits<{
  close: [];
  "new-note": [];
  "new-folder": [];
  "open-location": [];
  "copy-path": [];
  rename: [];
  delete: [];
}>();

const t = (key: MessageKey) => translate(props.language, key);
</script>

<template>
  <template v-if="menu">
    <div
      class="context-backdrop"
      @pointerdown="$emit('close')"
      @contextmenu.prevent="$emit('close')"
    ></div>
    <div
      class="context-menu"
      :style="style"
      role="menu"
      @pointerdown.stop
      @contextmenu.prevent
    >
      <button class="context-item" role="menuitem" @click="$emit('new-note')">
        <FilePlus :size="14" class="context-icon" />
        {{ t("newNoteHere") }}
      </button>
      <button class="context-item" role="menuitem" @click="$emit('new-folder')">
        <FolderPlus :size="14" class="context-icon" />
        {{ t("newFolderHere") }}
      </button>
      <button class="context-item" role="menuitem" @click="$emit('open-location')">
        <FolderOpen :size="14" class="context-icon" />
        {{ t("openLocation") }}
      </button>
      <button class="context-item" role="menuitem" @click="$emit('copy-path')">
        <Copy :size="14" class="context-icon" />
        {{ t("copyPath") }}
      </button>
      <div class="context-separator"></div>
      <button class="context-item" role="menuitem" @click="$emit('rename')">
        <Pencil :size="14" class="context-icon" />
        {{ t("rename") }}
      </button>
      <button class="context-item danger" role="menuitem" @click="$emit('delete')">
        <Trash2 :size="14" class="context-icon" />
        {{ menu.node.isDir ? t("deleteFolderTitle") : t("deleteNoteTitle") }}
      </button>
    </div>
  </template>
</template>
