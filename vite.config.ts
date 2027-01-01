import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
// @ts-expect-error type error without @types/node package
import process from "node:process";
import react from "@vitejs/plugin-react";
import { defineConfig, Plugin } from "vite";
import { SITE } from "./src/site.ts";

const host = process.env.TAURI_DEV_HOST;
const here = (path: string) => fileURLToPath(new URL(path, import.meta.url));

/** What the page of the browser version has on top: what a search or a shared link shows of it, and its icon while the
 *  app is on its way. */
const page: Plugin = {
  name: "browser-page",
  transformIndexHtml: (html) =>
    html
      .replace(/ *<title>.*<\/title>\n/, readFileSync(here("src/web/head.html"), "utf8").replaceAll("%SITE%", SITE))
      .replace('<div id="root"></div>', '<div id="root"><div class="loading"><img src="./icon-192.png" alt="" /></div></div>'),
};

// https://vite.dev/config/
// The app's window on Windows, or with `--mode web` the browser version (`npm run build:web`).
export default defineConfig(({ mode }) => ({
  plugins: [react(), mode === "web" && page],

  // What the screens need from where the app runs.
  resolve: { alias: { "#platform": here(mode === "web" ? "src/web/platform.ts" : "src/desktop/platform.ts") } },
  define: { __APP_VERSION__: JSON.stringify(JSON.parse(readFileSync(here("package.json"), "utf8")).version) },
  // The browser version works in any folder of a site.
  ...(mode === "web" ? { base: "./", publicDir: here("src/web/public"), build: { outDir: "dist-web" } } : {}),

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
