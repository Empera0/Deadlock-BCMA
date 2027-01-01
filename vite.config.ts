import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
// @ts-expect-error type error without @types/node package
import process from "node:process";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

const host = process.env.TAURI_DEV_HOST;
const here = (path: string) => fileURLToPath(new URL(path, import.meta.url));

// https://vite.dev/config/
// The app's window on Windows, or with `--mode web` the browser version (`npm run build:web`).
export default defineConfig(({ mode }) => ({
  plugins: [react()],

  // What the screens need from where the app runs.
  resolve: { alias: { "#platform": here(mode === "web" ? "src/web/platform.ts" : "src/desktop/platform.ts") } },
  define: { __APP_VERSION__: JSON.stringify(JSON.parse(readFileSync(here("package.json"), "utf8")).version) },
  // The browser version works in any folder of a site.
  ...(mode === "web" ? { base: "./", build: { outDir: "dist-web" } } : {}),

  // Vite options tailored for Tauri development and only applied in `tauri dev` or `tauri build`
  //
  // 1. prevent Vite from obscuring rust errors
  clearScreen: false,
  // 2. tauri expects a fixed port, fail if that port is not available
  server: {
    port: 1420,
    strictPort: true,
    host: host || false,
    hmr: host
      ? {
          protocol: "ws",
          host,
          port: 1421,
        }
      : undefined,
    watch: {
      // 3. tell Vite to ignore watching `src-tauri`
      ignored: ["**/src-tauri/**"],
    },
  },
}));
