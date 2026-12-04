<script setup lang="ts">
import { translate, type MessageKey } from "../../lib/i18n";
import type { Language } from "../../types";

const props = defineProps<{
  language: Language;
  isDir: boolean;
  error: string;
  dirty: boolean;
}>();

defineEmits<{
  confirm: [];
  cancel: [];
}>();

const name = defineModel<string>("name", { required: true });

const t = (key: MessageKey) => translate(props.language, key);
</script>

<template>
  <h2>{{ t("rename") }}</h2>
  <p class="muted">{{ isDir ? t("folderName") : t("noteName") }}</p>
  <input v-model="name" dir="auto" autofocus @keydown.enter="$emit('confirm')" />
  <p v-if="dirty" class="muted">{{ t("renameDirtyHint") }}</p>
  <p v-if="error" class="error-text">{{ error }}</p>
  <div class="modal-actions">
    <button class="ghost-button" @click="$emit('cancel')">
      {{ t("cancel") }}
    </button>
    <button class="primary-button" @click="$emit('confirm')">
      {{ t("rename") }}
    </button>
  </div>
</template>
