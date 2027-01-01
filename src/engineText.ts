import { COMMA, LANG, LOCALE, NAMES, PLURALS, POINT, TEXTS, between, bracketed, capital, joined, percent, withUnit } from "./i18n";
import { LANGUAGES } from "./languages";
import { fill } from "./template";

/**
 * The engine writes its sentences in English, and also reads some of them back, so it keeps writing English. Its
 * answers are put into the app's language here, on their way in: every text in an answer is matched against the
 * English sentence templates the engine writes, and the matching template of the language is filled with the parts.
 *
 * A template is the engine's sentence with `{name}` for each part that changes. A part named `n`, `n1`, `n2`… is a
 * number and is written the way the language writes it, and the language's template may ask for a form that goes with
 * it (template.ts); any other part is translated on its own when it is a known word or sentence, and kept as it is
 * otherwise (hero and item names).
 *
 * Hero, item, ability and rank names have a language of their own (NAMES): the game's name in it takes the place of the
 * English one, in the game data, in the engine's answers and inside its sentences, whatever the app's language. With
 * an English app and names in another language, the templates fill the English sentence again.
 */

const WORDS = TEXTS?.words ?? {};

/** Every name of the game: [class name, English name, name in another language]. An English app with English names
 *  has no use for them. */
const NAME_ROWS = TEXTS || NAMES !== "en" ? ((await LANGUAGES[NAMES === "en" ? LANG : NAMES].names?.())?.default ?? []) : [];

/** The engine's sentences with what each becomes: in the app's language, or in English again for the names in it. */
const SENTENCES: [string, string][] = TEXTS?.sentences ?? (NAMES === "en" ? [] : ((await LANGUAGES[NAMES].texts?.())?.default.sentences.map(([en]) => [en, en]) ?? []));

/** The game's names in their language: by class name, and by English name for the names inside sentences. */
const byClass = new Map<string, string>();
const byName = new Map<string, string>();
/** The English name behind each, for searching by it. */
const english = new Map<string, string>();
if (NAMES !== "en") {
  for (const [cls, en, name] of NAME_ROWS) {
    byClass.set(cls, name);
    if (!byName.has(en)) byName.set(en, name);
    if (!english.has(name)) english.set(name, en);
  }
}

/** Every name in English: what belongs to a hero ("Rem's Naptime") is told by them. */
const ENGLISH = new Set(NAME_ROWS.map((r) => r[1]));

const escape = (s: string) => s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");

/** What every hero can do is a plain word in a sentence: "Dash distance". */
const MOVES = ["Dash", "Jump", "Mantle", "Parry", "Slide"];

/** Those names inside a sentence, the longest that fits. */
const NAMED = new RegExp(`(?<![\\w'’-])(?:${[...ENGLISH].filter((n) => !MOVES.includes(n)).sort((a, b) => b.length - a.length).map(escape).join("|")})(?![\\w-])`, "g");

/** The names in the app's language, by their English: its sentences were written with those or with the English ones. */
const OWN_ROWS = NAMES === "en" || NAMES === LANG ? NAME_ROWS : ((await LANGUAGES[LANG].names?.())?.default ?? []);
const ownName = new Map([...OWN_ROWS].reverse().map(([, en, name]) => [en, name]));

/** A translated sentence with the names in it as they are shown. */
function renamed(en: string, text: string): string {
  if (!TEXTS || !ENGLISH.size) return text;
  for (const name of new Set(en.match(NAMED) ?? [])) {
    const shown = gameName(name);
    for (const written of [name, ownName.get(name)]) {
      if (!written || written === shown) continue;
      // Not the first part of a longer word ("Haftbomben"). Chinese has no spaces between words.
      const [before, after] = /\p{Script=Han}/u.test(written) ? ["", ""] : ["(?<!\\p{L})", "(?!\\p{L})"];
      text = text.replace(new RegExp(before + escape(written) + after, "gu"), () => shown);
    }
  }
  return text;
}

/** The English name behind a shown one, or the name itself. */
export const englishName = (name: string): string => english.get(name) ?? name;

