<script setup lang="ts">
defineProps<{
  vaultLabel: string;
  statusLabel: string;
  notesLabel: string;
  themeLabel: string;
  version: string;
  updateLabel?: string;
}>();

defineEmits<{ "open-updates": [] }>();
</script>

<template>
  <footer class="statusbar">
    <span :title="vaultLabel">{{ vaultLabel }}</span>
    <span class="status-separator"></span>
    <span>{{ statusLabel }}</span>
    <span class="status-spacer"></span>
    <button
      v-if="updateLabel"
      class="status-update"
      :title="updateLabel"
      @click="$emit('open-updates')"
    >
      {{ updateLabel }}
    </button>
    <span>{{ notesLabel }}</span>
    <span>{{ themeLabel }}</span>
    <span>{{ version }}</span>
  </footer>
</template>
