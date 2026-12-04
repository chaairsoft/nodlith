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
  <h2>{{ t("closeVault") }}</h2>
  <p>{{ translateFormat(language, "closeVaultUnsaved", { count }) }}</p>
  <p class="muted">{{ t("closeVaultHint") }}</p>
  <div class="modal-actions">
    <button class="ghost-button" @click="$emit('cancel')">{{ t("cancel") }}</button>
    <button class="ghost-button danger" @click="$emit('discard')">
      {{ t("discardAndCloseVault") }}
    </button>
    <button class="primary-button" @click="$emit('save')">
      {{ t("saveAllCloseVault") }}
    </button>
  </div>
</template>
