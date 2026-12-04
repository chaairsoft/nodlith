import { computed, nextTick, ref, watch, type Ref } from "vue";
import { openUrl } from "@tauri-apps/plugin-opener";
import { api } from "../api";
import {
  imageMimeType,
  resolveMediaRelative,
  resolvePreviewLink,
} from "../lib/links";
import { renderMarkdown } from "../lib/markdown";
import type { MessageKey } from "../lib/i18n";
import type {
  AppView,
  NoteContent,
  NoteMeta,
  ToastTone,
  ViewMode,
} from "../types";
import type { Workspace } from "../workspace";

export interface EditorDeps {
  workspace: Workspace;
  lastMode: Ref<ViewMode>;
  view: Ref<AppView>;
  previewBody: Ref<HTMLElement | null>;
  isTauri: () => boolean;
  notify: (message: string, tone: ToastTone) => void;
  t: (key: MessageKey) => string;
  tFormat: (key: MessageKey, values: Record<string, string | number>) => string;
  errorMessage: (error: unknown) => string;
  absoluteVaultPath: (relative: string) => string;
  save: (force?: boolean) => Promise<boolean>;
}

/**
 * Opening, editing, saving, and closing notes, plus everything the preview
 * reads from the note: rendered Markdown, media object URLs, link clicks, and
 * external-change recovery.
 */
