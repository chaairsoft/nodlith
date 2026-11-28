import { createApp } from "vue";
import "./styles/base.css";
import "./styles/shell.css";
import "./styles/note.css";
import "./styles/views.css";
import "./styles/controls.css";
import "./styles/statusbar.css";
import "./styles/overlays.css";
import App from "./App.vue";

const startedAt = performance.now();
const splash = document.getElementById("splash");
let dismissed = false;

createApp(App).mount("#app");

// Keep the splash visible long enough to feel intentional, then fade it out.
// The timer is a fallback for environments that throttle animation frames.
function dismissSplash() {
  if (dismissed || !splash) return;
  dismissed = true;
  const minimumVisibleMillis = 650;
  const remaining = Math.max(0, minimumVisibleMillis - (performance.now() - startedAt));
  window.setTimeout(() => {
    splash.classList.add("is-hidden");
    window.setTimeout(() => splash.remove(), 400);
  }, remaining);
}

requestAnimationFrame(() => requestAnimationFrame(dismissSplash));
window.setTimeout(dismissSplash, 1000);
