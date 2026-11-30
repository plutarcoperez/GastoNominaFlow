import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import { fileURLToPath, URL } from "node:url";

// https://vitejs.dev/config/
export default defineConfig(async () => ({
  plugins: [react()],

  resolve: {
    alias: {
      "@": fileURLToPath(new URL("./src", import.meta.url)),
    },
  },

  // Tauri expects a fixed port and does not want Vite to clear the screen.
  clearScreen: false,
  server: {
    // 1422 para convivir con GastoFlow (1420) sin conflictos de puerto.
    port: 1422,
    strictPort: true,
    watch: {
      // Ignore the Rust backend while the frontend dev server is running.
      ignored: ["**/src-tauri/**"],
    },
  },

  // Produce a build that Tauri can consume.
  build: {
    target: "es2021",
    minify: "esbuild",
    sourcemap: false,
  },
}));