/** What the game calls something in the names' language, by its English name. */
export const gameName = (name: string): string => byName.get(name) ?? name;

/** A text as searches compare it: small letters without their accents ("Búho" is found by "buho", "Işık" by "isik"),
 *  plain spaces, and none of the marks that say where a word may break. */
export const searched = (s: string): string =>
  s.toLowerCase().normalize("NFD").replace(/[\p{M}\u00ad]/gu, "").replace(/ı/g, "i").replace(/\s/g, " ");

/** Whether a name holds what is searched for, as it is shown or as it is in English. */
export function named(name: string, query: string): boolean {
  const q = searched(query.trim());
  return searched(name).includes(q) || searched(englishName(name)).includes(q);
}

interface Rule {
  re: RegExp;
  names: string[];
  text: string;
  /** Length of the template's fixed text: more specific templates are tried first. */
  weight: number;
}

const NUMBER = "[−+-]?\\d+(?:,\\d{3})*(?:\\.\\d+)?";

/** What a part of this name can be, before anything else that fits: a health amount with its time (`h`). */
const SHAPES: Record<string, string> = { h: `${NUMBER} health(?: over ${NUMBER}s)?|` };

/** The game's names of several words. Of two parts side by side ("Grey Talon in the minutes before") the first one is
 *  such a name when it can be. */
const LONG_NAMES = [...new Set(NAME_ROWS.map((r) => r[1]))].filter((n) => n.includes(" ")).sort((a, b) => b.length - a.length).map(escape).join("|");

function compile(en: string, text: string): Rule {
  const names: string[] = [];
  // A count in front is a label of its own: "3 stacks: +7% weapon damage per stack".
  let pattern = /^\{(?!n\d*\})/.test(en) ? "^(?!\\d+ [a-z]+: )" : "^";
  let weight = 0;
  const parts = en.split(/(\{\w+\})/);
  for (const [at, part] of parts.entries()) {
    const name = /^\{(\w+)\}$/.exec(part)?.[1];
    if (name) {
      names.push(name);
      // A part never runs over the end of a sentence or takes its last mark, only `why` holds several clauses, and
      // `kind` isn't a list of resists ("-16% bullet resist, -16% spirit resist").
      const free = name === "why" ? "(?:(?!\\. ).)+?" : name === "kind" ? "(?:(?!\\. |; | resist, ).)+?" : "(?:(?!\\. |; ).)+?";
      const beside = parts[at + 1] === " " && LONG_NAMES ? LONG_NAMES + "|" : "";
      const inside = `(${SHAPES[name] ?? ""}${beside}${free})`;
      pattern += /^n\d*$/.test(name) ? `(${NUMBER})` : at === parts.length - 2 && parts[at + 1] === "" ? inside + "(?<![.;:])" : inside;
    } else {
      pattern += escape(part);
      weight += part.length;
    }
  }
  return { re: new RegExp(pattern + "$", "s"), names, text, weight };
}

const exact = new Map<string, string>();
/** Rules by the first word of their fixed text, so a text is only tried against templates that can match. */
const byWord = new Map<string, Rule[]>();
const open: Rule[] = [];

function firstWord(s: string): string {
  return /^\S+/.exec(s)?.[0] ?? "";
}

const DIGITS = /\d+(?:\.\d+)?/g;

/** A game text without its numbers. A balance patch changes those, not the words. */
const shape = (s: string) => s.replace(DIGITS, "#").replace(/ (?=[.,](?: |$))/g, "");

/** The game's texts by their shape, each with the numbers it was translated with. */
const shapes = new Map<string, [string, string]>();

