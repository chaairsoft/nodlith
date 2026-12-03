<script setup lang="ts">
import { translate, translateFormat, type MessageKey } from "../../lib/i18n";
import type { Language } from "../../types";

const props = defineProps<{
  language: Language;
  version: string;
}>();

defineEmits<{
  close: [];
  "open-link": [url: string];
}>();

const t = (key: MessageKey) => translate(props.language, key);

const links = [
  { label: "repository", url: "https://github.com/chaairsoft/nodlith" },
  { label: "releases", url: "https://github.com/chaairsoft/nodlith/releases" },
  { label: "reportIssue", url: "https://github.com/chaairsoft/nodlith/issues" },
  {
    label: "license",
    url: "https://github.com/chaairsoft/nodlith/blob/main/LICENSE",
  },
] as const;
</script>

<template>
  <h2>{{ t("about") }}</h2>
  <p class="about-version">
    {{ translateFormat(language, "aboutVersion", { version }) }}
  </p>
  <p>{{ t("aboutDescription") }}</p>
  <p class="muted">{{ t("aboutPrivacy") }}</p>
  <div class="about-links">
    <button
      v-for="link in links"
      :key="link.url"
      class="link-button"
      @click="$emit('open-link', link.url)"
    >
      {{ t(link.label) }}
    </button>
  </div>
  <p class="muted about-meta">
    {{ translateFormat(language, "aboutDeveloper", { developer: "chaairsoft" }) }} ·
    {{ t("aboutCopyright") }}
  </p>
  <div class="modal-actions">
    <button class="primary-button" @click="$emit('close')">{{ t("close") }}</button>
  </div>
</template>
