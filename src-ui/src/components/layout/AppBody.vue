<script setup lang="ts">
import AppSidebar from "./AppSidebar.vue";
import StatusBar from "./StatusBar.vue";
import InspectorPane from "./InspectorPane.vue";
import NoteWorkspace from "./NoteWorkspace.vue";
import TagsView from "../views/TagsView.vue";
import TrashView from "../views/TrashView.vue";
import SettingsView from "../views/SettingsView.vue";
import GraphPage from "../graph/GraphPage.vue";
import type { TreeNode } from "../../lib/tree";
import { translate, translateFormat, type MessageKey } from "../../lib/i18n";
import type {
  AppView,
  FontOption,
  GraphData,
  GraphNode,
  Language,
  NoteMeta,
  ResolvedTheme,
  TagGroup,
  Theme,
  TrashEntry,
  UpdateFailureReason,
  UpdateMode,
  UpdateStatus,
  VaultSummary,
} from "../../types";
import type { Workspace } from "../../workspace";

const props = defineProps<{
  workspace: Workspace;
  language: Language;
  effectiveTheme: ResolvedTheme;
  theme: Theme;
  sidebarOpen: boolean;
  inspectorOpen: boolean;
  sidebarWidth: number;
  inspectorWidth: number;
  vault: VaultSummary | null;
  notes: NoteMeta[];
  tree: TreeNode[];
  expanded: Set<string>;
  active: NoteMeta | null;
  loading: boolean;
  vaultError: string;
  view: AppView;
  refreshing: boolean;
  tagsLoading: boolean;
  tagGroups: TagGroup[];
  trashLoading: boolean;
  trashEntries: TrashEntry[];
  graph: GraphData;
  graphMode: "folders" | "links";
  graphExpanded: Set<string>;
  selectedGraph: { node: GraphNode; backlinks: GraphNode[] } | null;
  dirty: boolean;
  html: string;
  activeExternal: "conflict" | "missing" | null;
  activeBytes: number;
  activeLines: number;
  noteFontFamily: string;
  draggedTabPath: string | null;
  tabDropTarget: string | null;
  setEditorRef: (value: unknown) => void;
  setPreviewBody: (value: unknown) => void;
  latinFontId: string;
  arabicFontId: string;
  latinFontOptions: FontOption[];
  arabicFontOptions: FontOption[];
  appVersion: string;
  updaterSupported: boolean;
  updateMode: UpdateMode;
  updateChecking: boolean;
  updateStatus: UpdateStatus;
  updateIssue: UpdateFailureReason | null;
  updateDetail: string;
  pendingUpdateVersion: string | null;
  dataBusy: boolean;
  autosaveSeconds: number;
  backlinks: NoteMeta[];
  unresolved: { source: string; raw: string }[];
  updateBadge: string;
}>();

defineEmits<{
  "toggle-dir": [path: string];
  "open-note": [note: NoteMeta];
  "open-menu": [{ node: TreeNode; x: number; y: number }];
  "close-vault": [];
  refresh: [];
  "new-note": [];
  "new-folder": [];
  hide: [];
  notes: [];
  tags: [];
  graph: [];
  trash: [];
  settings: [];
  about: [];
  "collapse-all": [];
  "reveal-active": [];
  "move-on": [{ source: TreeNode; target: TreeNode }];
  "move-root": [source: TreeNode];
  resize: ["sidebar" | "inspector", PointerEvent];
  "close-tab": [note: NoteMeta];
  "request-close-all": [];
  save: [force?: boolean];
  "toggle-mode": [];
  "keep-editing-missing": [];
  "reload-active": [];
  "keep-my-version": [];
  "preview-click": [event: MouseEvent];
  "open-new-note": [];
  "open-new-folder": [];
  "pick-vault": [];
  "tabs-pointerdown": [event: PointerEvent];
  "tabs-click-capture": [event: MouseEvent];
  "update:graph-mode": [mode: "folders" | "links"];
  "toggle-folder": [path: string];
  "select-graph": [id: string];
  "open-graph-node": [id: string];
  "reveal-graph-node": [id: string];
  "collapse-folders": [];
  restore: [entry: TrashEntry];
  purge: [entry: TrashEntry];
  "empty-trash": [];
  "update:language": [value: Language];
  "update:theme": [value: Theme];
  "update:latin-font-id": [value: string];
  "update:arabic-font-id": [value: string];
  "check-updates": [];
  "set-update-mode": [mode: UpdateMode];
  "reset-settings": [];
  "set-autosave": [seconds: number];
  "export-vault": [];
  "import-vault": [];
  "copy-diagnostics": [];
  "clear-cache": [];
  "close-inspector": [];
  "open-updates": [];
}>();

const t = (key: MessageKey) => translate(props.language, key);
const tFormat = (key: MessageKey, values: Record<string, string | number>) =>
  translateFormat(props.language, key, values);
</script>

