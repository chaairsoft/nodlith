<script setup lang="ts">
import { computed, nextTick, onMounted, ref, watch } from "vue";
import FileText from "lucide-vue-next/dist/esm/icons/file-text";
import SearchIcon from "lucide-vue-next/dist/esm/icons/search";
import type { Language, NoteMeta, SearchHit, SearchMode } from "../../types";
import { translate, type MessageKey } from "../../lib/i18n";

const props = defineProps<{
  language: Language;
  mode: SearchMode;
  files: NoteMeta[];
  hits: SearchHit[];
  loading: boolean;
}>();

const query = defineModel<string>("query", { required: true });
const emit = defineEmits<{
  "update:mode": [mode: SearchMode];
  "select-note": [note: NoteMeta];
  "select-hit": [hit: SearchHit];
  close: [];
}>();

const input = ref<HTMLInputElement | null>(null);
const activeIndex = ref(0);
const t = (key: MessageKey) => translate(props.language, key);

const total = computed(() =>
  props.mode === "files" ? props.files.length : props.hits.length,
);

watch([query, () => props.files, () => props.hits, () => props.mode], () => {
  activeIndex.value = 0;
});

onMounted(() => {
  void nextTick(() => input.value?.focus());
});

function setMode(mode: SearchMode) {
  if (mode === props.mode) return;
  emit("update:mode", mode);
  void nextTick(() => input.value?.focus());
}

function move(delta: number) {
  const count = total.value;
  if (!count) return;
  activeIndex.value = (activeIndex.value + delta + count) % count;
}

function choose() {
  if (props.mode === "files") {
    const note = props.files[activeIndex.value];
    if (note) emit("select-note", note);
    return;
  }
  const hit = props.hits[activeIndex.value];
  if (hit) emit("select-hit", hit);
}
</script>

<template>
  <div class="palette-backdrop" @click.self="emit('close')">
    <div class="palette" role="dialog" aria-modal="true" :aria-label="t('quickOpen')">
      <div class="palette-input">
        <SearchIcon :size="16" class="palette-search" />
        <input
          ref="input"
          v-model="query"
          dir="auto"
          :placeholder="props.mode === 'files' ? t('quickOpenHint') : t('searchContentPlaceholder')"
          :aria-label="t('quickOpenHint')"
          autocomplete="off"
          spellcheck="false"
          @keydown.down.prevent="move(1)"
          @keydown.up.prevent="move(-1)"
          @keydown.tab.prevent="setMode(props.mode === 'files' ? 'content' : 'files')"
          @keydown.enter.prevent="choose"
          @keydown.esc.prevent="emit('close')"
        />
        <kbd>Esc</kbd>
      </div>
      <div class="palette-modes" role="tablist">
        <button
          class="palette-mode"
          role="tab"
          :aria-selected="props.mode === 'files'"
          :class="{ active: props.mode === 'files' }"
          @click="setMode('files')"
        >
          {{ t("searchModeFiles") }}
        </button>
        <button
          class="palette-mode"
          role="tab"
          :aria-selected="props.mode === 'content'"
          :class="{ active: props.mode === 'content' }"
          @click="setMode('content')"
        >
          {{ t("searchModeContent") }}
        </button>
        <span class="palette-mode-hint"><kbd>Tab</kbd></span>
      </div>
      <div class="palette-list">
        <template v-if="props.mode === 'files'">
          <button
            v-for="(note, index) in props.files"
            :key="note.path"
            class="palette-row"
            :class="{ active: index === activeIndex }"
            @click="emit('select-note', note)"
            @mousemove="activeIndex = index"
          >
            <FileText :size="14" class="palette-icon" />
            <span class="palette-title">{{ note.title }}</span>
            <span class="palette-path">{{ note.relative }}</span>
          </button>
          <div v-if="props.files.length === 0" class="palette-empty">
            {{ t("noQuickResults") }}
          </div>
        </template>
        <template v-else>
          <div v-if="props.loading" class="palette-empty">{{ t("scanning") }}</div>
          <template v-else-if="props.hits.length > 0">
            <button
              v-for="(hit, index) in props.hits"
              :key="`${hit.path}:${index}`"
              class="palette-row palette-hit"
              :class="{ active: index === activeIndex }"
              @click="emit('select-hit', hit)"
              @mousemove="activeIndex = index"
            >
              <FileText :size="14" class="palette-icon" />
              <span class="palette-title">{{ hit.title }}</span>
              <span class="palette-path">{{ hit.relative }}</span>
              <span v-if="hit.snippet" class="palette-snippet">{{ hit.snippet }}</span>
            </button>
          </template>
          <div v-else-if="query.trim().length < 2" class="palette-empty">
            {{ t("searchContentHint") }}
          </div>
          <div v-else class="palette-empty">{{ t("noResults") }}</div>
        </template>
      </div>
      <div class="palette-footer">
        <span><kbd>↑</kbd><kbd>↓</kbd> {{ t("navigate") }}</span>
        <span><kbd>Enter</kbd> {{ t("openAction") }}</span>
        <span><kbd>Esc</kbd> {{ t("close") }}</span>
      </div>
    </div>
  </div>
</template>
