// @vitest-environment happy-dom
import { describe, expect, it } from "vitest";
import { mount } from "@vue/test-utils";
import WhatsNewDialog from "./WhatsNewDialog.vue";

describe("WhatsNewDialog", () => {
  it("renders the normalized notes and closes", async () => {
    const wrapper = mount(WhatsNewDialog, {
      props: {
        language: "en",
        version: "0.4.0",
        notes: "### Added\n\n- A `fast` build.\n- **Readable** notes.",
      },
    });

    expect(wrapper.text()).toContain("What's new in Nodlith 0.4.0");
    expect(wrapper.text()).toContain("• A fast build.");
    expect(wrapper.text()).toContain("• Readable notes.");
    expect(wrapper.text()).not.toContain("`");

    await wrapper.find(".primary-button").trigger("click");
    expect(wrapper.emitted("close")).toHaveLength(1);
  });
});
