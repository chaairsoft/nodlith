<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref, watch } from "vue";
import { basicSetup } from "codemirror";
import { markdown } from "@codemirror/lang-markdown";
import { Compartment, EditorState, RangeSetBuilder } from "@codemirror/state";
import {
  Decoration,
  EditorView,
  ViewPlugin,
  type DecorationSet,
  type ViewUpdate,
} from "@codemirror/view";
import { oneDark } from "@codemirror/theme-one-dark";
import {
  insertLink as linkEdit,
  toggleInlineFormat,
  type FormatEdit,
} from "../../lib/format";
import type { ResolvedTheme } from "../../types";

const props = defineProps<{
  modelValue: string;
  theme: ResolvedTheme;
}>();

const emit = defineEmits<{ "update:modelValue": [value: string] }>();

const host = ref<HTMLElement | null>(null);
let view: EditorView | null = null;

const theme = new Compartment();

// Each line resolves its own base direction, so an English line inside an
// Arabic note (and the reverse) is laid out and aligned correctly.
const lineBaseDirection = Decoration.line({ attributes: { dir: "auto" } });
const strongCharacter = /\p{L}/u;

function lineDirections(editor: EditorView): DecorationSet {
  const builder = new RangeSetBuilder<Decoration>();
  for (const range of editor.visibleRanges) {
    let position = range.from;
    while (position <= range.to) {
      const line = editor.state.doc.lineAt(position);
      // Leave lines without letters (blank lines, separators) to inherit the
      // note direction, which keeps the caret on the expected side.
      if (strongCharacter.test(line.text)) {
        builder.add(line.from, line.from, lineBaseDirection);
      }
      if (line.to >= editor.state.doc.length) break;
      position = line.to + 1;
    }
  }
  return builder.finish();
}

const perLineDirection = ViewPlugin.fromClass(
  class {
    decorations: DecorationSet;

    constructor(editor: EditorView) {
      this.decorations = lineDirections(editor);
    }

    update(update: ViewUpdate) {
      if (update.docChanged || update.viewportChanged) {
        this.decorations = lineDirections(update.view);
      }
    }
  },
  { decorations: (plugin) => plugin.decorations },
);

function contentAttributes() {
  // Line directions come from the per-line `dir="auto"` decorations. The
  // content element itself inherits the shell direction, which gives blank
  // lines a sensible caret side.
  return EditorView.contentAttributes.of({
    spellcheck: "false",
  });
}

function themeExtensions(value: ResolvedTheme) {
  return value === "dark" ? oneDark : [];
}

onMounted(() => {
  if (!host.value) return;
  view = new EditorView({
    parent: host.value,
    state: EditorState.create({
      doc: props.modelValue,
      extensions: [
        basicSetup,
        markdown(),
        EditorView.lineWrapping,
        EditorView.perLineTextDirection.of(true),
        perLineDirection,
        contentAttributes(),
        theme.of(themeExtensions(props.theme)),
        EditorView.updateListener.of((update) => {
          if (update.docChanged) {
            emit("update:modelValue", update.state.doc.toString());
          }
        }),
      ],
    }),
  });
});

watch(
  () => props.modelValue,
  (value) => {
    if (view && value !== view.state.doc.toString()) {
      view.dispatch({
        changes: { from: 0, to: view.state.doc.length, insert: value },
      });
    }
  },
);

watch(
  () => props.theme,
  (value) => {
    view?.dispatch({ effects: theme.reconfigure(themeExtensions(value)) });
  },
);

function applyEdit(edit: FormatEdit) {
  if (!view) return;
  view.dispatch({
    changes: { from: edit.from, to: edit.to, insert: edit.text },
    selection: { anchor: edit.selectionStart, head: edit.selectionEnd },
  });
  view.focus();
}

/** Wrap the current selection, or remove the markers when already wrapped. */
function wrapSelection(prefix: string, suffix: string = prefix) {
  if (!view) return;
  const { from, to } = view.state.selection.main;
  applyEdit(
    toggleInlineFormat(view.state.doc.toString(), from, to, prefix, suffix),
  );
}

/** Turn the selection into a link and select the url placeholder. */
function insertLinkCommand() {
  if (!view) return;
  const { from, to } = view.state.selection.main;
  applyEdit(linkEdit(view.state.doc.toString(), from, to));
}

defineExpose({ wrapSelection, insertLink: insertLinkCommand });

onBeforeUnmount(() => {
  view?.destroy();
  view = null;
});
</script>

<template>
  <div ref="host" class="editor-host without-line-numbers"></div>
</template>

<style scoped>
.editor-host {
  height: 100%;
  overflow: hidden;
}

.editor-host.without-line-numbers :deep(.cm-gutters) {
  display: none;
}

.editor-host :deep(.cm-editor) {
  height: 100%;
  font-size: 15px;
}

.editor-host :deep(.cm-scroller) {
  font-family: inherit;
  line-height: 1.7;
}

.editor-host :deep(.cm-content) {
  padding-block: 12px;
  padding-inline: 24px;
  color: var(--text);
}

.editor-host :deep(.cm-line) {
  text-align: start;
}

.editor-host :deep(.cm-gutters) {
  border-inline-end: 1px solid var(--border);
  background: var(--surface);
  color: var(--text-muted);
}
</style>
