<script setup lang="ts">
import { translate, translateFormat, type MessageKey } from "../../lib/i18n";
import type { Language } from "../../types";

const props = defineProps<{
  language: Language;
  count: number;
}>();

defineEmits<{ restore: []; discard: [] }>();

const t = (key: MessageKey) => translate(props.language, key);
</script>

<template>
  <h2>{{ t("recoveryTitle") }}</h2>
  <p class="muted">{{ translateFormat(language, "recoveryHint", { count }) }}</p>
  <div class="modal-actions">
    <button class="ghost-button" @click="$emit('discard')">
      {{ t("recoveryDiscard") }}
    </button>
    <button class="primary-button" @click="$emit('restore')">
      {{ t("recoveryRestore") }}
    </button>
  </div>
</template>
