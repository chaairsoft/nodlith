<script setup lang="ts">
import { translate, type MessageKey } from "../../lib/i18n";
import type { Language } from "../../types";

const props = defineProps<{
  language: Language;
  count: number;
}>();

defineEmits<{
  cancel: [];
  discard: [];
  save: [];
}>();

const t = (key: MessageKey) => translate(props.language, key);
</script>

<template>
  <h2>{{ t("quitTitle") }}</h2>
  <p>{{ count }} {{ t("unsaved") }}</p>
  <p class="muted">{{ t("quitHint") }}</p>
  <div class="modal-actions">
    <button class="ghost-button" @click="$emit('cancel')">{{ t("cancel") }}</button>
    <button class="ghost-button danger" @click="$emit('discard')">
      {{ t("discardQuit") }}
    </button>
    <button class="primary-button" @click="$emit('save')">
      {{ t("saveAllQuit") }}
    </button>
  </div>
</template>
