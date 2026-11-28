<script setup lang="ts">
import Maximize2 from "lucide-vue-next/dist/esm/icons/maximize-2";
import Minus from "lucide-vue-next/dist/esm/icons/minus";
import X from "lucide-vue-next/dist/esm/icons/x";

defineProps<{
  closeLabel: string;
  minimizeLabel: string;
  maximizeLabel: string;
}>();

defineEmits<{
  minimize: [];
  maximize: [];
  close: [];
}>();
</script>

<template>
  <header class="titlebar">
    <div class="brand" data-tauri-drag-region>
      <span class="brand-mark">N</span>
      <span class="brand-name">Nodlith</span>
    </div>
    <div class="titlebar-spacer" data-tauri-drag-region></div>
    <div class="window-controls" @pointerdown.stop>
      <button class="window-button" :title="minimizeLabel" @click="$emit('minimize')">
        <Minus :size="14" />
      </button>
      <button class="window-button" :title="maximizeLabel" @click="$emit('maximize')">
        <Maximize2 :size="13" />
      </button>
      <button class="window-button window-close" :title="closeLabel" @click="$emit('close')">
        <X :size="15" />
      </button>
    </div>
  </header>
</template>
