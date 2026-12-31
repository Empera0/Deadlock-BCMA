import { invoke } from "@tauri-apps/api/core";
import { byWindows, isLang, Lang, LANGUAGES, Texts } from "./languages";
import { fill } from "./template";

export { LANGUAGES, type Lang } from "./languages";

/** English is the source: every text is written in English in the code and looked up in the other language's
 *  dictionary by that English text. Only the language in use is loaded. */

const KEY = "language";
const NAMES_KEY = "game-names";

function read(key: string): Lang | null {
  try {
    const v = localStorage.getItem(key);
    return isLang(v) ? v : null;
  } catch {
    return null;
  }
}

function keep(key: string, lang: Lang) {
  try {
    localStorage.setItem(key, lang);
  } catch {
    /* Not kept: it holds for this run only. */
  }
}

/** The language of the app: the one picked in the setup since the last start, or the one in use. The setup is told
 *  the latter, to start from next time. */
async function language(): Promise<Lang> {
  const used = read(KEY) ?? "en";
  const picked = byWindows(await invoke<number | null>("setup_language", { current: LANGUAGES[used].windows }).catch(() => null));
  if (!picked || picked === used) return used;
  keep(KEY, picked);
  return picked;
}

/** The language of this run of the app. Changing it starts the window again, so every screen and every sentence the
 *  engine writes follows it at once. */
export const LANG: Lang = await language();

/** The texts of that language, and its way of writing numbers. None in English. */
export const TEXTS: Texts | null = (await LANGUAGES[LANG].texts?.().catch(() => null))?.default ?? null;

/** The locale numbers and dates are written in. */
export const LOCALE = LANGUAGES[LANG].locale;

/** The language hero, item, ability and rank names are shown in, apart from the app's: as the game names them in it. It
 *  starts as the app's language. */
export const NAMES: Lang = read(NAMES_KEY) ?? LANG;

export function setNames(lang: Lang) {
  keep(NAMES_KEY, lang);
  window.location.reload();
}

export function setLang(lang: Lang) {
  keep(KEY, lang);
  window.location.reload();
}

export const PLURALS = new Intl.PluralRules(LANGUAGES[LANG].plurals ?? LOCALE);

/** The mark between a whole number and its decimals. */
export const POINT = (1.5).toLocaleString(LOCALE).charAt(1);

/** The number in a value as the language writes it: 1240 of "1.240". */
function count(v: string | number | undefined): number {
  if (typeof v !== "string") return v ?? 0;
  return Number([...v].filter((c) => c === POINT || (c >= "0" && c <= "9")).join("").replace(POINT, "."));
}

/** A text in the app's language, with its parts filled from `vars` (template.ts). A text missing from the dictionary
 *  stays in English; `node scripts/i18n-check.mjs` lists any such text. */
export function t(en: string, vars?: Record<string, string | number>): string {
  const text = TEXTS?.ui[en] ?? en;
  if (!vars) return text;
  return joined(fill(text, PLURALS, (name) => (name in vars ? String(vars[name]) : undefined), (name) => count(vars[name])));
}

/** A text whose parts are filled in, with its words fitted to them where the language asks for it. */
export const joined = (text: string): string => TEXTS?.grammar.joined?.(text) ?? text;

/** A text with a count: the singular or the plural English text, looked up and filled with `n` and `vars`. */
export function tn(n: number, one: string, many: string, vars?: Record<string, string | number>): string {
  return t(n === 1 ? one : many, { n, ...vars });
}

/** A share as the language writes it: "45%" in English, "%45" and "+%45" in Turkish, "45 %" in German. */
export function percent(n: string | number): string {
  const [, sign, size] = /^([−+±-]?)(.*)$/s.exec(String(n))!;
  return sign + (TEXTS?.grammar.percent ?? "{n}%").replace("{n}", size);
}

/** A number with its unit as the language writes it: "12%" and "2.3s" in English, "%12" and "2,3 sn" in Turkish. */
export function withUnit(n: string, unit: string): string {
  if (!TEXTS) return n + unit;
  const { units } = TEXTS.grammar;
  const plain = unit.trim();
  if (plain.startsWith("%")) return percent(n) + (units[plain.slice(1)] ?? plain.slice(1));
  return n + (units[unit] ?? units[plain] ?? unit);
}

/** What stands between two parts, as the language writes it: ", " is "、" in Chinese. */
export function between(sep: string): string {
  return TEXTS?.grammar.between?.[sep] ?? sep;
}

/** A text in brackets behind another one. */
export const bracketed = (text: string | number): string => between(" (") + text + between(")");

/** What stands between the names of a plain list, between two parts of a sentence, between a label and its value, at the
 *  end of a sentence and between two sentences. */
export const COMMA = between(", ");
export const SPACE = between(" ");
export const CLAUSE = between(",") + SPACE;
export const COLON = between(":") + SPACE;
export const STOP = between(".");

/** Names in a row: "A", "A and B", "A, B and C". */
export function listed(names: string[]): string {
  return names.length < 2 ? names.join("") : joined(`${names.slice(0, -1).join(COMMA)}${between(" and ")}${names[names.length - 1]}`);
}

/** The one name of the game that the labels have in them. */
const NAME = /(Sinner's Sacrifice|Sacrifício e Sacrilégio)/;

/** A label put inside a sentence: in small letters, where the language writes them there, and with a name as it is. */
export function inside(label: string): string {
  return TEXTS?.grammar.inside?.(label) ?? label.split(NAME).map((part, i) => (i % 2 ? part : part.toLocaleLowerCase(LOCALE))).join("");
}

/** A text that starts a line of its own. */
export const capital = (text: string): string => text.charAt(0).toLocaleUpperCase(LOCALE) + text.slice(1);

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