export function useEditor(deps: EditorDeps) {
  const {
    buffers,
    noteModes,
    active,
    content,
    savedContent,
    modifiedMillis,
    truncated,
    readOnly,
    mode,
    tabs,
    backlinks,
    unresolved,
    conflict,
    notes,
  } = deps.workspace;

  const html = computed(() => renderMarkdown(content.value));
  const previewBody = deps.previewBody;
  const mediaUrls = new Map<string, string>();
  let mediaGeneration = 0;
  let mediaNotePath: string | null = null;

  const externalConflicts = ref<Set<string>>(new Set());
  const missingTabs = ref<Set<string>>(new Set());
  const autosaveBlocked = new Set<string>();

  function markTab(set: Set<string>, path: string, present: boolean): Set<string> {
    if (present === set.has(path)) return set;
    const next = new Set(set);
    if (present) next.add(path);
    else next.delete(path);
    return next;
  }

  async function openNote(note: NoteMeta) {
    try {
      let buffer = buffers[note.path];
      if (!buffer) {
        const loaded: NoteContent = await api.readNote(note.path);
        buffer = {
          content: loaded.content,
          saved: loaded.content,
          modifiedMillis: loaded.modifiedMillis,
          truncated: loaded.truncated,
          readOnly: loaded.readOnly,
          mode: loaded.readOnly
            ? "preview"
            : (noteModes[note.path] ?? deps.lastMode.value),
        };
        buffers[note.path] = buffer;
      }
      active.value = note;
      content.value = buffer.content;
      savedContent.value = buffer.saved;
      modifiedMillis.value = buffer.modifiedMillis;
      truncated.value = buffer.truncated;
      readOnly.value = buffer.readOnly;
      mode.value = buffer.readOnly ? "preview" : buffer.mode;
      conflict.value = false;
      deps.view.value = "notes";
      if (!tabs.value.some((tab) => tab.path === note.path)) {
        tabs.value.push(note);
      }
      backlinks.value = await api.backlinks(note.path);
      unresolved.value = await api.unresolvedLinks(note.path);
    } catch (error) {
      deps.notify(deps.errorMessage(error), "error");
    }
  }

  function releaseMediaUrls() {
    for (const url of mediaUrls.values()) URL.revokeObjectURL(url);
    mediaUrls.clear();
  }

  /**
   * Turn vault-relative `<img src>` values into object URLs by reading the bytes
   * through the Rust command. Markdown is untrusted note content, so the backend
   * resolves every path inside the open vault and the renderer only rewrites
   * sources that stayed relative.
   */
  async function hydratePreviewMedia() {
    if (!deps.isTauri()) return;
    const note = active.value;
    const body = previewBody.value;
    if (!note || !body) return;
    if (mode.value === "edit" && !readOnly.value) return;

    if (mediaNotePath !== note.path) {
      mediaNotePath = note.path;
      releaseMediaUrls();
    }

    const generation = ++mediaGeneration;
    for (const image of body.querySelectorAll<HTMLImageElement>("img")) {
      const relative = resolveMediaRelative(
        note.relative,
        image.getAttribute("src") ?? "",
      );
      if (!relative) continue;

      const absolute = deps.absoluteVaultPath(relative);
      const cached = mediaUrls.get(absolute);
      if (cached) {
        image.src = cached;
        continue;
      }

      try {
        const bytes = await api.readMedia(absolute);
        if (generation !== mediaGeneration || !image.isConnected) return;
        const url = URL.createObjectURL(
          new Blob([bytes], { type: imageMimeType(relative) }),
        );
        mediaUrls.set(absolute, url);
        image.src = url;
      } catch {
        if (generation !== mediaGeneration) return;
        image.classList.add("media-missing");
        image.title = deps.t("imageMissing");
      }
    }
  }

  watch(
    [html, mode, () => active.value?.path],
    () => {
      if (!active.value) {
        mediaNotePath = null;
        releaseMediaUrls();
        return;
      }
      void hydratePreviewMedia();
    },
    { flush: "post" },
  );

  watch(content, (value) => {
    if (active.value && buffers[active.value.path]) {
      buffers[active.value.path].content = value;
    }
  });

  async function openExternalLink(href: string) {
    if (deps.isTauri()) {
      try {
        await openUrl(href);
      } catch {
        deps.notify(deps.t("linkOpenFailed"), "error");
      }
      return;
    }
    window.open(href, "_blank", "noopener,noreferrer");
  }

  function scrollToHeading(heading: string) {
    const body = previewBody.value;
    const wanted = heading.trim().toLowerCase();
    if (!body || !wanted) return;
    const headings = body.querySelectorAll<HTMLElement>("h1, h2, h3, h4, h5, h6");
    for (const element of headings) {
      if ((element.textContent ?? "").trim().toLowerCase() === wanted) {
        element.scrollIntoView({ block: "start", behavior: "smooth" });
        return;
      }
    }
  }

  async function openNoteAt(note: NoteMeta, heading: string) {
    await openNote(note);
    if (heading) {
      await nextTick();
      scrollToHeading(heading);
    }
  }

  /**
   * Resolve clicks on rendered Markdown: wiki links, links to other notes, and
   * external URLs. The preview is untrusted note content, so every click is
   * intercepted and only known link kinds are followed.
   */
  async function onPreviewClick(event: MouseEvent) {
    const anchor = (event.target as Element | null)?.closest("a");
    if (!anchor) return;

    const wiki = anchor.getAttribute("data-wikilink");
    const href = anchor.getAttribute("href") ?? "";
    if (!wiki && !href) return;
    event.preventDefault();
    event.stopPropagation();

    const action = resolvePreviewLink(
      href,
      wiki,
      active.value?.relative ?? "",
      notes.value,
    );

    switch (action.kind) {
      case "blocked":
        deps.notify(deps.t("linkBlocked"), "warning");
        return;
      case "external":
        await openExternalLink(action.href);
        return;
      case "heading":
        scrollToHeading(action.heading);
        return;
      case "unresolved":
        deps.notify(
          deps.tFormat("linkUnresolved", { target: action.target }),
          "warning",
        );
        return;
      case "note":
        if (action.ambiguous) {
          deps.notify(
            deps.tFormat("linkAmbiguous", { target: action.note.title }),
            "info",
          );
        }
        await openNoteAt(action.note, action.heading);
        return;
    }
  }

  function toggleMode() {
    if (!active.value || readOnly.value) return;
    const next = mode.value === "edit" ? "preview" : "edit";
    mode.value = next;
    deps.lastMode.value = next;
    noteModes[active.value.path] = next;
    const buffer = buffers[active.value.path];
    if (buffer) buffer.mode = next;
  }

  async function reloadTabFromDisk(tab: NoteMeta) {
    const buffer = buffers[tab.path];
    if (!buffer) return;
    try {
      const loaded = await api.readNote(tab.path);
      buffer.content = loaded.content;
      buffer.saved = loaded.content;
      buffer.modifiedMillis = loaded.modifiedMillis;
      buffer.truncated = loaded.truncated;
      buffer.readOnly = loaded.readOnly;
      if (active.value?.path === tab.path) {
        content.value = loaded.content;
        savedContent.value = loaded.content;
        modifiedMillis.value = loaded.modifiedMillis;
        truncated.value = loaded.truncated;
        readOnly.value = loaded.readOnly;
        if (loaded.readOnly) mode.value = "preview";
      }
    } catch {
      // The file may have vanished between the event and the read.
    }
  }

  const activeExternal = computed<"conflict" | "missing" | null>(() => {
    const note = active.value;
    if (!note) return null;
    if (missingTabs.value.has(note.path)) return "missing";
    if (externalConflicts.value.has(note.path)) return "conflict";
    return null;
  });

  function reloadActiveFromDisk() {
    const note = active.value;
    if (!note) return;
    externalConflicts.value = markTab(externalConflicts.value, note.path, false);
    autosaveBlocked.delete(note.path);
    void reloadTabFromDisk(note);
  }

  async function keepMyVersion() {
    const note = active.value;
    if (!note) return;
    const saved = await deps.save(true);
    if (saved) {
      externalConflicts.value = markTab(externalConflicts.value, note.path, false);
      autosaveBlocked.delete(note.path);
    }
  }

  function keepEditingMissing() {
    const note = active.value;
    if (!note) return;
    missingTabs.value = markTab(missingTabs.value, note.path, false);
  }

  return {
    html,
    previewBody,
    externalConflicts,
    missingTabs,
    autosaveBlocked,
    activeExternal,
    openNote,
    openNoteAt,
    openExternalLink,
    scrollToHeading,
    onPreviewClick,
    toggleMode,
    reloadTabFromDisk,
    reloadActiveFromDisk,
    keepMyVersion,
    keepEditingMissing,
    releaseMediaUrls,
  };
}
