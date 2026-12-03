// @vitest-environment happy-dom
import { describe, expect, it } from "vitest";
import { mount } from "@vue/test-utils";
import RecoveryDialog from "./RecoveryDialog.vue";

describe("RecoveryDialog", () => {
  it("reports the note count and emits the chosen action", async () => {
    const wrapper = mount(RecoveryDialog, {
      props: { language: "en", count: 3 },
    });

    expect(wrapper.text()).toContain("3 notes");
    expect(wrapper.text()).toContain("Unsaved changes were found");

    await wrapper.findAll(".modal-actions button")[0].trigger("click");
    expect(wrapper.emitted("discard")).toHaveLength(1);

    await wrapper.findAll(".modal-actions button")[1].trigger("click");
    expect(wrapper.emitted("restore")).toHaveLength(1);
  });
});
