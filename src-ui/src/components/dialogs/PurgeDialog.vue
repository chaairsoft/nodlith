<script setup lang="ts">
import { translate, type MessageKey } from "../../lib/i18n";
import type { Language } from "../../types";

const props = defineProps<{
  language: Language;
  name: string;
  relative: string;
}>();

defineEmits<{
  cancel: [];
  confirm: [];
}>();

const t = (key: MessageKey) => translate(props.language, key);
</script>

<template>
  <h2>{{ t("purgeTitle") }}</h2>
  <p>{{ name }}</p>
  <p class="muted path-text">{{ relative }}</p>
  <p class="muted">{{ t("purgeHint") }}</p>
  <div class="modal-actions">
    <button class="ghost-button" @click="$emit('cancel')">
      {{ t("cancel") }}
    </button>
    <button class="ghost-button danger" @click="$emit('confirm')">
      {{ t("deleteForever") }}
    </button>
  </div>
</template>
