import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "@fontsource/inter/400.css";
import "@fontsource/inter/600.css";
import "@fontsource/jetbrains-mono/400.css";
import "@fontsource/jetbrains-mono/700.css";
import "./tokens.css";
import "../vendor/understand-anything/understand-anything-plugin/packages/dashboard/src/index.css";
import App from "../vendor/understand-anything/understand-anything-plugin/packages/dashboard/src/App";

const root = document.getElementById("root");
if (!root) throw new Error("#root missing from understand-anything.html");
root.classList.add("window");
const params = new URLSearchParams(window.location.search);
root.dataset.theme = params.get("theme") === "light" ? "light" : "dark";
document.documentElement.dataset.theme = root.dataset.theme;

createRoot(root).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
