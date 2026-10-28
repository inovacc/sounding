import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";
import { fileURLToPath, URL } from "node:url";

// Tauri expects a fixed dev port and serves the built files itself.
export default defineConfig({
  plugins: [react(), tailwindcss()],
  base: "./",
  clearScreen: false,
  server: { port: 5173, strictPort: true },
  resolve: {
    alias: [
      {
        find: /^@understand-anything\/core/,
        replacement: fileURLToPath(new URL("./vendor/understand-anything/understand-anything-plugin/packages/core/src", import.meta.url)),
      },
    ],
  },
  build: {
    target: "es2022",
    rollupOptions: {
      input: {
        sounding: fileURLToPath(new URL("./index.html", import.meta.url)),
        "understand-anything": fileURLToPath(new URL("./understand-anything.html", import.meta.url)),
      },
    },
  },
});
