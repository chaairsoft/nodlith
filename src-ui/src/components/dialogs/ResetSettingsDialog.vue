<script setup lang="ts">
import { translate, type MessageKey } from "../../lib/i18n";
import type { Language } from "../../types";

const props = defineProps<{
  language: Language;
}>();

defineEmits<{
  cancel: [];
  reset: [];
}>();

const t = (key: MessageKey) => translate(props.language, key);
</script>

<template>
  <h2>{{ t("resetSettings") }}</h2>
  <p class="muted">{{ t("resetSettingsHint") }}</p>
  <div class="modal-actions">
    <button class="ghost-button" @click="$emit('cancel')">{{ t("cancel") }}</button>
    <button class="ghost-button danger" @click="$emit('reset')">
      {{ t("reset") }}
    </button>
  </div>
</template>
