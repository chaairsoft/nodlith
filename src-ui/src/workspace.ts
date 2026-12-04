import { reactive, ref } from "vue";
import type { NoteMeta, UnresolvedLink, VaultSummary, ViewMode } from "./types";

export interface BufferState {
  content: string;
  saved: string;
  modifiedMillis: number | null;
  truncated: boolean;
  readOnly: boolean;
  mode: ViewMode;
}

/**
 * The shared workspace. It holds state only: no Tauri calls, timers, or
 * navigation. The composables that operate on notes, tabs, and the explorer
 * receive this object, which gives them one explicit dependency instead of a
 * module singleton.
 */
export function createWorkspace() {
  const vault = ref<VaultSummary | null>(null);
  const notes = ref<NoteMeta[]>([]);
  const expanded = ref<Set<string>>(new Set());
  const active = ref<NoteMeta | null>(null);
  const tabs = ref<NoteMeta[]>([]);
  const mode = ref<ViewMode>("edit");
  const content = ref("");
  const savedContent = ref("");
  const modifiedMillis = ref<number | null>(null);
  const truncated = ref(false);
  const readOnly = ref(false);
  const backlinks = ref<NoteMeta[]>([]);
  const unresolved = ref<UnresolvedLink[]>([]);
  const conflict = ref(false);
  const canUndo = ref(false);
  const canRedo = ref(false);
  const buffers = reactive<Record<string, BufferState>>({});
  const noteModes = reactive<Record<string, ViewMode>>({});

  return {
    vault,
    notes,
    expanded,
    active,
    tabs,
    mode,
    content,
    savedContent,
    modifiedMillis,
    truncated,
    readOnly,
    backlinks,
    unresolved,
    conflict,
    canUndo,
    canRedo,
    buffers,
    noteModes,
  };
}

export type Workspace = ReturnType<typeof createWorkspace>;
