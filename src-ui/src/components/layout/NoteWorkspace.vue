<script setup lang="ts">
import Eye from "lucide-vue-next/dist/esm/icons/eye";
import FilePlus from "lucide-vue-next/dist/esm/icons/file-plus";
import FolderPlus from "lucide-vue-next/dist/esm/icons/folder-plus";
import Pencil from "lucide-vue-next/dist/esm/icons/pencil";
import Save from "lucide-vue-next/dist/esm/icons/save";
import SquareX from "lucide-vue-next/dist/esm/icons/square-x";
import X from "lucide-vue-next/dist/esm/icons/x";
import MarkdownEditor from "../editor/MarkdownEditor.vue";
import EmptyState from "../common/EmptyState.vue";
import { translate, type MessageKey } from "../../lib/i18n";
import type { Language, NoteMeta } from "../../types";
import type { Workspace } from "../../workspace";

const props = defineProps<{
  workspace: Workspace;
  language: Language;
  effectiveTheme: "dark" | "light";
  dirty: boolean;
  html: string;
  activeExternal: "conflict" | "missing" | null;
  activeBytes: number;
  activeLines: number;
  noteFontFamily: string;
  draggedTabPath: string | null;
  tabDropTarget: string | null;
  setEditorRef: (value: unknown) => void;
  setPreviewBody: (value: unknown) => void;
}>();

defineEmits<{
  "open-note": [note: NoteMeta];
  "close-tab": [note: NoteMeta];
  "request-close-all": [];
  save: [force?: boolean];
  "toggle-mode": [];
  "keep-editing-missing": [];
  "reload-active": [];
  "keep-my-version": [];
  "preview-click": [event: MouseEvent];
  "open-new-note": [];
  "open-new-folder": [];
  "pick-vault": [];
  "tabs-pointerdown": [event: PointerEvent];
  "tabs-click-capture": [event: MouseEvent];
}>();

const { vault, notes, tabs, active, mode, content, readOnly, truncated, conflict } =
  props.workspace;

const t = (key: MessageKey) => translate(props.language, key);
</script>

<template>
  <template v-if="tabs.length">
    <div
      class="tabs"
      @pointerdown="$emit('tabs-pointerdown', $event)"
      @click.capture="$emit('tabs-click-capture', $event)"
    >
      <button
        v-for="tab in tabs"
        :key="tab.path"
        class="tab"
        :data-tab-path="tab.path"
        :class="{
          active: active?.path === tab.path,
          dragging: draggedTabPath === tab.path,
          'drop-target': tabDropTarget === tab.path,
        }"
        @click="$emit('open-note', tab)"
      >
        <span>{{ tab.title }}</span>
        <span v-if="active?.path === tab.path && dirty" class="tab-dirty">●</span>
        <span class="tab-close" @click.stop="$emit('close-tab', tab)">
          <X :size="12" />
        </span>
      </button>
      <button
        class="tab-close-all"
        :title="t('closeAll')"
        :aria-label="t('closeAll')"
        @click="$emit('request-close-all')"
      >
        <SquareX :size="14" />
      </button>
    </div>
  </template>

  <div v-if="active" class="note">
    <div class="note-header">
      <div class="note-heading">
        <h1>{{ active.title }}</h1>
        <span class="badge" :class="{ warning: dirty }">
          {{ readOnly ? t("readOnly") : dirty ? t("unsaved") : t("saved") }}
        </span>
      </div>
      <div class="note-actions">
        <button
          v-if="conflict"
          class="ghost-button danger"
          @click="$emit('save', true)"
        >
          {{ t("overwrite") }}
        </button>
        <button class="ghost-button" :disabled="readOnly" @click="$emit('toggle-mode')">
          <Eye v-if="mode === 'edit'" :size="14" />
          <Pencil v-else :size="14" />
          {{ mode === "edit" ? t("preview") : t("edit") }}
        </button>
        <button
          class="primary-button"
          :disabled="!dirty || readOnly"
          @click="$emit('save')"
        >
          <Save :size="14" /> {{ t("save") }}
        </button>
      </div>
    </div>
    <div class="note-path">{{ active.path }}</div>
    <div class="note-stats">
      {{ activeBytes }} {{ t("noteBytes") }} · {{ activeLines }} {{ t("noteLines") }}
      <span v-if="truncated"> · {{ t("truncated") }}</span>
    </div>
    <div v-if="activeExternal" class="external-banner">
      <div class="external-text">
        <strong>
          {{
            activeExternal === "missing"
              ? t("noteMissingTitle")
              : t("externalChangeTitle")
          }}
        </strong>
        <span>
          {{
            activeExternal === "missing"
              ? t("noteMissingHint")
              : t("externalChangeHint")
          }}
        </span>
      </div>
      <div class="external-actions">
        <template v-if="activeExternal === 'missing'">
          <button class="ghost-button" @click="$emit('keep-editing-missing')">
            {{ t("keepEditing") }}
          </button>
          <button
            class="ghost-button danger"
            @click="active && $emit('close-tab', active)"
          >
            {{ t("closeTab") }}
          </button>
        </template>
        <template v-else>
          <button class="ghost-button" @click="$emit('reload-active')">
            {{ t("reloadFromDisk") }}
          </button>
          <button class="ghost-button" @click="$emit('keep-my-version')">
            {{ t("keepMyVersion") }}
          </button>
        </template>
      </div>
    </div>
    <div class="note-body" :style="{ fontFamily: noteFontFamily }">
      <MarkdownEditor
        v-if="mode === 'edit' && !readOnly"
        :ref="setEditorRef"
        v-model="content"
        :theme="effectiveTheme"
      />
      <article
        v-else
        :ref="setPreviewBody"
        class="markdown"
        v-html="html"
        @click="$emit('preview-click', $event)"
      ></article>
    </div>
  </div>
  <EmptyState
    v-else
    :title="
      !vault
        ? t('noVault')
        : notes.length === 0
          ? t('vaultEmptyTitle')
          : t('noNote')
    "
    :description="
      !vault
        ? t('openVaultHint')
        : notes.length === 0
          ? t('vaultEmptyHint')
          : t('chooseNote')
    "
  >
    <template #actions>
      <div v-if="vault" class="empty-actions">
        <button class="primary-button" @click="$emit('open-new-note')">
          <FilePlus :size="14" /> {{ t("newNote") }}
        </button>
        <button class="ghost-button" @click="$emit('open-new-folder')">
          <FolderPlus :size="14" /> {{ t("newFolder") }}
        </button>
      </div>
      <button v-else class="primary-button" @click="$emit('pick-vault')">
        {{ t("openVault") }}
      </button>
    </template>
  </EmptyState>
</template>
