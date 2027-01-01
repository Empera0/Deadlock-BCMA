/** The app on Windows, where the program around the window does the work. The browser version has the same in
 *  src/web/platform.ts; vite.config.ts picks one. */
import { getVersion } from "@tauri-apps/api/app";
import { invoke } from "@tauri-apps/api/core";
import { relaunch } from "@tauri-apps/plugin-process";
import { check } from "@tauri-apps/plugin-updater";
import { byWindows, Lang, LANGUAGES } from "../languages";

/** Whether this is the browser version: it can't see the game or Steam on the computer. */
export const WEB: boolean = false;

/** Where the browser version is: links to a build lead there. */
export const SITE = "https://empera0.github.io/Deadlock-BCMA/";

/** What only the Windows app does; everything else is shared with the browser version and goes by one door. */
const OWN = new Set(["console_match", "match_teams", "find_local_matches", "share_cached_salts"]);

/** Runs a command of the app's backend. */
export function command<T>(name: string, args?: Record<string, unknown>): Promise<T> {
  return OWN.has(name) ? invoke<T>(name, args) : invoke<T>("call", { command: name, args: args ?? null });
}

export const appVersion = getVersion;

/** The language picked in the setup since the last start, when there is one. The setup is told the one in use, to start
 *  from next time. */
export async function pickedLanguage(used: Lang | null): Promise<Lang | null> {
  return byWindows(await invoke<number | null>("setup_language", { current: LANGUAGES[used ?? "en"].windows })) ?? null;
}

/** Writes a backup file and says where it is. */
export function saveBackup(settings: Record<string, string>, includeMatches: boolean): Promise<string> {
  return invoke<string>("export_backup", { settings, includeMatches });
}

/** A newer version of the app. */
export interface Update {
  version: string;
  body?: string;
  /** Gets it; `progress` hears how much of it is there, and the whole size (0 when it isn't known). */
  download(progress: (done: number, total: number) => void): Promise<void>;
  /** Installs it and starts the app again. */
  install(): Promise<void>;
}

export async function findUpdate(): Promise<Update | null> {
  const found = await check();
  if (!found) return null;
  return {
    version: found.version,
    body: found.body,
    async download(progress) {
      let [done, total] = [0, 0];
      await found.download((event) => {
        if (event.event === "Started") total = event.data.contentLength ?? 0;
        if (event.event === "Progress") progress((done += event.data.chunkLength), total);
      });
    },
    async install() {
      await found.install();
      await relaunch();
    },
  };
}
