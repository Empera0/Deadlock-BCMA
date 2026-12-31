import { TR } from "./locales/tr";
import { PART, withEnding } from "./turkish";

/** The languages the app is written in. English is the source: every text is written in English in the code and
 *  looked up in the other language's dictionary by that English text. */
export type Lang = "en" | "tr";

export const LANGUAGES: [Lang, string][] = [
  ["en", "English"],
  ["tr", "Türkçe"],
];

const KEY = "language";

function readLang(): Lang {
  try {
    return localStorage.getItem(KEY) === "tr" ? "tr" : "en";
  } catch {
    return "en";
  }
}

/** The language of this run of the app. Changing it starts the window again, so every screen and every sentence the
 *  engine writes follows it at once. */
export const LANG: Lang = readLang();

/** The locale numbers and dates are written in. */
export const LOCALE = LANG === "tr" ? "tr-TR" : "en-US";

const NAMES_KEY = "game-names";

/** The language hero, item and ability names are shown in, apart from the app's: as the English game names them, or
 *  as the game names them in Turkish. It starts as the app's language. */
export const NAMES: Lang = (() => {
  try {
    const v = localStorage.getItem(NAMES_KEY);
    return v === "tr" || v === "en" ? v : LANG;
  } catch {
    return LANG;
  }
})();

export function setNames(lang: Lang) {
  try {
    localStorage.setItem(NAMES_KEY, lang);
  } catch {
    /* Not kept: holds for this run only. */
  }
  window.location.reload();
}

export function setLang(lang: Lang) {
  try {
    localStorage.setItem(KEY, lang);
  } catch {
    /* Not kept: the language holds for this run only. */
  }
  window.location.reload();
}

/** A text in the app's language, with `{name}` filled from `vars`; a Turkish text may ask for an ending on a number,
 *  `{n'sinde}` (`turkish.ts`). A text missing from the dictionary stays in English; `npm run i18n` lists any such
 *  text. */
export function t(en: string, vars?: Record<string, string | number>): string {
  const text = LANG === "en" ? en : (TR[en] ?? en);
  if (!vars) return text;
  return text.replace(PART, (all, name: string, ending?: string) => {
    if (!(name in vars)) return all;
    return ending ? withEnding(String(vars[name]), ending) : String(vars[name]);
  });
}

/** A text with a count: the singular or the plural English text, looked up and filled with `n` and `vars`. */
export function tn(n: number, one: string, many: string, vars?: Record<string, string | number>): string {
  return t(n === 1 ? one : many, { n, ...vars });
}

/** A share as the language writes it: "45%" and "+45%" in English, "%45" and "+%45" in Turkish. */
export function percent(n: string | number): string {
  return LANG === "tr" ? String(n).replace(/^[−+±-]?/, "$&%") : `${n}%`;
}

/** The units the game's numbers come in, as Turkish writes them after the number. */
const UNITS: Record<string, string> = { s: " sn", m: " m", "/s": "/sn", "m/s": " m/sn", "HP/s": " sağlık/sn", x: "×", deg: "°" };

/** A number with its unit as the language writes it: "12%" and "2.3s" in English, "%12" and "2,3 sn" in Turkish. */
export function withUnit(n: string, unit: string): string {
  if (LANG !== "tr") return n + unit;
  const plain = unit.trim();
  if (plain.startsWith("%")) return percent(n) + plain.slice(1).replace("/s", "/sn");
  return n + (UNITS[plain] ?? unit);
}

/** Names in a row: "A", "A and B", "A, B and C". */
export function listed(names: string[]): string {
  return names.length < 2 ? names.join("") : `${names.slice(0, -1).join(", ")}${t(" and ")}${names[names.length - 1]}`;
}

/** Every name once, with how often it came up: "Walker ×2", "Shrine". */
export function counted(names: string[]): string[] {
  return [...new Set(names)].map((name) => {
    const times = names.filter((x) => x === name).length;
    return times > 1 ? `${name} ×${times}` : name;
  });
}

/** A date as the language writes it. */
export function date(unixSeconds: number): string {
  return new Date(unixSeconds * 1000).toLocaleDateString(LOCALE);
}

export function dateTime(unixSeconds: number): string {
  return new Date(unixSeconds * 1000).toLocaleString(LOCALE);
}
