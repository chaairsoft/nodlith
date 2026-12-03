// @vitest-environment happy-dom
import { describe, expect, it } from "vitest";
import { mount } from "@vue/test-utils";
import UpdateDialog from "./UpdateDialog.vue";

const base = {
  language: "en" as const,
  version: "0.4.0",
  notes: "### Added\n\n- A `faster` build.",
  sizeLabel: "8.1 MB",
  downloadLabel: "Downloading… 2.0 MB of 8.1 MB · 24%",
  progress: 24,
};

describe("UpdateDialog", () => {
  it("offers the download with package size", async () => {
    const wrapper = mount(UpdateDialog, {
      props: { ...base, status: "available" },
    });

    expect(wrapper.text()).toContain("Version 0.4.0 is available");
    expect(wrapper.text()).toContain("• A faster build.");
    expect(wrapper.text()).toContain("Download size: 8.1 MB");

    await wrapper.find(".primary-button").trigger("click");
    expect(wrapper.emitted("download")).toHaveLength(1);
  });

  it("shows progress and both background actions", async () => {
    const wrapper = mount(UpdateDialog, {
      props: { ...base, status: "downloading" },
    });

    expect(wrapper.text()).toContain("Downloading… 2.0 MB of 8.1 MB · 24%");
    const buttons = wrapper.findAll(".modal-actions button");
    await buttons[0].trigger("click");
    await buttons[1].trigger("click");
    expect(wrapper.emitted("background")).toHaveLength(1);
    expect(wrapper.emitted("cancel")).toHaveLength(1);
  });

  it("installs a ready package", async () => {
    const wrapper = mount(UpdateDialog, {
      props: { ...base, status: "ready" },
    });

    expect(wrapper.text()).toContain("Update ready to install");
    await wrapper.find(".primary-button").trigger("click");
    expect(wrapper.emitted("install")).toHaveLength(1);
  });
});
