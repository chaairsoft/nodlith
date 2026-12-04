<script setup lang="ts">
import { translate, translateFormat, type MessageKey } from "../../lib/i18n";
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
  <h2>{{ t("closeAll") }}</h2>
  <p>{{ translateFormat(language, "closeAllUnsaved", { count }) }}</p>
  <p class="muted">{{ t("closeAllHint") }}</p>
  <div class="modal-actions">
    <button class="ghost-button" @click="$emit('cancel')">{{ t("cancel") }}</button>
    <button class="ghost-button danger" @click="$emit('discard')">
      {{ t("discardAll") }}
    </button>
    <button class="primary-button" @click="$emit('save')">
      {{ t("saveAllClose") }}
    </button>
  </div>
</template>
