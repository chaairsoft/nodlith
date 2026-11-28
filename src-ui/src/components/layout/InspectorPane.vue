<script setup lang="ts">
import FileText from "lucide-vue-next/dist/esm/icons/file-text";
import X from "lucide-vue-next/dist/esm/icons/x";
import type { Language, NoteMeta, UnresolvedLink } from "../../types";
import { translate, type MessageKey } from "../../lib/i18n";

const props = defineProps<{
  language: Language;
  width: number;
  hasVault: boolean;
  active: NoteMeta | null;
  backlinks: NoteMeta[];
  unresolved: UnresolvedLink[];
  bytes: number;
  lines: number;
}>();

const emit = defineEmits<{
  close: [];
  open: [note: NoteMeta];
}>();

const t = (key: MessageKey) => translate(props.language, key);
</script>

<template>
  <aside class="inspector" :style="{ width: `${width}px` }">
    <div class="inspector-header">
      <strong>{{ t("inspector") }}</strong>
      <button
        class="ghost-button"
        :title="t('close')"
        :aria-label="t('close')"
        @click="emit('close')"
      >
        <X :size="13" />
      </button>
    </div>

    <div v-if="!hasVault" class="inspector-empty">
      <FileText :size="20" />
      <p>{{ t("inspectorNoVault") }}</p>
    </div>

    <div v-else-if="!active" class="inspector-empty">
      <FileText :size="20" />
      <p>{{ t("inspectorNoNote") }}</p>
    </div>

    <template v-else>
      <div class="section-label">{{ t("selection") }}</div>
      <div class="card inspector-card">
        <strong>{{ active.title }}</strong>
        <span class="muted path-text">{{ active.relative }}</span>
        <span class="muted">
          {{ bytes }} {{ t("noteBytes") }} · {{ lines }} {{ t("noteLines") }}
        </span>
        <div v-if="active.tags.length" class="tag-row">
          <span v-for="tag in active.tags" :key="tag" class="tag">#{{ tag }}</span>
        </div>
      </div>

      <div class="section-label">
        {{ t("links") }}
        <span v-if="backlinks.length" class="section-count">{{ backlinks.length }}</span>
      </div>
      <div v-if="backlinks.length" class="backlinks">
        <button
          v-for="item in backlinks"
          :key="item.path"
          class="link-row"
          @click="emit('open', item)"
        >
          {{ item.title }}
        </button>
      </div>
      <p v-else class="inspector-hint">{{ t("noBacklinks") }}</p>

      <div class="section-label">
        {{ t("unresolved") }}
        <span v-if="unresolved.length" class="section-count">{{ unresolved.length }}</span>
      </div>
      <div v-if="unresolved.length" class="backlinks">
        <span v-for="item in unresolved" :key="item.raw" class="inspector-raw">
          {{ item.raw }}
        </span>
      </div>
      <p v-else class="inspector-hint">{{ t("noUnresolved") }}</p>
    </template>
  </aside>
</template>
