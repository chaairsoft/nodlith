<script setup lang="ts">
import type { Component } from "vue";
import CircleCheck from "lucide-vue-next/dist/esm/icons/circle-check";
import CircleX from "lucide-vue-next/dist/esm/icons/circle-x";
import Info from "lucide-vue-next/dist/esm/icons/info";
import TriangleAlert from "lucide-vue-next/dist/esm/icons/triangle-alert";
import X from "lucide-vue-next/dist/esm/icons/x";
import type { Language, ToastMessage, ToastTone } from "../../types";
import { translate, type MessageKey } from "../../lib/i18n";

const props = defineProps<{
  toasts: ToastMessage[];
  language: Language;
}>();

const emit = defineEmits<{ dismiss: [id: number] }>();

const t = (key: MessageKey) => translate(props.language, key);

const icons: Record<ToastTone, Component> = {
  info: Info,
  success: CircleCheck,
  warning: TriangleAlert,
  error: CircleX,
};
</script>

<template>
  <div class="toast-stack" aria-live="polite">
    <TransitionGroup name="toast">
      <div
        v-for="toast in toasts"
        :key="toast.id"
        class="toast"
        :class="toast.tone"
        :role="toast.tone === 'error' ? 'alert' : 'status'"
      >
        <component :is="icons[toast.tone]" :size="16" class="toast-icon" />
        <span class="toast-message">{{ toast.message }}</span>
        <button
          class="toast-close"
          :title="t('close')"
          :aria-label="t('close')"
          @click="emit('dismiss', toast.id)"
        >
          <X :size="13" />
        </button>
      </div>
    </TransitionGroup>
  </div>
</template>
