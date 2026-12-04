<script setup lang="ts">
import { translate, translateFormat, type MessageKey } from "../../lib/i18n";
import type { Language } from "../../types";

const props = defineProps<{
  language: Language;
  name: string;
  isDir: boolean;
  relative: string;
  noteCount: number;
  dirty: boolean;
}>();

defineEmits<{
  cancel: [];
  confirm: [];
}>();

const t = (key: MessageKey) => translate(props.language, key);
</script>

<template>
  <h2>{{ isDir ? t("deleteFolderTitle") : t("deleteNoteTitle") }}</h2>
  <p>{{ name }}</p>
  <p v-if="isDir" class="muted">
    {{ translateFormat(language, "deleteFolderHint", { count: noteCount }) }}
  </p>
  <template v-else>
    <p class="muted path-text">{{ relative }}</p>
    <p class="muted">{{ t("deleteNoteHint") }}</p>
  </template>
  <p v-if="dirty" class="error-text">{{ t("unsaved") }}</p>
  <div class="modal-actions">
    <button class="ghost-button" @click="$emit('cancel')">
      {{ t("cancel") }}
    </button>
    <button class="ghost-button danger" @click="$emit('confirm')">
      {{ isDir ? t("deleteFolderAction") : t("deleteAction") }}
    </button>
  </div>
</template>
