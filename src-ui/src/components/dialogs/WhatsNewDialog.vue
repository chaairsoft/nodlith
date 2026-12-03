<script setup lang="ts">
import { formatReleaseNotes } from "../../lib/update";
import { translate, translateFormat, type MessageKey } from "../../lib/i18n";
import type { Language } from "../../types";

const props = defineProps<{
  language: Language;
  version: string;
  notes: string;
}>();

defineEmits<{ close: [] }>();

const t = (key: MessageKey) => translate(props.language, key);
</script>

<template>
  <h2>{{ translateFormat(language, "whatsNewTitle", { version }) }}</h2>
  <p class="muted update-notes">{{ formatReleaseNotes(notes) }}</p>
  <div class="modal-actions">
    <button class="primary-button" @click="$emit('close')">{{ t("gotIt") }}</button>
  </div>
</template>
