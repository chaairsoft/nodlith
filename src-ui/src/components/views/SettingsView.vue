<script setup lang="ts">
import { computed } from "vue";
import type {
  FontOption,
  Language,
  Theme,
  UpdateFailureReason,
  UpdateMode,
  UpdateStatus,
} from "../../types";
import { updateIssueKey } from "../../lib/update";
import {
  translate,
  translateFormat,
  type MessageKey,
} from "../../lib/i18n";

const language = defineModel<Language>("language", { required: true });
const theme = defineModel<Theme>("theme", { required: true });
const latinFontId = defineModel<string>("latinFontId", { required: true });
const arabicFontId = defineModel<string>("arabicFontId", { required: true });

const emit = defineEmits<{
  "reset-settings": [];
  "set-autosave": [seconds: number];
  "export-vault": [];
  "import-vault": [];
  "copy-diagnostics": [];
  "clear-cache": [];
  "check-updates": [];
  "set-update-mode": [mode: UpdateMode];
}>();

const props = defineProps<{
  vaultRoot: string;
  latinFontOptions: FontOption[];
  arabicFontOptions: FontOption[];
  appVersion: string;
  updaterSupported: boolean;
  updateMode: UpdateMode;
  updateChecking: boolean;
  updateStatus: UpdateStatus;
  updateIssue: UpdateFailureReason | null;
  updateDetail: string;
  updateVersion: string | null;
  dataBusy: boolean;
  autosaveSeconds: number;
}>();

const t = (key: MessageKey) => translate(language.value, key);
const tFormat = (key: MessageKey, values: Record<string, string | number>) =>
  translateFormat(language.value, key, values);

function onAutosaveChange(event: Event) {
  const value = Number((event.target as HTMLSelectElement).value);
  emit("set-autosave", Number.isFinite(value) ? value : 0);
}

function onToggleAutoUpdates(event: Event) {
  const checked = (event.target as HTMLInputElement).checked;
  emit("set-update-mode", checked ? "auto" : "off");
}

const latinStack = computed(
  () =>
    props.latinFontOptions.find((font) => font.id === latinFontId.value)?.stack ??
    props.latinFontOptions[0]?.stack ??
    "",
);
const arabicStack = computed(
  () =>
    props.arabicFontOptions.find((font) => font.id === arabicFontId.value)?.stack ??
    props.arabicFontOptions[0]?.stack ??
    "",
);
</script>