/** The translation of a game text whose numbers have changed since. */
function reshaped(s: string): string | undefined {
  if (!TEXTS || s.length < 6 || !/[\d.,]/.test(s)) return undefined;
  const [was, text] = shapes.get(shape(s)) ?? [];
  if (was === undefined || text === undefined) return undefined;
  const numbers = (of: string): string[] => of.match(DIGITS) ?? [];
  const [now, written] = [numbers(s), numbers(text)];
  const to = new Map<string, string>();
  for (const [i, n] of numbers(was).entries()) {
    // One number that became two, or one the language writes in another way: which goes where is a guess.
    if (to.has(n) ? to.get(n) !== now[i] : n !== now[i] && !written.includes(n)) return undefined;
    to.set(n, now[i]);
  }
  return text.replace(DIGITS, (n) => to.get(n) ?? n);
}

function build() {
  for (const [en, text] of Object.entries(TEXTS?.game ?? {})) {
    exact.set(en, text);
    if (/[\d.,]/.test(en)) shapes.set(shape(en), [en, text]);
  }
  for (const [en, translated] of SENTENCES) {
    const text = renamed(en, translated);
    if (!en.includes("{")) {
      if (TEXTS) exact.set(en, text);
      continue;
    }
    const rule = compile(en, text);
    // Only a first word without a part in it can pick the template out.
    const head = /^\S+/.exec(en)?.[0] ?? "";
    const word = head.includes("{") ? "" : head;
    if (!word) open.push(rule);
    else byWord.set(word, [...(byWord.get(word) ?? []), rule]);
  }
  for (const list of [...byWord.values(), open]) list.sort((a, b) => b.weight - a.weight);
}

build();

/** Texts the templates did not cover in this run: the audit lists them. */
export const missed = new Map<string, number>();

const THOUSANDS = new Intl.NumberFormat(LOCALE, { maximumFractionDigits: 0 });

/** A number of the engine's as the language writes it: "1,240.5" is "1.240,5" in Turkish. */
function number(s: string): string {
  if (!TEXTS) return s;
  const sign = /^[−+-]/.exec(s)?.[0] ?? "";
  const [whole, decimals] = s.slice(sign.length).replace(/,/g, "").split(".");
  return sign + (whole.length > 3 ? THOUSANDS.format(Number(whole)) : whole) + (decimals ? POINT + decimals : "");
}

/** How the language says that something is a hero's. */
const OWNED = TEXTS?.grammar.owned ?? "{owner}'s {own}";

/** The shown name of something of the game, or of what a hero has: "Violet's Abstract Landscape", "Baba's Baba's Brew". */
function nameOf(s: string): string | undefined {
  const name = byName.get(s);
  if (name !== undefined) return name;
  for (let at = s.indexOf("'s "); at > 0; at = s.indexOf("'s ", at + 1)) {
    const parts: Record<string, string> = { owner: s.slice(0, at), own: s.slice(at + 3) };
    if (ENGLISH.has(parts.owner) && ENGLISH.has(parts.own)) return joined(OWNED.replace(/\{(\w+)\}/g, (_, part) => gameName(parts[part])));
  }
  return undefined;
}

/** A name with something in brackets behind it. When the name ends in brackets itself, they share them:
 *  "Naptime (Rem, 7:19)". */
function noted(name: string, note: string): string {
  const close = between(")");
  return name.endsWith(close) ? name.slice(0, -close.length) + COMMA + note + close : name + bracketed(note);
}

