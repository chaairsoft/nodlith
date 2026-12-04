// @vitest-environment happy-dom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { flushPromises, mount, type VueWrapper } from "@vue/test-utils";
import { nextTick } from "vue";
import App from "./App.vue";

const mocks = vi.hoisted(() => {
  const alpha = {
    path: "/vault/alpha.md",
    relative: "alpha.md",
    title: "Alpha",
    bytes: 5,
    tags: [],
  };
  const beta = {
    path: "/vault/beta.md",
    relative: "beta.md",
    title: "Beta",
    bytes: 5,
    tags: [],
  };
  const gamma = {
    path: "/other/gamma.md",
    relative: "gamma.md",
    title: "Gamma",
    bytes: 5,
    tags: [],
  };

  const state = {
    alpha,
    beta,
    gamma,
    dialogResult: null as string | null,
    notes: {} as Record<string, { title: string; content: string }>,
    vaultA: {
      root: "/vault",
      name: "Vault A",
      noteCount: 2,
      warnings: [] as string[],
      notes: [alpha, beta],
      folders: [] as string[],
    },
    vaultB: {
      root: "/other",
      name: "Vault B",
      noteCount: 1,
      warnings: [] as string[],
      notes: [gamma],
      folders: [] as string[],
    },
    listen: vi.fn(async () => () => {}),
    openDialog: vi.fn(async () => state.dialogResult),
    saveDialog: vi.fn(async () => null as string | null),
    openUrl: vi.fn(async () => {}),
    getVersion: vi.fn(async () => "0.4.0"),
    relaunch: vi.fn(async () => {}),
    invoke: vi.fn(async () => {}),
    getCurrentWindow: vi.fn(() => ({
      onCloseRequested: vi.fn(async () => () => {}),
      minimize: vi.fn(async () => {}),
      toggleMaximize: vi.fn(async () => {}),
    })),
    api: {
      platform: vi.fn(async () => "linux"),
      defaultVault: vi.fn(async () => "/vault"),
      openVault: vi.fn(async (path: string) =>
        path === state.vaultB.root ? state.vaultB : state.vaultA,
      ),
      closeVault: vi.fn(async () => {}),
      readNote: vi.fn(async (path: string) => {
        const note = state.notes[path];
        return {
          path,
          title: note?.title ?? path,
          content: note?.content ?? "",
          bytes: (note?.content ?? "").length,
          lines: 1,
          truncated: false,
          readOnly: false,
          modifiedMillis: 100,
          tags: [],
        };
      }),
      saveNote: vi.fn(
        async (path: string, content: string, _expected: number | null) => ({
          path,
          bytes: content.length,
          modifiedMillis: 200,
        }),
      ),
      createNote: vi.fn(async () => ({ path: "", bytes: 0, modifiedMillis: null })),
      trashNote: vi.fn(async () => ({})),
      createFolder: vi.fn(async () => ""),
      moveEntry: vi.fn(async () => ""),
      renameEntry: vi.fn(async () => ""),
      undoLast: vi.fn(async () => null),
      redoLast: vi.fn(async () => null),
      historyState: vi.fn(async () => ({ canUndo: false, canRedo: false })),
      trashFolder: vi.fn(async () => ({})),
      listTrash: vi.fn(async () => []),
      restoreTrash: vi.fn(async () => ""),
      purgeTrash: vi.fn(async () => {}),
      emptyTrash: vi.fn(async () => 0),
      readMedia: vi.fn(async () => new ArrayBuffer(0)),
      openLocation: vi.fn(async () => {}),
      search: vi.fn(async () => []),
      tags: vi.fn(async () => []),
      graph: vi.fn(async () => ({ nodes: [], edges: [] })),
      backlinks: vi.fn(async () => []),
      unresolvedLinks: vi.fn(async () => []),
      diagnostics: vi.fn(async () => "Version: 0.4.0"),
      readSettings: vi.fn(async () => null),
      writeSettings: vi.fn(async () => {}),
      resetSettings: vi.fn(async () => ({})),
      updaterReady: vi.fn(async () => false),
      checkUpdate: vi.fn(async () => ({ status: "current" })),
      exportVault: vi.fn(async () => ({ files: 0, bytes: 0 })),
      importVault: vi.fn(async () => ({ files: 0, bytes: 0, destination: "" })),
      readSession: vi.fn(async () => null),
      readRecovery: vi.fn(async () => null),
      writeRecovery: vi.fn(async () => {}),
      clearRecovery: vi.fn(async () => {}),
      writeSession: vi.fn(async () => {}),
      downloadUpdate: vi.fn(async () => ({ version: "" })),
      installDownloaded: vi.fn(async () => {}),
      cancelUpdate: vi.fn(async () => {}),
    },
  };
  state.notes["/vault/alpha.md"] = { title: "Alpha", content: "# Alpha" };
  state.notes["/vault/beta.md"] = { title: "Beta", content: "# Beta" };
  state.notes["/other/gamma.md"] = { title: "Gamma", content: "# Gamma" };
  return state;
});

