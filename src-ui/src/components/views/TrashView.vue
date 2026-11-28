<script setup lang="ts">
import Trash2 from "lucide-vue-next/dist/esm/icons/trash-2";
import type { Language, TrashEntry } from "../../types";
import { translate, type MessageKey } from "../../lib/i18n";

const props = defineProps<{
  language: Language;
  loading: boolean;
  hasVault: boolean;
  entries: TrashEntry[];
}>();

const emit = defineEmits<{
  restore: [entry: TrashEntry];
  purge: [entry: TrashEntry];
  empty: [];
}>();

const t = (key: MessageKey) => translate(props.language, key);

function formatDeleted(millis: number): string {
  return new Date(millis).toLocaleString(props.language === "ar" ? "ar" : "en", {
    dateStyle: "medium",
    timeStyle: "short",
  });
}
</script>

<template>
  <div class="page trash-page">
    <div class="page-head">
      <h1>{{ t("trash") }}</h1>
      <button
        v-if="entries.length > 0"
        class="ghost-button danger"
        @click="emit('empty')"
      >
        <Trash2 :size="14" /> {{ t("emptyTrash") }}
      </button>
    </div>
    <p class="muted">{{ t("trashHint") }}</p>
    <div v-if="loading" class="muted">{{ t("scanning") }}</div>
    <div v-else-if="!hasVault" class="muted">{{ t("noVault") }}</div>
    <div v-else-if="entries.length === 0" class="trash-empty">
      <div class="trash-empty-icon"><Trash2 :size="44" /></div>
      <p>{{ t("trashEmpty") }}</p>
      <p class="muted">{{ t("trashEmptyHint") }}</p>
    </div>
    <div v-else class="trash-list">
      <div v-for="entry in entries" :key="entry.id" class="trash-row">
        <Trash2 :size="16" class="trash-icon" />
        <div class="trash-meta">
          <strong class="trash-name">{{ entry.name }}</strong>
          <span class="muted path-text">{{ entry.relative }}</span>
          <span class="trash-date">
            {{ formatDeleted(entry.deletedMillis) }} ·
            {{ entry.kind === "note" ? t("trashItemNote") : t("trashItemFolder") }}
          </span>
        </div>
        <div class="trash-actions">
          <button class="ghost-button" @click="emit('restore', entry)">
            {{ t("restore") }}
          </button>
          <button class="ghost-button danger" @click="emit('purge', entry)">
            {{ t("deleteForever") }}
          </button>
        </div>
      </div>
    </div>
  </div>
</template>
