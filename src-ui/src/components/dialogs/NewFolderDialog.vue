<script setup lang="ts">
import FolderPicker from "../explorer/FolderPicker.vue";
import { translate, type MessageKey } from "../../lib/i18n";
import type { Language } from "../../types";

const props = defineProps<{
  language: Language;
  folders: string[];
  absolute: string | null;
  folderError: string | null;
  error: string;
}>();

defineEmits<{
  create: [];
  cancel: [];
}>();

const parentText = defineModel<string>("parentText", { required: true });
const name = defineModel<string>("name", { required: true });

const t = (key: MessageKey) => translate(props.language, key);
</script>

<template>
  <h2>{{ t("newFolder") }}</h2>
  <label class="modal-label">{{ t("destinationFolder") }}</label>
  <FolderPicker
    v-model="parentText"
    :folders="folders"
    :language="language"
  />
  <p v-if="!folderError" class="muted path-text">
    {{ absolute || t("vaultRoot") }}
  </p>
  <p v-if="folderError" class="error-text">{{ folderError }}</p>
  <label class="modal-label">{{ t("folderName") }}</label>
  <input
    v-model="name"
    dir="auto"
    autofocus
    @keydown.enter="$emit('create')"
  />
  <p v-if="error" class="error-text">{{ error }}</p>
  <div class="modal-actions">
    <button class="ghost-button" @click="$emit('cancel')">{{ t("cancel") }}</button>
    <button class="primary-button" @click="$emit('create')">{{ t("create") }}</button>
  </div>
</template>