vi.mock("./api", () => ({ api: mocks.api }));
vi.mock("@tauri-apps/api/event", () => ({ listen: mocks.listen }));
vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: mocks.getCurrentWindow,
}));
vi.mock("@tauri-apps/api/app", () => ({ getVersion: mocks.getVersion }));
vi.mock("@tauri-apps/api/core", () => ({
  invoke: mocks.invoke,
  Channel: class Channel {},
}));
vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: mocks.openDialog,
  save: mocks.saveDialog,
}));
vi.mock("@tauri-apps/plugin-opener", () => ({ openUrl: mocks.openUrl }));
vi.mock("@tauri-apps/plugin-process", () => ({ relaunch: mocks.relaunch }));

interface AppState {
  workspace: {
    vault: { value: unknown };
    notes: { value: unknown[] };
    tabs: { value: unknown[] };
    active: { value: { path: string; title: string } | null };
    buffers: Record<string, { content: string; saved: string }>;
  };
  pickVault: () => Promise<void>;
}

function setupState(wrapper: VueWrapper): AppState {
  return (wrapper.vm as unknown as { $: { setupState: AppState } }).$.setupState;
}

function makeDirty(wrapper: VueWrapper, path: string, content: string) {
  const workspace = setupState(wrapper).workspace;
  workspace.buffers[path].content = content;
}

async function settle() {
  await flushPromises();
  await nextTick();
  await flushPromises();
}

async function mountApp(): Promise<VueWrapper> {
  const wrapper = mount(App, { attachTo: document.body });
  await settle();
  return wrapper;
}

function buttonWithText(wrapper: VueWrapper, selector: string, text: string) {
  return wrapper
    .findAll(selector)
    .find((button) => button.text().includes(text));
}

