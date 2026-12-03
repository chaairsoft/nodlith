// @vitest-environment happy-dom
import { describe, expect, it } from "vitest";
import { mount } from "@vue/test-utils";
import AboutDialog from "./AboutDialog.vue";

describe("AboutDialog", () => {
  it("shows the version, privacy note, and working links", async () => {
    const wrapper = mount(AboutDialog, {
      props: { language: "en", version: "0.4.0" },
    });

    expect(wrapper.text()).toContain("Version 0.4.0");
    expect(wrapper.text()).toContain("No accounts, no telemetry");

    await wrapper.findAll(".link-button")[0].trigger("click");
    expect(wrapper.emitted("open-link")?.[0]).toEqual([
      "https://github.com/chaairsoft/nodlith",
    ]);

    await wrapper.find(".primary-button").trigger("click");
    expect(wrapper.emitted("close")).toHaveLength(1);
  });
});
