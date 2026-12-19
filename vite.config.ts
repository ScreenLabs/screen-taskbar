import { defineConfig } from "vitest/config";
import { resolve } from "node:path";

export default defineConfig(() => ({
  clearScreen: false,
  test: {
    environment: "happy-dom",
  },
  server: {
    port: 1420,
    strictPort: true,
    watch: {
      ignored: ["**/src-tauri/**"],
    },
  },
  build: {
    rollupOptions: {
      input: {
        main: resolve(__dirname, "index.html"),
        panel: resolve(__dirname, "panel.html"),
      },
    },
  },
}));