describe("App note lifecycle", () => {
  beforeEach(() => {
    localStorage.clear();
    localStorage.setItem("nodlith.language", "en");
    mocks.dialogResult = null;
    Object.defineProperty(window, "__TAURI_INTERNALS__", {
      configurable: true,
      value: {},
    });
    vi.clearAllMocks();
    mocks.api.openVault.mockImplementation(async (path: string) =>
      path === mocks.vaultB.root ? mocks.vaultB : mocks.vaultA,
    );
    mocks.api.readSession.mockResolvedValue(null);
    mocks.api.readSettings.mockResolvedValue(null);
    mocks.api.readRecovery.mockResolvedValue(null);
    mocks.api.undoLast.mockResolvedValue(null);
    mocks.api.redoLast.mockResolvedValue(null);
    mocks.api.historyState.mockResolvedValue({
      canUndo: false,
      canRedo: false,
    });
    mocks.api.diagnostics.mockResolvedValue("Version: 0.4.0");
  });

  afterEach(() => {
    delete (window as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__;
    document.body.innerHTML = "";
  });

  it("opens a note from the explorer and keeps both tabs", async () => {
    const wrapper = await mountApp();

    expect(wrapper.find(".note-heading h1").text()).toBe("Alpha");

    const row = wrapper
      .findAll(".tree-row")
      .find((item) => item.attributes("data-tree-path") === "beta.md");
    expect(row).toBeDefined();
    await row!.trigger("click");
    await settle();

    expect(wrapper.find(".note-heading h1").text()).toBe("Beta");
    expect(mocks.api.readNote).toHaveBeenCalledWith("/vault/beta.md");
    expect(wrapper.findAll(".tab")).toHaveLength(2);

    wrapper.unmount();
  });

  it("undoes the last structure change outside the editor", async () => {
    const wrapper = await mountApp();
    (document.activeElement as HTMLElement | null)?.blur();

    window.dispatchEvent(
      new KeyboardEvent("keydown", { key: "z", ctrlKey: true }),
    );
    await settle();

    expect(mocks.api.undoLast).toHaveBeenCalledTimes(1);
    expect(wrapper.text()).toContain("Nothing to undo.");

    wrapper.unmount();
  });

  it("copies diagnostics from Settings", async () => {
    const writeText = vi.fn(async () => {});
    Object.defineProperty(navigator, "clipboard", {
      configurable: true,
      value: { writeText },
    });
    const wrapper = await mountApp();

    const settings = wrapper
      .findAll(".nav-row")
      .find((button) => button.text().includes("Settings"));
    await settings!.trigger("click");
    await settle();

    const copy = buttonWithText(
      wrapper,
      ".settings-actions button",
      "Copy diagnostics",
    );
    expect(copy).toBeDefined();
    await copy!.trigger("click");
    await settle();

    expect(mocks.api.diagnostics).toHaveBeenCalledTimes(1);
    expect(writeText).toHaveBeenCalledWith("Version: 0.4.0");
    expect(wrapper.text()).toContain("Diagnostics copied.");

    wrapper.unmount();
  });

  it("redoes the last undone structure change outside the editor", async () => {
    const wrapper = await mountApp();
    (document.activeElement as HTMLElement | null)?.blur();

    window.dispatchEvent(
      new KeyboardEvent("keydown", {
        key: "z",
        ctrlKey: true,
        shiftKey: true,
      }),
    );
    await settle();

    expect(mocks.api.redoLast).toHaveBeenCalledTimes(1);
    expect(wrapper.text()).toContain("Nothing to redo.");

    wrapper.unmount();
  });

  it("disables redo until an undone operation is available", async () => {
    const wrapper = await mountApp();
    const redoButton = () =>
      wrapper
        .findAll("button")
        .find((button) => button.attributes("title") === "Redo");

    expect(redoButton()!.attributes("disabled")).toBeDefined();

    mocks.api.historyState.mockResolvedValue({
      canUndo: true,
      canRedo: true,
    });
    await wrapper.find('button[title="Refresh vault"]').trigger("click");
    await settle();

    expect(redoButton()!.attributes("disabled")).toBeUndefined();
    await redoButton()!.trigger("click");
    await settle();

    expect(mocks.api.redoLast).toHaveBeenCalledTimes(1);
    expect(wrapper.text()).toContain("Nothing to redo.");

    wrapper.unmount();
  });

  it("saves the active note through the toolbar", async () => {
    const wrapper = await mountApp();

    const row = wrapper
      .findAll(".tree-row")
      .find((item) => item.attributes("data-tree-path") === "beta.md");
    await row!.trigger("click");
    await settle();

    makeDirty(wrapper, "/vault/beta.md", "# Beta changed");
    await settle();
    expect(wrapper.find(".note-header .badge").text()).toBe("Unsaved changes");

    const save = wrapper.find(".note-actions .primary-button");
    await save.trigger("click");
    await settle();

    expect(mocks.api.saveNote).toHaveBeenCalledWith(
      "/vault/beta.md",
      "# Beta changed",
      100,
      false,
    );
    expect(wrapper.find(".note-header .badge").text()).toBe("Saved");

    wrapper.unmount();
  });

  it("asks before closing a dirty note and saves it", async () => {
    const wrapper = await mountApp();

    const row = wrapper
      .findAll(".tree-row")
      .find((item) => item.attributes("data-tree-path") === "beta.md");
    await row!.trigger("click");
    await settle();

    makeDirty(wrapper, "/vault/beta.md", "# Beta edited");
    await settle();

    const close = wrapper.find(
      '.tab[data-tab-path="/vault/beta.md"] .tab-close',
    );
    await close.trigger("click");
    await settle();

    expect(wrapper.find(".modal").text()).toContain("Unsaved changes");
    expect(wrapper.find(".modal").text()).toContain("Beta");

    const save = buttonWithText(wrapper, ".modal-actions button", "Save");
    await save!.trigger("click");
    await settle();

    expect(mocks.api.saveNote).toHaveBeenCalledWith(
      "/vault/beta.md",
      "# Beta edited",
      100,
      false,
    );
    expect(wrapper.findAll(".tab")).toHaveLength(1);
    expect(wrapper.find(".note-heading h1").text()).toBe("Alpha");

    wrapper.unmount();
  });

  it("discards every tab through close all", async () => {
    const wrapper = await mountApp();

    const row = wrapper
      .findAll(".tree-row")
      .find((item) => item.attributes("data-tree-path") === "beta.md");
    await row!.trigger("click");
    await settle();

    makeDirty(wrapper, "/vault/beta.md", "# Beta dirty");
    await settle();

    await wrapper.find(".tab-close-all").trigger("click");
    await settle();

    expect(wrapper.find(".modal").text()).toContain("Close all tabs");
    expect(wrapper.find(".modal").text()).toContain("unsaved changes");

    const discard = buttonWithText(
      wrapper,
      ".modal-actions button",
      "Discard all",
    );
    await discard!.trigger("click");
    await settle();

    expect(mocks.api.clearRecovery).toHaveBeenCalled();
    expect(wrapper.findAll(".tab")).toHaveLength(0);
    expect(wrapper.find(".note-heading h1").exists()).toBe(false);
    expect(wrapper.text()).toContain("No note open");

    wrapper.unmount();
  });

  it("switches vaults and resets the open tabs", async () => {
    const wrapper = await mountApp();
    expect(wrapper.text()).toContain("Vault A");

    mocks.dialogResult = "/other";
    const openVault = wrapper.find('button[title="Open vault"]');
    await openVault.trigger("click");
    await settle();

    expect(mocks.api.writeSession).toHaveBeenCalled();
    expect(mocks.api.openVault).toHaveBeenCalledWith("/other");
    expect(wrapper.text()).toContain("Vault B");
    expect(wrapper.find(".note-heading h1").text()).toBe("Gamma");
    expect(wrapper.findAll(".tab")).toHaveLength(1);

    const workspace = setupState(wrapper).workspace;
    expect(workspace.tabs.value).toHaveLength(1);
    expect(Object.keys(workspace.buffers)).toEqual(["/other/gamma.md"]);

    wrapper.unmount();
  });
});
