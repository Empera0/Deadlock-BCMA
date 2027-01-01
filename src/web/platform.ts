/** The app in a browser, where a worker does what the program around the window does on Windows
 *  (src/desktop/platform.ts has the same for it). */
import type { Update } from "../desktop/platform";
import { Lang, LANGUAGES } from "../languages";

export type { Update };

export const WEB: boolean = true;

export const SITE = location.origin + location.pathname;

// An iPhone or iPad zooms in on every field that is written in, unless the page says it doesn't get bigger on its own.
// Fingers can still zoom there, which they couldn't on Android: it isn't told.
if (/iPhone|iPad|Macintosh/.test(navigator.userAgent) && navigator.maxTouchPoints > 1)
  document.querySelector("meta[name=viewport]")?.setAttribute("content", "width=device-width, initial-scale=1, maximum-scale=1");

const worker = new Worker(new URL("./worker.ts", import.meta.url), { type: "module" });
const waiting = new Map<number, { ok: (answer: unknown) => void; fail: (why: string) => void }>();
let last = 0;

worker.onmessage = ({ data: [id, answer, why] }: MessageEvent<[number, string | null, string]>) => {
  const asked = waiting.get(id);
  waiting.delete(id);
  if (answer === null) asked?.fail(why);
  else asked?.ok(JSON.parse(answer));
};
// It could not even start: an old browser, or a page that came down in part.
worker.onerror = () => {
  for (const { fail } of waiting.values()) fail("Download failed: the app didn't load.");
  waiting.clear();
};

export function command<T>(name: string, args?: Record<string, unknown>): Promise<T> {
  // Someone who saves builds wants to find them again: the browser is asked not to clear them on its own.
  if (name === "save_build") navigator.storage?.persist?.().catch(() => {});
  return new Promise<T>((ok, fail) => {
    waiting.set(++last, { ok: ok as (answer: unknown) => void, fail });
    worker.postMessage([last, name, JSON.stringify(args ?? null)]);
  });
}

export const appVersion = async () => __APP_VERSION__;

/** The first language of the browser the app has, until one is picked in the settings. */
export async function pickedLanguage(used: Lang | null): Promise<Lang | null> {
  if (used) return null;
  return navigator.languages.map((l) => l.toLowerCase().split("-")[0]).find((l): l is Lang => l in LANGUAGES) ?? null;
}

/** Hands a backup file to the browser as a download and says its name. */
export async function saveBackup(settings: Record<string, string>, includeMatches: boolean): Promise<string> {
  const { name, content } = await command<{ name: string; content: string }>("backup", { settings, includeMatches });
  const link = document.createElement("a");
  link.href = URL.createObjectURL(new Blob([content], { type: "application/json" }));
  link.download = name;
  link.click();
  setTimeout(() => URL.revokeObjectURL(link.href), 60_000);
  return name;
}

/** A page is as new as its last reload. */
export const findUpdate = async (): Promise<Update | null> => null;