/** A part of a sentence: a known word, a sentence of its own, a list of such, or a name kept as it is. */
function part(s: string, depth: number): string {
  const named = nameOf(s);
  if (named !== undefined) return named;
  const word = WORDS[s];
  if (word !== undefined) return word;
  // A time in seconds, "4.1s".
  const seconds = /^([−+-]?\d+(?:\.\d+)?)s$/.exec(s);
  if (seconds) return withUnit(number(seconds[1]), "s");
  const template = match(s, depth + 1);
  if (template !== null) return template;
  // "Lady Geist (Bullet Resist Shredder)", "Rem's Naptime (7:19)": a name and what it brings, or when it came.
  const held = ENGLISH.size ? /^([^()]+) \((.+)\)$/.exec(s) : null;
  const holder = held && closed(held[2]) ? (nameOf(held[1]) ?? (ENGLISH.has(held[1]) ? held[1] : undefined)) : undefined;
  if (held && holder !== undefined) return noted(holder, part(held[2], depth + 1));
  for (const sep of ["; ", ", ", " and ", " or ", " + "]) {
    const pieces = cut(s, sep);
    if (pieces.length < 2) continue;
    const done = pieces.map((p) => part(p, depth + 1));
    const link = between(sep);
    // Two names side by side stay as they are, but not the word between them.
    if (done.some((d, i) => d !== pieces[i]) || (link !== sep && pieces.every((p) => /^["A-Z]/.test(p)))) return joined(done.join(link));
  }
  return text(s, depth + 1, false);
}

/** Names with a separator inside ("Slice and Dice"): a list is not cut there. */
const JOINED = NAME_ROWS.map((r) => r[1]).filter((n) => / and | or |, /.test(n));

/** The pieces of a list, cut at the separators that stand outside of names and parentheses. */
function cut(s: string, sep: string): string[] {
  const names = JOINED.filter((n) => n.includes(sep) && s.includes(n));
  const out: string[] = [];
  let from = 0;
  let depth = 0;
  for (let i = 0; i < s.length; i++) {
    const name = names.find((n) => s.startsWith(n, i));
    if (name) i += name.length - 1;
    else if (s[i] === "(") depth++;
    else if (s[i] === ")") depth--;
    else if (depth === 0 && s.startsWith(sep, i)) {
      out.push(s.slice(from, i));
      from = i + sep.length;
      i = from - 1;
    }
  }
  out.push(s.slice(from));
  return out;
}

/** Whether every parenthesis in a text is closed in it. */
function closed(s: string): boolean {
  let depth = 0;
  for (const c of s) {
    if (c === "(") depth++;
    else if (c === ")" && --depth < 0) return false;
  }
  return depth === 0;
}

function apply(rule: Rule, m: RegExpExecArray, depth: number): string {
  const taken = (name: string): string | undefined => m[rule.names.indexOf(name) + 1];
  const filled = fill(
    rule.text,
    PLURALS,
    (name) => {
      const value = rule.names.includes(name) ? taken(name) : undefined;
      return value === undefined ? undefined : /^n\d*$/.test(name) ? number(value) : part(value, depth);
    },
    (name) => Math.abs(Number((taken(name) ?? "").replace(/,/g, "").replace("−", "-"))),
  );
  // The sign goes before a percent sign that stands in front: "-%8".
  return joined(SIGN_FIRST ? filled.replace(/%([−+-])(?=\d)/g, "$1%") : filled);
}

const SIGN_FIRST = TEXTS?.grammar.percent.startsWith("%") ?? false;

/** The sentence or template that covers a text whole. One written with a capital first letter also covers the text
 *  that starts small, and the other way round; those that start with a part are tried last, as they fit the most. */
function match(s: string, depth: number): string | null {
  return known(s, depth) ?? recased(s, depth) ?? first(open, s, depth);
}

function known(s: string, depth: number): string | null {
  return exact.get(s) ?? reshaped(s) ?? first(byWord.get(firstWord(s)) ?? [], s, depth);
}

function recased(s: string, depth: number): string | null {
  // Only for sentences: a single word may be a key ("weapon", "spirit") that must stay as it is.
  if (!s.includes(" ")) return null;
  const letter = s.charAt(0);
  const swapped = letter === letter.toLowerCase() ? letter.toUpperCase() : letter.toLowerCase();
  if (swapped === letter) return null;
  const other = known(swapped + s.slice(1), depth);
  if (other === null) return null;
  if (swapped !== swapped.toUpperCase()) return capital(other);
  return TEXTS?.grammar.inside?.(other) ?? other.charAt(0).toLocaleLowerCase(LOCALE) + other.slice(1);
}

function first(rules: Rule[], s: string, depth: number): string | null {
  for (const rule of rules) {
    const m = rule.re.exec(s);
    if (m && m.slice(1).every(closed)) return apply(rule, m, depth);
  }
  return null;
}

/** Where a text is cut into pieces when no template covers it whole, from the largest pieces to the smallest. */
const SPLITS = [/(\n)/, /((?<=[.!?])\s+)/, /(\s+·\s+)/, /((?<=;)\s+)/, /((?<=:)\s+)/, /(, )/];
/** The place of the semicolons among them. */
const CLAUSES = 3;

/** The first words of the game's names, in English and as shown. */
const FIRST = new Set(NAME_ROWS.flatMap(([, en, name]) => [firstWord(en), firstWord(name)]));

/** The clauses between semicolons, translated. One that starts with a name in English and with a plain word in the
 *  language goes on small: "…; у героя Haze…". */
function clauses(pieces: string[], done: string[]): string[] {
  const named = (s: string) => FIRST.has(firstWord(s).replace(/[,;:]$/, ""));
  return done.map((d, j) => {
    if (j === 0 || j % 2 === 1 || d === pieces[j] || !named(pieces[j]) || named(d)) return d;
    return TEXTS?.grammar.inside?.(d) ?? d.charAt(0).toLocaleLowerCase(LOCALE) + d.slice(1);
  });
}

/** What stands between two pieces of a text. A comma there parts sentences, not the names of a list. */
const gap = (sep: string): string => TEXTS?.grammar.between[sep === ", " ? "," : sep] ?? sep;

/** One text of the engine's in the app's language, or as it is when no template covers it. */
function text(s: string, depth = 0, record = true, level = 0): string {
  if (depth > 24 || !/[A-Za-z]{2}/.test(s)) return s;
  // A name, also as a label ("Haze:").
  const named = byName.get(s) ?? (s.endsWith(":") && byName.has(s.slice(0, -1)) ? byName.get(s.slice(0, -1)) + between(":") : undefined);
  if (named !== undefined) return named;
  // A rank with its step ("Oracle 3"), or two ranks and all between them ("Oracle–Phantom").
  const rank = byName.size ? /^([A-Z][a-z]+)(?:( \d)|–([A-Z][a-z]+))$/.exec(s) : null;
  if (rank && byName.has(rank[1]) && (rank[2] || byName.has(rank[3]))) return gameName(rank[1]) + (rank[2] ?? `–${gameName(rank[3])}`);
  const whole = match(s, depth);
  if (whole !== null) return whole;
  // A sentence that ends with a full stop the template does not have, or the other way round.
  const end = /[.;:]$/.exec(s)?.[0];
  if (end) {
    const bare = match(s.slice(0, -1), depth);
    const mark = between(end);
    if (bare !== null) return bare.endsWith(mark) ? bare : bare + mark;
  } else {
    const dotted = match(s + ".", depth);
    if (dotted !== null) return dotted.replace(/[.。]$/, "");
  }
  const stats = statList(s);
  if (stats !== null) return stats;
  // Several sentences, or several parts, in one text: each on its own.
  for (let i = level; i < SPLITS.length; i++) {
    const pieces = s.split(SPLITS[i]);
    if (pieces.length < 2) continue;
    const done = pieces.map((p, j) => (j % 2 === 1 ? gap(p) : text(p, depth + 1, false, i + 1)));
    if (done.some((d, j) => j % 2 === 0 && d !== pieces[j])) {
      if (record) pieces.forEach((p, j) => j % 2 === 0 && done[j] === p && note(p));
      return (i === CLAUSES ? clauses(pieces, done) : done).join("");
    }
  }
  if (record) note(s);
  return s;
}

function note(s: string) {
  if (/[A-Z\s]/.test(s) && /[a-z]{2}/.test(s)) missed.set(s, (missed.get(s) ?? 0) + 1);
}

const STAT = /([A-Za-z][A-Za-z'’. ]*?) (×?[−+-]?\d+(?:,\d{3})*(?:\.\d+)?(?:%|s|m)?(?: scaling|\/stack| \/ meter)?)(?=, | [A-Z]|$)/g;

/** Game values listed the way the engine writes ability upgrades and their numbers: "Damage +40, Cooldown −2s".
 *  The labels are the game's own, translated one by one. */
function statList(s: string): string | null {
  let out = "";
  let last = 0;
  let changed = false;
  STAT.lastIndex = 0;
  for (let m = STAT.exec(s); m; m = STAT.exec(s)) {
    const before = s.slice(last, m.index);
    if (before !== "" && before !== ", " && before !== " ") return null;
    const label = exact.get(m[1]) ?? WORDS[m[1]];
    if (label !== undefined) changed = true;
    const [, times, n, unit, per] = VALUE.exec(m[2])!;
    out += (before === ", " ? gap(before) : before) + (label ?? m[1]) + " " + times + withUnit(number(n), unit ?? "") + (per ? (TEXTS?.grammar.units[per] ?? per) : "");
    last = STAT.lastIndex;
  }
  return changed && last === s.length ? out : null;
}

/** One of its values: a factor's sign, the number, its unit and what it goes with. */
const VALUE = /^(×?)([−+-]?[\d,.]+)(%|s|m)?( scaling|\/stack| \/ meter)?$/;

/** Fields that hold keys and names rather than sentences, and what players wrote: left as they are. */
const KEEP = new Set(["hero", "item", "class_name", "icon", "hero_icon", "key", "purchases", "active", "owned", "imbues", "player_name", "build", "image", "path", "url", "written", "written_note"]);

/** A field of KEEP. `item` and `hero` hold the game's name in some answers instead of the class name, a match's
 *  purchases are items with a name of their own rather than a list of class names, and a popular `build` has names and
 *  texts in it. */
function kept(k: string, x: unknown): unknown {
  if (typeof x === "string") return k === "item" || k === "hero" ? (nameOf(x) ?? x) : x;
  return typeof (Array.isArray(x) ? x[0] : x) === "object" ? deep(x) : x;
}

/** A field of nothing but a number ("19,758", "100%"), as the language writes it. */
function figure(s: string): string | null {
  const m = /^(\d{1,3}(?:,\d{3})*(?:\.\d+)?)(%?)$/.exec(s);
  return m && (m[2] ? percent(number(m[1])) : number(m[1]));
}

/** The engine's answer in the app's language: every text in it, at any depth. */
export function translateDeep<T>(value: T): T {
  if (!TEXTS && NAMES === "en") return value;
  return deep(value) as T;
}

function deep(v: unknown): unknown {
  if (typeof v === "string") return text(v);
  if (Array.isArray(v)) return v.map(deep);
  if (v && typeof v === "object") {
    const out: Record<string, unknown> = {};
    // The name of something the game defines (an item, a hero, an ability) stays as the game's data has it.
    const defined = typeof (v as { class_name?: unknown }).class_name === "string" ? (v as { class_name: string }).class_name : null;
    for (const [k, x] of Object.entries(v)) {
      if (defined !== null && k === "name") out[k] = byClass.get(defined) ?? x;
      else out[k] = KEEP.has(k) ? kept(k, x) : k === "value" && typeof x === "string" ? (figure(x) ?? text(x)) : deep(x);
    }
    return out;
  }
  return v;
}

/** One text of the engine's in the app's language. */
export function engineText(s: string): string {
  return TEXTS || NAMES !== "en" ? text(s) : s;
}

/** A field that says its value in one of the engine's words ("proc", "stacks"). `translateDeep` leaves a single word
 *  as it is, since it can be a key. */
export const engineWord = (s: string): string => WORDS[s] ?? s;

/** The English an error was translated from: errors are sorted by their English words. */
const errors = new Map<string, string>();

/** An error of the backend in the app's language, its English kept for `englishOf`. */
export function engineError(s: string): string {
  const done = engineText(s);
  if (done !== s) errors.set(done, s);
  return done;
}

export function englishOf(s: string): string {
  return errors.get(s) ?? s;
}

/** Whether an engine sentence, in English or in the app's language, starts the way the English one does. */
export function startsLike(s: string, english: string): boolean {
  const start = TEXTS?.starts[english];
  return s.startsWith(english) || (start !== undefined && s.startsWith(start));
}
