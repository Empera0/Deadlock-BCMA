/** The languages the app is written in. A new one is a folder in locales/ with the same files as the others, a row
 *  here, its name in the installer's list (tauri.conf.json) and its game texts in the monthly data refresh. */

/** What a language brings: its texts, and how it writes numbers into them. English is the source and has none. */
export interface Texts {
  /** The screens' texts, by their English. */
  ui: Record<string, string>;
  /** The engine's sentences: [English template, template in the language]. See engineText.ts. */
  sentences: [string, string][];
  /** Words and short phrases that the engine puts into its sentences. */
  words: Record<string, string>;
  /** How the engine sentences begin that the screens pick out by their start. */
  starts: Record<string, string>;
  /** The game's own texts, by their English. */
  game: Record<string, string>;
  grammar: Grammar;
}

export interface Grammar {
  /** A share: "{n}%". */
  percent: string;
  /** What follows a number for each unit of the game's numbers, with the space before it where the language has one. */
  units: Record<string, string>;
  /** What stands between the parts of a list or of a text, by the English: " and ", " or ", and marks written in
   *  another way. */
  between: Record<string, string>;
  /** What a hero has, an ability or an item: "{owner}'s {own}" in English. */
  owned: string;
  /** A text that starts with a capital letter, as it is written inside a sentence. Without this it gets a small one. */
  inside?: (text: string) => string;
  /** What a word does to the one before it, for the parts filled in: "de Infernus" is "d'Infernus" in French. */
  joined?: (text: string) => string;
}

interface Language {
  /** Its name, in the language itself. */
  name: string;
  /** The locale numbers and dates are written in. */
  locale: string;
  /** The locale whose rule says which form of a word goes with a number, if it isn't that one. */
  plurals?: string;
  /** The number Windows and the setup know it by. */
  windows: number;
  texts?: () => Promise<{ default: Texts }>;
  /** The game's names of heroes, items and abilities: [class name, English name, name in the language]. */
  names?: () => Promise<{ default: string[][] }>;
}

const table = {
  en: { name: "English", locale: "en-US", windows: 1033 },
  de: { name: "Deutsch", locale: "de-DE", windows: 1031, texts: () => import("./locales/de"), names: () => import("./locales/de/names.json") },
  es: { name: "Español", locale: "es-ES", windows: 1034, texts: () => import("./locales/es"), names: () => import("./locales/es/names.json") },
  fr: { name: "Français", locale: "fr-FR", windows: 1036, texts: () => import("./locales/fr"), names: () => import("./locales/fr/names.json") },
  // By the Brazilian rule 0 takes the singular, but people write "0 mortes".
  pt: { name: "Português (Brasil)", locale: "pt-BR", plurals: "pt-PT", windows: 1046, texts: () => import("./locales/pt"), names: () => import("./locales/pt/names.json") },
  tr: { name: "Türkçe", locale: "tr-TR", windows: 1055, texts: () => import("./locales/tr"), names: () => import("./locales/tr/names.json") },
  ru: { name: "Русский", locale: "ru-RU", windows: 1049, texts: () => import("./locales/ru"), names: () => import("./locales/ru/names.json") },
  zh: { name: "简体中文", locale: "zh-CN", windows: 2052, texts: () => import("./locales/zh"), names: () => import("./locales/zh/names.json") },
} satisfies Record<string, Language>;

export type Lang = keyof typeof table;

export const LANGUAGES: Record<Lang, Language> = table;

export const isLang = (code: string | null): code is Lang => code !== null && Object.hasOwn(table, code);

/** The language the setup means by its number, if the app has it. */
export function byWindows(id: number | null | undefined): Lang | undefined {
  return (Object.keys(table) as Lang[]).find((code) => table[code].windows === id);
}
