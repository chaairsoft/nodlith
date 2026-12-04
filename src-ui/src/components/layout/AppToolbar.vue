<script setup lang="ts">
import FolderOpen from "lucide-vue-next/dist/esm/icons/folder-open";
import FolderPlus from "lucide-vue-next/dist/esm/icons/folder-plus";
import Languages from "lucide-vue-next/dist/esm/icons/languages";
import Moon from "lucide-vue-next/dist/esm/icons/moon";
import PanelLeftClose from "lucide-vue-next/dist/esm/icons/panel-left-close";
import PanelLeftOpen from "lucide-vue-next/dist/esm/icons/panel-left-open";
import PanelRightClose from "lucide-vue-next/dist/esm/icons/panel-right-close";
import PanelRightOpen from "lucide-vue-next/dist/esm/icons/panel-right-open";
import Redo2 from "lucide-vue-next/dist/esm/icons/redo-2";
import FilePlus from "lucide-vue-next/dist/esm/icons/file-plus";
import Search from "lucide-vue-next/dist/esm/icons/search";
import Sun from "lucide-vue-next/dist/esm/icons/sun";
import Undo2 from "lucide-vue-next/dist/esm/icons/undo-2";
import { translate, translateFormat, type MessageKey } from "../../lib/i18n";
import type { Language, Theme, UpdateStatus } from "../../types";

const props = defineProps<{
  language: Language;
  dir: "rtl" | "ltr";
  theme: Theme;
  sidebarOpen: boolean;
  inspectorOpen: boolean;
  vaultName: string;
  activeTitle: string;
  hasVault: boolean;
  canRedo: boolean;
  updateStatus: UpdateStatus;
  updateBannerDismissed: boolean;
  pendingUpdateVersion: string;
}>();

defineEmits<{
  "toggle-sidebar": [];
  "open-quick-open": [];
  "new-note": [];
  "new-folder": [];
  undo: [];
  redo: [];
  "pick-vault": [];
  "toggle-language": [];
  "toggle-theme": [];
  "toggle-inspector": [];
  "dismiss-update": [];
  "install-update": [];
}>();

const t = (key: MessageKey) => translate(props.language, key);
const tFormat = (key: MessageKey, values: Record<string, string | number>) =>
  translateFormat(props.language, key, values);
</script>

<template>
  <div class="toolbar">
    <button
      class="icon-button"
      :title="sidebarOpen ? t('hideSidebar') : t('showSidebar')"
      :aria-label="sidebarOpen ? t('hideSidebar') : t('showSidebar')"
      @click="$emit('toggle-sidebar')"
    >
      <component
        :is="
          sidebarOpen
            ? dir === 'rtl'
              ? PanelRightClose
              : PanelLeftClose
            : dir === 'rtl'
              ? PanelRightOpen
              : PanelLeftOpen
        "
        :size="17"
      />
    </button>
    <div class="breadcrumb">
      <span :title="vaultName || t('noVault')">{{ vaultName || t("noVault") }}</span>
      <span class="chevron">{{ dir === "rtl" ? "‹" : "›" }}</span>
      <span :title="activeTitle || t('noNote')">{{ activeTitle || t("noNote") }}</span>
    </div>
    <div class="toolbar-spacer"></div>
    <button
      class="search-trigger"
      :title="t('quickOpen')"
      :aria-label="t('quickOpen')"
      @click="$emit('open-quick-open')"
    >
      <Search :size="14" class="search-svg" />
      <span class="search-trigger-label">{{ t("quickOpen") }}</span>
      <kbd>Ctrl K</kbd>
    </button>
    <span v-if="hasVault" class="toolbar-separator" aria-hidden="true"></span>
    <button
      v-if="hasVault"
      class="icon-button"
      :title="t('newNote')"
      :aria-label="t('newNote')"
      @click="$emit('new-note')"
    >
      <FilePlus :size="17" />
    </button>
    <button
      v-if="hasVault"
      class="icon-button"
      :title="t('newFolder')"
      :aria-label="t('newFolder')"
      @click="$emit('new-folder')"
    >
      <FolderPlus :size="17" />
    </button>
    <button
      v-if="hasVault"
      class="icon-button"
      :title="t('undo')"
      :aria-label="t('undo')"
      @click="$emit('undo')"
    >
      <Undo2 :size="17" />
    </button>
    <button
      v-if="hasVault"
      class="icon-button"
      :title="t('redo')"
      :aria-label="t('redo')"
      :disabled="!canRedo"
      @click="$emit('redo')"
    >
      <Redo2 :size="17" />
    </button>
    <button
      v-if="hasVault"
      class="icon-button"
      :title="t('openVault')"
      @click="$emit('pick-vault')"
    >
      <FolderOpen :size="17" />
    </button>
    <button class="icon-button" :title="t('language')" @click="$emit('toggle-language')">
      <Languages :size="17" />
    </button>
    <button class="icon-button" :title="t('theme')" @click="$emit('toggle-theme')">
      <Sun v-if="theme === 'dark'" :size="17" />
      <Moon v-else :size="17" />
    </button>
    <span class="toolbar-separator" aria-hidden="true"></span>
    <button
      class="icon-button"
      :title="inspectorOpen ? t('hideInspector') : t('showInspector')"
      :aria-label="inspectorOpen ? t('hideInspector') : t('showInspector')"
      @click="$emit('toggle-inspector')"
    >
      <component
        :is="
          inspectorOpen
            ? dir === 'rtl'
              ? PanelLeftClose
              : PanelRightClose
            : dir === 'rtl'
              ? PanelLeftOpen
              : PanelRightOpen
        "
        :size="17"
      />
    </button>
  </div>

  <div
    v-if="updateStatus === 'ready' && !updateBannerDismissed"
    class="update-banner"
    role="status"
  >
    <div class="update-banner-text">
      <strong>{{ t("updateReadyBannerTitle") }}</strong>
      <span>
        {{ tFormat("updateReadyBannerBody", { version: pendingUpdateVersion }) }}
      </span>
    </div>
    <div class="update-banner-actions">
      <button class="ghost-button" @click="$emit('dismiss-update')">
        {{ t("later") }}
      </button>
      <button class="primary-button" @click="$emit('install-update')">
        {{ t("restartNow") }}
      </button>
    </div>
  </div>
</template>
