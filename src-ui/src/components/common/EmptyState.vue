<script setup lang="ts">
import FileText from "lucide-vue-next/dist/esm/icons/file-text";

defineProps<{
  title: string;
  description?: string;
}>();
</script>

<template>
  <div class="empty">
    <div class="empty-icon">
      <slot name="icon"><FileText :size="22" /></slot>
    </div>
    <h2>{{ title }}</h2>
    <p v-if="description">{{ description }}</p>
    <slot name="actions" />
  </div>
</template>
