import { svelte } from "@sveltejs/vite-plugin-svelte";
import { svelteTesting } from "@testing-library/svelte/vite";
import { defineConfig } from "vitest/config";

export default defineConfig({
  root: "ui",
  cacheDir: "../node_modules/.vite",
  plugins: [
    // Keep styles inside the component's script. As separate files, the dev
    // server sends the raw component instead if the style is requested first.
    svelte({ configFile: "../svelte.config.js", emitCss: false }),
    svelteTesting(),
  ],
  clearScreen: false,
  // Must match build.devUrl in src-tauri/tauri.conf.json.
  server: { port: 1420, strictPort: true },
  build: { outDir: "../dist", emptyOutDir: true },
  test: { environment: "jsdom", setupFiles: ["./src/test-setup.ts"] },
});
