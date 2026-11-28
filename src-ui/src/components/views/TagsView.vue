<script setup lang="ts">
import type { Language, NoteMeta, TagGroup } from "../../types";
import { translate, translateFormat, type MessageKey } from "../../lib/i18n";

const props = defineProps<{
  language: Language;
  loading: boolean;
  groups: TagGroup[];
}>();

const emit = defineEmits<{ open: [note: NoteMeta] }>();

const t = (key: MessageKey) => translate(props.language, key);
const tFormat = (key: MessageKey, values: Record<string, string | number>) =>
  translateFormat(props.language, key, values);
</script>

<template>
  <div class="page">
    <h1>{{ t("tags") }}</h1>
    <p class="muted">{{ tFormat("tagsCount", { count: groups.length }) }}</p>
    <div v-if="loading" class="muted">{{ t("scanning") }}</div>
    <div v-else-if="groups.length === 0" class="muted">{{ t("noTags") }}</div>
    <div v-else class="tag-groups">
      <section v-for="group in groups" :key="group.tag" class="card">
        <div class="tag-group-header">
          <strong>#{{ group.tag }}</strong>
          <span class="muted">{{ group.count }}</span>
        </div>
        <button
          v-for="note in group.notes"
          :key="note.path"
          class="link-row"
          @click="emit('open', note)"
        >
          {{ note.title }}
        </button>
      </section>
    </div>
  </div>
</template>
