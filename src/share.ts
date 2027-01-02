import { SITE } from "#platform";
import { t } from "./i18n";
import { Build, Hero, Item } from "./api";

/** Where a link carries its build: the browser version opens it, and both versions read it when it is pasted. */
export const LINK = "#b=";
/** The same for a match. */
export const MATCH_LINK = "#m=";
/** The first and the last part of a link's build: a link that was cut off on its way has no end. */
const FORMAT = "2";
const END = "z";
/** What the build codes from before the links start with. */
const CODE = "BCMA1.";

/** What a link carries: ids instead of class names keep it short. */
interface Shared {
  hero: number;
  items: { id: number; on: boolean; imbued?: number }[];
  upto: number | null;
  souls: number | null;
  tiers: number[];
  copied: number | null;
}

/** A match and, when it is looked at from one player's side, that player. */
export interface MatchRef {
  id: number;
  slot?: number;
}

/** A link that opens a match's analysis, on a player when one is given. */
export const matchLink = (id: number, slot?: number): string => SITE + MATCH_LINK + id + (slot === undefined ? "" : `.${slot}`);

/** The match a link, or a plain match number, stands for. */
export function readMatch(text: string): MatchRef | null {
  const at = text.indexOf(MATCH_LINK);
  const [, id, slot] = (at < 0 ? /^(\d{1,15})$/ : /^(\d{1,15})(?:\.(\d{1,2}))?\b/).exec(at < 0 ? text.trim() : text.slice(at + MATCH_LINK.length)) ?? [];
  return Number(id) > 0 ? { id: Number(id), slot: slot === undefined ? undefined : Number(slot) } : null;
}

/** Whether the page was opened with a link to a build or a match: that is what the visitor came for. */
export const linked = (): boolean => [LINK, MATCH_LINK].some((mark) => location.hash.startsWith(mark));

/** Takes the link out of the address when it no longer says what is on the screen. */
export const dropLink = () => history.replaceState(null, "", location.pathname + location.search);

const short = (n: number) => n.toString(36);
const long = (text: string) => parseInt(text, 36);

/** The build as a link: hero, purchase order with imbues and toggled effects, ability upgrades and souls. */
export function buildLink(build: Build, heroes: Hero[], items: Map<string, Item>): string {
  const hero = (name: string | null) => heroes.find((h) => h.class_name === name)?.id;
  const maybe = (n: number | null | undefined) => (n == null ? "" : short(n));
  const bought = build.purchases.flatMap((name) => {
    const id = items.get(name)?.id;
    if (id === undefined) return [];
    return short(id) + (build.active.includes(name) ? "A" : "") + (name in build.imbues ? `I${build.imbues[name]}` : "");
  });
  const parts = [FORMAT, maybe(hero(build.hero)), bought.join("-"), build.ability_tiers.join(""), maybe(build.souls), maybe(build.upto), maybe(hero(build.copied_ult)), END];
  return SITE + LINK + parts.join(".");
}

function readParts(text: string): Shared {
  const [format, hero, items, tiers, souls, upto, copied, end] = text.split(".");
  if (format !== FORMAT || end !== END) throw new Error("damaged");
  const maybe = (part: string) => (part ? long(part) : null);
  return {
    hero: long(hero),
    items: items.split("-").flatMap((part) => {
      const [, id, on, imbued] = /^([0-9a-z]+)(A?)(?:I([0-3]))?$/.exec(part) ?? [];
      return id ? { id: long(id), on: !!on, imbued: imbued ? Number(imbued) : undefined } : [];
    }),
    upto: maybe(upto),
    souls: maybe(souls),
    tiers: [...tiers].map(Number),
    copied: maybe(copied),
  };
}

function readCode(text: string): Shared {
  const { h, i, u, s, a, t, m, c } = JSON.parse(atob(text.replace(/-/g, "+").replace(/_/g, "/")));
  const imbued = new Map<number, number>(m);
  return { hero: h, items: i.map((id: number) => ({ id, on: !!a?.includes(id), imbued: imbued.get(id) })), upto: u ?? null, souls: s ?? null, tiers: t, copied: c ?? null };
}

/** Whether a text is meant as a link to a build, and not as the name of one. */
export const isLink = (text: string): boolean => text.includes(LINK) || text.trim().startsWith(CODE) || /^\s*https?:\/\//.test(text);

/** The build a link (or an old code) stands for, or an error that says what is wrong with it. */
export function readLink(pasted: string, heroes: Hero[], items: Item[]): Partial<Build> {
  const text = pasted.trim();
  const at = text.indexOf(LINK);
  if (at < 0 && !text.startsWith(CODE)) throw new Error(t("That's not a build link. They look like {example}", { example: `${SITE}${LINK}…` }));
  let shared: Shared;
  try {
    shared = at < 0 ? readCode(text.slice(CODE.length)) : readParts(text.slice(at + LINK.length));
  } catch {
    throw new Error(t("Part of the link is missing. Copy all of it again"));
  }
  const hero = heroes.find((h) => h.id === shared.hero);
  if (!hero) throw new Error(t("This build's hero isn't in your game data. Press Update data"));
  const names = new Map(items.map((i) => [i.id, i.class_name]));
  const bought = shared.items.flatMap(({ id, ...rest }) => (names.has(id) ? { name: names.get(id)!, ...rest } : []));
  return {
    hero: hero.class_name,
    purchases: bought.map((i) => i.name),
    upto: shared.upto !== null && shared.upto < bought.length ? shared.upto : null,
    souls: shared.souls,
    active: bought.filter((i) => i.on).map((i) => i.name),
    ability_tiers: [0, 1, 2, 3].map((i) => Math.max(0, Math.min(3, Number(shared.tiers?.[i]) || 0))),
    imbues: Object.fromEntries(bought.flatMap((i) => (i.imbued === undefined ? [] : [[i.name, i.imbued]]))),
    copied_ult: heroes.find((h) => h.id === shared.copied)?.class_name ?? null,
  };
}
