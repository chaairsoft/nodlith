<script setup lang="ts">
import AboutDialog from "./AboutDialog.vue";
import WhatsNewDialog from "./WhatsNewDialog.vue";
import RecoveryDialog from "./RecoveryDialog.vue";
import UpdateDialog from "./UpdateDialog.vue";
import NewNoteDialog from "./NewNoteDialog.vue";
import NewFolderDialog from "./NewFolderDialog.vue";
import RenameDialog from "./RenameDialog.vue";
import UnsavedDialog from "./UnsavedDialog.vue";
import PurgeDialog from "./PurgeDialog.vue";
import EmptyTrashDialog from "./EmptyTrashDialog.vue";
import DeleteDialog from "./DeleteDialog.vue";
import CloseVaultDialog from "./CloseVaultDialog.vue";
import CloseAllDialog from "./CloseAllDialog.vue";
import QuitDialog from "./QuitDialog.vue";
import ResetSettingsDialog from "./ResetSettingsDialog.vue";
import UpdatesWelcomeDialog from "./UpdatesWelcomeDialog.vue";
import type { DialogName } from "./types";
import type { Language, UpdateStatus } from "../../types";

interface FolderResolution {
  absolute: string | null;
  error: string | null;
}

const props = defineProps<{
  modal: DialogName;
  language: Language;
  folders: string[];

  newNoteName: string;
  newNoteFolderText: string;
  newNoteError: string;
  newNoteResolution: FolderResolution;

  newFolderName: string;
  newFolderParentText: string;
  newFolderError: string;
  newFolderParentResolution: FolderResolution;

  renameIsDir: boolean;
  renameName: string;
  renameError: string;
  dirtyAny: boolean;

  pendingCloseTitle: string;

  pendingPurgeName: string;
  pendingPurgeRelative: string;

  trashCount: number;

  pendingDeleteName: string;
  pendingDeleteIsDir: boolean;
  pendingDeleteRelative: string;
  pendingDeleteNoteCount: number;
  pendingDeleteDirty: boolean;

  dirtyCount: number;

  updateStatus: UpdateStatus;
  updateVersion: string;
  updateNotes: string;
  updateSizeLabel: string;
  updateDownloadLabel: string;
  updateProgress: number;

  recoveryCount: number;

  whatsNewVersion: string;
  whatsNewNotes: string;

  appVersion: string;
}>();

defineEmits<{
  backdrop: [];
  cancel: [dialog: DialogName];
  "create-note": [];
  "create-folder": [];
  "confirm-rename": [];
  "confirm-purge": [];
  "confirm-empty-trash": [];
  "confirm-delete": [];
  "discard-close": [];
  "save-close": [];
  "close-vault-now": [];
  "save-close-vault": [];
  "close-all-now": [];
  "save-close-all": [];
  "discard-quit": [];
  "save-quit": [];
  "reset-settings": [];
  "enable-updates": [];
  "decline-updates": [];
  "update-close": [];
  "update-download": [];
  "update-background": [];
  "update-cancel": [];
  "update-install": [];
  "recovery-restore": [];
  "recovery-discard": [];
  "about-open-link": [href: string];
  "update:newNoteName": [value: string];
  "update:newNoteFolderText": [value: string];
  "update:newFolderName": [value: string];
  "update:newFolderParentText": [value: string];
  "update:renameName": [value: string];
}>();
</script>

