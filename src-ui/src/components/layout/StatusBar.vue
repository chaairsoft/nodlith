<script setup lang="ts">
defineProps<{
  vaultLabel: string;
  statusLabel: string;
  notesLabel: string;
  themeLabel: string;
  version: string;
}>();
</script>

<template>
  <footer class="statusbar">
    <span :title="vaultLabel">{{ vaultLabel }}</span>
    <span class="status-separator"></span>
    <span>{{ statusLabel }}</span>
    <span class="status-spacer"></span>
    <span>{{ notesLabel }}</span>
    <span>{{ themeLabel }}</span>
    <span>{{ version }}</span>
  </footer>
</template>