<template>
  <div class="body">
    <AppSidebar
      v-if="sidebarOpen"
      :language="language"
      :width="sidebarWidth"
      :vault="vault"
      :notes="notes"
      :tree="tree"
      :expanded="expanded"
      :active-path="active?.path"
      :loading="loading"
      :vault-error="vaultError"
      :view="view"
      :refreshing="refreshing"
      @toggle="$emit('toggle-dir', $event)"
      @open="$emit('open-note', $event)"
      @menu="$emit('open-menu', $event)"
      @close-vault="$emit('close-vault')"
      @refresh="$emit('refresh')"
      @new-note="$emit('new-note')"
      @new-folder="$emit('new-folder')"
      @hide="$emit('hide')"
      @notes="$emit('notes')"
      @tags="$emit('tags')"
      @graph="$emit('graph')"
      @trash="$emit('trash')"
      @settings="$emit('settings')"
      @about="$emit('about')"
      @collapse-all="$emit('collapse-all')"
      @reveal-active="$emit('reveal-active')"
      @move-on="$emit('move-on', $event)"
      @move-root="$emit('move-root', $event)"
    />

    <div
      v-if="sidebarOpen"
      class="resize-handle resize-sidebar"
      @pointerdown="$emit('resize', 'sidebar', $event)"
    ></div>

    <main class="main">
      <NoteWorkspace
        v-if="view === 'notes'"
        :workspace="workspace"
        :language="language"
        :effective-theme="effectiveTheme"
        :dirty="dirty"
        :html="html"
        :active-external="activeExternal"
        :active-bytes="activeBytes"
        :active-lines="activeLines"
        :note-font-family="noteFontFamily"
        :dragged-tab-path="draggedTabPath"
        :tab-drop-target="tabDropTarget"
        :set-editor-ref="setEditorRef"
        :set-preview-body="setPreviewBody"
        @open-note="$emit('open-note', $event)"
        @close-tab="$emit('close-tab', $event)"
        @request-close-all="$emit('request-close-all')"
        @save="$emit('save', $event)"
        @toggle-mode="$emit('toggle-mode')"
        @keep-editing-missing="$emit('keep-editing-missing')"
        @reload-active="$emit('reload-active')"
        @keep-my-version="$emit('keep-my-version')"
        @preview-click="$emit('preview-click', $event)"
        @open-new-note="$emit('open-new-note')"
        @open-new-folder="$emit('open-new-folder')"
        @pick-vault="$emit('pick-vault')"
        @tabs-pointerdown="$emit('tabs-pointerdown', $event)"
        @tabs-click-capture="$emit('tabs-click-capture', $event)"
      />

      <TagsView
        v-else-if="view === 'tags'"
        :language="language"
        :loading="tagsLoading"
        :groups="tagGroups"
        @open="$emit('open-note', $event)"
      />

      <GraphPage
        v-else-if="view === 'graph'"
        :language="language"
        :notes="notes"
        :folders="vault?.folders ?? []"
        :graph="graph"
        :graph-mode="graphMode"
        :graph-expanded="graphExpanded"
        :selected-graph="selectedGraph"
        :active-path="active?.path"
        :effective-theme="effectiveTheme"
        @update:graph-mode="$emit('update:graph-mode', $event)"
        @toggle-folder="$emit('toggle-folder', $event)"
        @select="$emit('select-graph', $event)"
        @open="$emit('open-note', $event)"
        @open-graph-node="$emit('open-graph-node', $event)"
        @reveal-graph-node="$emit('reveal-graph-node', $event)"
        @collapse-folders="$emit('collapse-folders')"
      />

      <TrashView
        v-else-if="view === 'trash'"
        :language="language"
        :loading="trashLoading"
        :has-vault="Boolean(vault)"
        :entries="trashEntries"
        @restore="$emit('restore', $event)"
        @purge="$emit('purge', $event)"
        @empty="$emit('empty-trash')"
      />

      <SettingsView
        v-else
        :language="language"
        :theme="theme"
        :latin-font-id="latinFontId"
        :arabic-font-id="arabicFontId"
        :vault-root="vault?.root || t('noVault')"
        :latin-font-options="latinFontOptions"
        :arabic-font-options="arabicFontOptions"
        :app-version="appVersion"
        :updater-supported="updaterSupported"
        :update-mode="updateMode"
        :update-checking="updateChecking"
        :update-status="updateStatus"
        :update-issue="updateIssue"
        :update-detail="updateDetail"
        :update-version="pendingUpdateVersion"
        :data-busy="dataBusy"
        :autosave-seconds="autosaveSeconds"
        @update:language="$emit('update:language', $event)"
        @update:theme="$emit('update:theme', $event)"
        @update:latin-font-id="$emit('update:latin-font-id', $event)"
        @update:arabic-font-id="$emit('update:arabic-font-id', $event)"
        @check-updates="$emit('check-updates')"
        @set-update-mode="$emit('set-update-mode', $event)"
        @reset-settings="$emit('reset-settings')"
        @set-autosave="$emit('set-autosave', $event)"
        @export-vault="$emit('export-vault')"
        @import-vault="$emit('import-vault')"
        @copy-diagnostics="$emit('copy-diagnostics')"
        @clear-cache="$emit('clear-cache')"
      />
    </main>

    <div
      v-if="inspectorOpen"
      class="resize-handle resize-inspector"
      @pointerdown="$emit('resize', 'inspector', $event)"
    ></div>

    <InspectorPane
      v-if="inspectorOpen"
      :language="language"
      :width="inspectorWidth"
      :has-vault="Boolean(vault)"
      :active="active"
      :backlinks="backlinks"
      :unresolved="unresolved"
      :bytes="activeBytes"
      :lines="activeLines"
      @close="$emit('close-inspector')"
      @open="$emit('open-note', $event)"
    />
  </div>

  <StatusBar
    :vault-label="vault?.name || t('noVault')"
    :status-label="active ? (dirty ? t('unsaved') : t('saved')) : t('noNote')"
    :notes-label="tFormat('notesCount', { count: notes.length })"
    :theme-label="effectiveTheme === 'dark' ? t('dark') : t('light')"
    :version="appVersion"
    :update-label="updateBadge"
    :update-ready="updateStatus === 'ready'"
    @open-updates="$emit('open-updates')"
  />
</template>
