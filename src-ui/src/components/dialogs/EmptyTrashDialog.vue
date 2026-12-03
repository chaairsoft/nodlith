<script setup lang="ts">
import { translate, translateFormat, type MessageKey } from "../../lib/i18n";
import type { Language } from "../../types";

const props = defineProps<{
  language: Language;
  count: number;
}>();

defineEmits<{
  cancel: [];
  confirm: [];
}>();

const t = (key: MessageKey) => translate(props.language, key);
</script>

<template>
  <h2>{{ t("emptyTrashTitle") }}</h2>
  <p>{{ translateFormat(language, "emptyTrashHint", { count }) }}</p>
  <div class="modal-actions">
    <button class="ghost-button" @click="$emit('cancel')">{{ t("cancel") }}</button>
    <button class="ghost-button danger" @click="$emit('confirm')">
      {{ t("emptyTrash") }}
    </button>
  </div>
</template>
