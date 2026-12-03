<script setup lang="ts">
import { translate, type MessageKey } from "../../lib/i18n";
import type { Language } from "../../types";

const props = defineProps<{
  language: Language;
}>();

defineEmits<{
  decline: [];
  enable: [];
}>();

const t = (key: MessageKey) => translate(props.language, key);
</script>

<template>
  <h2>{{ t("updateWelcomeTitle") }}</h2>
  <p class="muted">{{ t("updateWelcomeBody") }}</p>
  <div class="modal-actions">
    <button class="ghost-button" @click="$emit('decline')">
      {{ t("notNow") }}
    </button>
    <button class="primary-button" @click="$emit('enable')">
      {{ t("enable") }}
    </button>
  </div>
</template>
