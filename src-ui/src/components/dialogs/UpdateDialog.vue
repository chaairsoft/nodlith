<script setup lang="ts">
import { formatReleaseNotes } from "../../lib/update";
import { translate, translateFormat, type MessageKey } from "../../lib/i18n";
import type { Language, UpdateStatus } from "../../types";

const props = defineProps<{
  language: Language;
  status: UpdateStatus;
  version: string;
  notes: string;
  sizeLabel: string;
  downloadLabel: string;
  progress: number;
}>();

defineEmits<{
  close: [];
  download: [];
  background: [];
  cancel: [];
  install: [];
}>();

const t = (key: MessageKey) => translate(props.language, key);
</script>

<template>
  <h2>
    {{
      status === "ready"
        ? t("updateReadyTitle")
        : translateFormat(language, "updateAvailable", { version })
    }}
  </h2>
  <p v-if="status === 'ready'" class="muted">{{ t("updateReadyHint") }}</p>
  <template v-else>
    <p class="muted update-notes">
      {{ formatReleaseNotes(notes) || t("noReleaseNotes") }}
    </p>
    <p v-if="status === 'available' && sizeLabel" class="muted">
      {{ translateFormat(language, "updateSize", { size: sizeLabel }) }}
    </p>
    <p class="muted">{{ t("updateRestartHint") }}</p>
  </template>
  <div v-if="status === 'downloading'" class="update-progress">
    <span :style="{ width: `${progress}%` }"></span>
  </div>
  <p v-if="status === 'downloading'" class="muted">{{ downloadLabel }}</p>
  <p v-else-if="status === 'ready' && sizeLabel" class="muted">
    {{ translateFormat(language, "updateReadySize", { size: sizeLabel }) }}
  </p>
  <div class="modal-actions">
    <template v-if="status === 'available'">
      <button class="ghost-button" @click="$emit('close')">{{ t("notNow") }}</button>
      <button class="primary-button" @click="$emit('download')">
        {{ t("installUpdate") }}
      </button>
    </template>
    <template v-else-if="status === 'downloading'">
      <button class="ghost-button" @click="$emit('background')">
        {{ t("continueInBackground") }}
      </button>
      <button class="ghost-button danger" @click="$emit('cancel')">
        {{ t("cancelDownload") }}
      </button>
    </template>
    <template v-else-if="status === 'ready'">
      <button class="ghost-button" @click="$emit('close')">{{ t("notNow") }}</button>
      <button class="primary-button" @click="$emit('install')">
        {{ t("installAndRestart") }}
      </button>
    </template>
    <button v-else-if="status === 'installing'" class="primary-button" disabled>
      {{ t("installAndRestart") }}
    </button>
  </div>
</template>
