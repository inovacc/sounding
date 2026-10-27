import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
// Fonts are bundled so the app renders identically offline.
import "@fontsource/inter/400.css";
import "@fontsource/inter/600.css";
import "@fontsource/jetbrains-mono/400.css";
import "@fontsource/jetbrains-mono/700.css";
import "./tokens.css";
import "./app.css";
import { App } from "./App";

// Native behaviour: the browser's context menu appears only where text is edited, and images and
// links are not dragged out of the window.
const editable = (t: EventTarget | null) => t instanceof HTMLElement && t.closest("input, textarea, [contenteditable='true']") !== null;
document.addEventListener("contextmenu", (e) => {
  if (!editable(e.target)) e.preventDefault();
});
document.addEventListener("dragstart", (e) => {
  if (!editable(e.target)) e.preventDefault();
});

const root = document.getElementById("root");
if (!root) throw new Error("#root missing from index.html");
createRoot(root).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
