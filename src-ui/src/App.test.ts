// @vitest-environment happy-dom
import { describe, expect, it } from "vitest";
import { mount } from "@vue/test-utils";
import App from "./App.vue";

/**
 * The workspace starts empty in a plain browser: there is no Tauri runtime, so
 * the mount path must fall through to the empty state instead of invoking the
 * backend. This is the safety net for splitting `App.vue` apart: every
 * extraction still has to render the shell.
 */
describe("App", () => {
  it("renders the shell without a vault and without a Tauri runtime", () => {
    localStorage.setItem("nodlith.language", "en");
    const wrapper = mount(App);

    expect(wrapper.text()).toContain("No vault open");
    expect(wrapper.text()).toContain("No note open");

    wrapper.unmount();
    localStorage.removeItem("nodlith.language");
  });
});
