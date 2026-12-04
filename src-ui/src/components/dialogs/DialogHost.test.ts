// @vitest-environment happy-dom
import { describe, expect, it } from "vitest";
import { mount } from "@vue/test-utils";
import DialogHost from "./DialogHost.vue";
import type { DialogName } from "./types";

const base = {
  modal: null as DialogName,
  language: "en" as const,
  folders: [],
  newNoteName: "",
  newNoteFolderText: "",
  newNoteError: "",
  newNoteResolution: { absolute: null, error: null },
  newFolderName: "",
  newFolderParentText: "",
  newFolderError: "",
  newFolderParentResolution: { absolute: null, error: null },
  renameIsDir: false,
  renameName: "",
  renameError: "",
  dirtyAny: false,
  pendingCloseTitle: "",
  pendingPurgeName: "",
  pendingPurgeRelative: "",
  trashCount: 0,
  pendingDeleteName: "",
  pendingDeleteIsDir: false,
  pendingDeleteRelative: "",
  pendingDeleteNoteCount: 0,
  pendingDeleteDirty: false,
  dirtyCount: 0,
  updateStatus: "idle" as const,
  updateVersion: "",
  updateNotes: "",
  updateSizeLabel: "",
  updateDownloadLabel: "",
  updateProgress: 0,
  recoveryCount: 0,
  whatsNewVersion: "",
  whatsNewNotes: "",
  appVersion: "0.4.0",
};

describe("DialogHost", () => {
  it("creates a note from the chosen folder", async () => {
    const wrapper = mount(DialogHost, {
      props: {
        ...base,
        modal: "new-note",
        newNoteName: "Ideas",
        newNoteFolderText: "journal",
        newNoteResolution: { absolute: "/vault/journal", error: null },
      },
    });

    expect(wrapper.text()).toContain("New note");
    expect(wrapper.text()).toContain("/vault/journal");

    const name = wrapper.findAll("input").at(-1)!;
    await name.setValue("Plan");
    expect(wrapper.emitted("update:newNoteName")?.[0]).toEqual(["Plan"]);

    await wrapper.find(".primary-button").trigger("click");
    expect(wrapper.emitted("create-note")).toHaveLength(1);

    await wrapper.findAll(".modal-actions button")[0].trigger("click");
    expect(wrapper.emitted("cancel")?.[0]).toEqual(["new-note"]);
  });

  it("saves or discards a dirty tab close", async () => {
    const wrapper = mount(DialogHost, {
      props: { ...base, modal: "unsaved", pendingCloseTitle: "Beta" },
    });

    expect(wrapper.text()).toContain("Beta");
    const buttons = wrapper.findAll(".modal-actions button");
    await buttons[1].trigger("click");
    await buttons[2].trigger("click");

    expect(wrapper.emitted("discard-close")).toHaveLength(1);
    expect(wrapper.emitted("save-close")).toHaveLength(1);
  });

  it("renames an entry and warns about unsaved buffers", async () => {
    const wrapper = mount(DialogHost, {
      props: {
        ...base,
        modal: "rename",
        renameName: "Alpha",
        dirtyAny: true,
      },
    });

    expect(wrapper.text()).toContain("will be saved before renaming");
    await wrapper.find("input").setValue("Gamma");
    expect(wrapper.emitted("update:renameName")?.[0]).toEqual(["Gamma"]);

    await wrapper.find(".primary-button").trigger("click");
    expect(wrapper.emitted("confirm-rename")).toHaveLength(1);
  });

  it("counts a folder's notes before deleting it", async () => {
    const wrapper = mount(DialogHost, {
      props: {
        ...base,
        modal: "delete",
        pendingDeleteName: "drafts",
        pendingDeleteIsDir: true,
        pendingDeleteNoteCount: 3,
        pendingDeleteDirty: true,
      },
    });

    expect(wrapper.text()).toContain("Move folder to trash");
    expect(wrapper.text()).toContain("3 notes");
    expect(wrapper.text()).toContain("Unsaved changes");

    await wrapper.find(".ghost-button.danger").trigger("click");
    expect(wrapper.emitted("confirm-delete")).toHaveLength(1);
  });
});