<template>
<div class="settings-page">
  <h1>{{ t("settings") }}</h1>
  <p class="muted">{{ vaultRoot }}</p>

  <section class="card">
    <h3>{{ t("language") }}</h3>
    <div class="settings-row">
      <button class="ghost-button" :class="{ selected: language === 'en' }" @click="language = 'en'">
        English
      </button>
      <button class="ghost-button" :class="{ selected: language === 'ar' }" @click="language = 'ar'">
        العربية
      </button>
      <span class="settings-value">{{ t("direction") }}</span>
    </div>
    <div class="settings-row">
      <span>{{ t("rightToLeft") }}</span>
      <span>{{ t("leftToRight") }}</span>
    </div>
  </section>

  <section class="card">
    <h3>{{ t("theme") }}</h3>
    <div class="settings-row">
      <button class="ghost-button" :class="{ selected: theme === 'dark' }" @click="theme = 'dark'">
        {{ t("dark") }}
      </button>
      <button class="ghost-button" :class="{ selected: theme === 'light' }" @click="theme = 'light'">
        {{ t("light") }}
      </button>
      <button class="ghost-button" :class="{ selected: theme === 'system' }" @click="theme = 'system'">
        {{ t("system") }}
      </button>
    </div>
  </section>

  <section class="card">
    <h3>{{ t("typography") }}</h3>
    <div class="settings-field">
      <label for="latin-font">{{ t("latinFont") }}</label>
      <select id="latin-font" v-model="latinFontId" dir="ltr">
        <option v-for="font in latinFontOptions" :key="font.id" :value="font.id">
          {{ font.label }}
        </option>
      </select>
      <p class="font-preview" :style="{ fontFamily: latinStack }">
        The quick brown fox jumps over the lazy dog.
      </p>
    </div>
    <div class="settings-field">
      <label for="arabic-font">{{ t("arabicFont") }}</label>
      <select id="arabic-font" v-model="arabicFontId" dir="rtl">
        <option v-for="font in arabicFontOptions" :key="font.id" :value="font.id">
          {{ font.label }}
        </option>
      </select>
      <p class="font-preview" :style="{ fontFamily: arabicStack }">
        أبجد هوز حطي كلمن، سعفص قرشت ثخذ ضظغ.
      </p>
    </div>
  </section>

  <section class="card">
    <h3>{{ t("updates") }}</h3>
    <p class="settings-hint">{{ t("currentVersion") }}: {{ props.appVersion }}</p>
    <label class="settings-check">
      <input
        type="checkbox"
        :checked="props.updateMode === 'auto'"
        :disabled="!props.updaterSupported"
        @change="onToggleAutoUpdates"
      />
      <span>{{ t("checkAutomatically") }}</span>
    </label>
    <p class="settings-hint">{{ t("updatesHint") }}</p>
    <div class="settings-actions">
      <button
        class="ghost-button"
        :disabled="!props.updaterSupported || props.updateChecking"
        @click="emit('check-updates')"
      >
        {{ props.updateChecking ? t("checkingUpdates") : t("checkNow") }}
      </button>
    </div>
    <p v-if="!props.updaterSupported" class="settings-hint">
      {{ t("updatesUnavailable") }}
    </p>
    <p v-else-if="props.updateStatus === 'current'" class="settings-hint">
      {{ t("upToDate") }}
    </p>
    <p
      v-else-if="props.updateStatus === 'available' && props.updateVersion"
      class="settings-hint"
    >
      {{ tFormat("updateAvailable", { version: props.updateVersion }) }}
    </p>
    <p v-else-if="props.updateStatus === 'unpublished'" class="settings-hint">
      {{ t("updatesUnpublished") }}
    </p>
    <p v-else-if="props.updateStatus === 'downloading'" class="settings-hint">
      {{ t("updatesDownloading") }}
    </p>
    <p v-else-if="props.updateStatus === 'ready'" class="settings-hint">
      {{ t("updateReadyTitle") }}
    </p>
    <p
      v-else-if="props.updateStatus === 'error'"
      class="settings-hint"
      :title="props.updateDetail || undefined"
    >
      {{ t(updateIssueKey(props.updateIssue ?? "failed")) }}
    </p>
  </section>

  <section class="card">
    <h3>{{ t("dataSettings") }}</h3>
    <p class="settings-hint">{{ t("dataSettingsHint") }}</p>
    <div class="settings-field">
      <label for="autosave">{{ t("autosave") }}</label>
      <select
        id="autosave"
        :value="props.autosaveSeconds"
        @change="onAutosaveChange"
      >
        <option :value="0">{{ t("autosaveOff") }}</option>
        <option :value="15">15 s</option>
        <option :value="30">30 s</option>
        <option :value="60">60 s</option>
        <option :value="120">120 s</option>
      </select>
      <p class="settings-hint">{{ t("autosaveHint") }}</p>
    </div>
    <div class="settings-actions">
      <button class="ghost-button" :disabled="props.dataBusy" @click="emit('export-vault')">
        {{ t("exportVault") }}
      </button>
      <button class="ghost-button" :disabled="props.dataBusy" @click="emit('import-vault')">
        {{ t("importVault") }}
      </button>
      <button class="ghost-button" :disabled="props.dataBusy" @click="emit('copy-diagnostics')">
        {{ t("copyDiagnostics") }}
      </button>
      <button class="ghost-button" :disabled="props.dataBusy" @click="emit('clear-cache')">
        {{ t("clearCache") }}
      </button>
      <button class="ghost-button danger" @click="emit('reset-settings')">
        {{ t("resetSettings") }}
      </button>
    </div>
  </section>
</div>
</template>