<template>
  <div v-if="props.modal" class="modal-backdrop" @click.self="$emit('backdrop')">
    <div class="modal" role="dialog" aria-modal="true">
      <NewNoteDialog
        v-if="props.modal === 'new-note'"
        :language="language"
        :folders="folders"
        :absolute="newNoteResolution.absolute"
        :folder-error="newNoteResolution.error"
        :error="newNoteError"
        :folder-text="newNoteFolderText"
        :name="newNoteName"
        @update:folder-text="$emit('update:newNoteFolderText', $event)"
        @update:name="$emit('update:newNoteName', $event)"
        @create="$emit('create-note')"
        @cancel="$emit('cancel', props.modal)"
      />

      <NewFolderDialog
        v-else-if="props.modal === 'new-folder'"
        :language="language"
        :folders="folders"
        :absolute="newFolderParentResolution.absolute"
        :folder-error="newFolderParentResolution.error"
        :error="newFolderError"
        :parent-text="newFolderParentText"
        :name="newFolderName"
        @update:parent-text="$emit('update:newFolderParentText', $event)"
        @update:name="$emit('update:newFolderName', $event)"
        @create="$emit('create-folder')"
        @cancel="$emit('cancel', props.modal)"
      />

      <RenameDialog
        v-else-if="props.modal === 'rename'"
        :language="language"
        :is-dir="renameIsDir"
        :error="renameError"
        :dirty="dirtyAny"
        :name="renameName"
        @update:name="$emit('update:renameName', $event)"
        @confirm="$emit('confirm-rename')"
        @cancel="$emit('cancel', props.modal)"
      />

      <UnsavedDialog
        v-else-if="props.modal === 'unsaved'"
        :language="language"
        :title="pendingCloseTitle"
        @cancel="$emit('cancel', props.modal)"
        @discard="$emit('discard-close')"
        @save="$emit('save-close')"
      />

      <PurgeDialog
        v-else-if="props.modal === 'purge'"
        :language="language"
        :name="pendingPurgeName"
        :relative="pendingPurgeRelative"
        @cancel="$emit('cancel', props.modal)"
        @confirm="$emit('confirm-purge')"
      />

      <EmptyTrashDialog
        v-else-if="props.modal === 'empty-trash'"
        :language="language"
        :count="trashCount"
        @cancel="$emit('cancel', props.modal)"
        @confirm="$emit('confirm-empty-trash')"
      />

      <DeleteDialog
        v-else-if="props.modal === 'delete'"
        :language="language"
        :name="pendingDeleteName"
        :is-dir="pendingDeleteIsDir"
        :relative="pendingDeleteRelative"
        :note-count="pendingDeleteNoteCount"
        :dirty="pendingDeleteDirty"
        @cancel="$emit('cancel', props.modal)"
        @confirm="$emit('confirm-delete')"
      />

      <CloseVaultDialog
        v-else-if="props.modal === 'close-vault'"
        :language="language"
        :count="dirtyCount"
        @cancel="$emit('cancel', props.modal)"
        @discard="$emit('close-vault-now')"
        @save="$emit('save-close-vault')"
      />

      <CloseAllDialog
        v-else-if="props.modal === 'close-all'"
        :language="language"
        :count="dirtyCount"
        @cancel="$emit('cancel', props.modal)"
        @discard="$emit('close-all-now')"
        @save="$emit('save-close-all')"
      />

      <QuitDialog
        v-else-if="props.modal === 'quit'"
        :language="language"
        :count="dirtyCount"
        @cancel="$emit('cancel', props.modal)"
        @discard="$emit('discard-quit')"
        @save="$emit('save-quit')"
      />

      <ResetSettingsDialog
        v-else-if="props.modal === 'reset-settings'"
        :language="language"
        @cancel="$emit('cancel', props.modal)"
        @reset="$emit('reset-settings')"
      />

      <UpdatesWelcomeDialog
        v-else-if="props.modal === 'updates-welcome'"
        :language="language"
        @decline="$emit('decline-updates')"
        @enable="$emit('enable-updates')"
      />

      <UpdateDialog
        v-else-if="props.modal === 'update-available'"
        :language="language"
        :status="updateStatus"
        :version="updateVersion"
        :notes="updateNotes"
        :size-label="updateSizeLabel"
        :download-label="updateDownloadLabel"
        :progress="updateProgress"
        @close="$emit('update-close')"
        @download="$emit('update-download')"
        @background="$emit('update-background')"
        @cancel="$emit('update-cancel')"
        @install="$emit('update-install')"
      />

      <RecoveryDialog
        v-else-if="props.modal === 'recovery'"
        :language="language"
        :count="recoveryCount"
        @restore="$emit('recovery-restore')"
        @discard="$emit('recovery-discard')"
      />

      <WhatsNewDialog
        v-else-if="props.modal === 'whats-new'"
        :language="language"
        :version="whatsNewVersion"
        :notes="whatsNewNotes"
        @close="$emit('cancel', props.modal)"
      />

      <AboutDialog
        v-else-if="props.modal === 'about'"
        :language="language"
        :version="appVersion"
        @close="$emit('cancel', props.modal)"
        @open-link="$emit('about-open-link', $event)"
      />
    </div>
  </div>
</template>
