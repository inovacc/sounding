import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";
import { fileURLToPath, URL } from "node:url";

// Tauri expects a fixed dev port and serves the built files itself.
export default defineConfig({
  plugins: [react(), tailwindcss()],
  base: "./",
  clearScreen: false,
  // release-notes/ lives beside ui/; whatsNew.tsx bundles it.
  server: { port: 5173, strictPort: true, fs: { allow: [".."] } },
  resolve: {
    preserveSymlinks: true,
    dedupe: ["react", "react-dom"],
    alias: [
      {
        find: /^panel$/,
        replacement: fileURLToPath(new URL("./node_modules/panel/src/index.ts", import.meta.url)),
      },
      {
        find: /^@understand-anything\/core/,
        replacement: fileURLToPath(new URL("./vendor/understand-anything/understand-anything-plugin/packages/core/src", import.meta.url)),
      },
    ],
  },
  // Lumi Core is linked into node_modules from the shared spec tree. Keep it as a source module so
  // Vite does not serve a stale optimized export surface after the shared package changes.
  optimizeDeps: { exclude: ["panel"], include: ["panel > prismjs"] },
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
