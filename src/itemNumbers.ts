import { fmt, Item, ItemEffects, ItemTier, ItemWorth, signed } from "./api";
import { LOCALE, percent, t, withUnit } from "./i18n";

/** What the Items screen is about at a time. */
export type Topic = "wins" | "healing" | "damage" | "protection" | "control";
/** The topics in order; the names translated where shown. */
export const TOPICS: [Topic, string][] = [
  ["wins", "Usage and wins"],
  ["healing", "Healing"],
  ["damage", "Damage"],
  ["protection", "Protection"],
  ["control", "Crowd control"],
];

/** One item with everything known about it at the chosen ranks, for every hero or for one. */
export interface ItemRow {
  tier: ItemTier;
  /** What buying it does to the chance to win: 6v6 only, and only when the service could tell. */
  worth: ItemWorth | null;
  /** What it does in a match; null when too few of its buyers were measured. */
  does: ItemEffects | null;
  /** The health its stats add. */
  health: number;
}

/** A piece of a bar: its class, its name (translated where shown), and the amount. */
export type Part = [key: string, label: string, amount: number];

export interface Measure {
  key: string;
  topic: Topic;
  /** In English, translated where shown, like `help`. */
  label: string;
  help: string;
  /** Null when the item doesn't do it, or nobody knows. */
  value: (r: ItemRow) => number | null;
  text: (v: number) => string;
  /** Worked out, at least in part, rather than written down by the game. */
  about?: boolean;
  /** Which end is the better one, when there is one. */
  best?: "high" | "low";
  /** One of the two numbers that lead its topic on an item's own card. */
  lead?: boolean;
  /** Not in the table: only where one item or a few are looked at closely. */
  detail?: boolean;
  /** Left out of the table when it gets narrow. */
  spare?: boolean;
  /** Left out of it on a phone, where three numbers have room. */
  minor?: boolean;
  /** What the amount is made of, drawn as a bar. */
  parts?: (r: ItemRow) => Part[];
  /** How a number came about, for whoever points at it. */
  how?: (r: ItemRow) => string;
}

const whole = (v: number) => fmt(v, 0);
const share = (v: number) => percent(fmt(v, 1));
const minutes = (v: number) => t("{n} min", { n: fmt(v, 1) });
const SHORT = new Intl.NumberFormat(LOCALE, { notation: "compact", maximumSignificantDigits: 3 });
/** A big number in few letters, as the language writes it: "27.4B" in English. */
export const short = (v: number): string => SHORT.format(v);

/** Nothing is not a number worth showing. */
const some = (v: number | undefined | null): number | null => (v ? v : null);

/** What its stats add to its owner's damage to heroes. */
export const fromStats = (e: ItemEffects) => e.stats_gun + e.stats_spirit + e.stats_melee;

/** What an item does of a topic, as one number. Crowd control goes by the way it holds enemies longest. Slows are left
 *  out of that: a slowed enemy still fights. */
export const AMOUNT: Record<Exclude<Topic, "wins">, (e: ItemEffects) => number> = {
  healing: (e) => e.healing,
  damage: (e) => e.damage + fromStats(e),
  protection: (e) => e.blocked_bullets + e.blocked_spirit + e.blocked_any,
  control: (e) => Math.max(e.stun, e.silence, e.disarm, e.root),
};

/** An amount looked at from every side: for each minute it is held, for what it costs, and in all matches. */
function ways(topic: "healing" | "damage" | "protection", brawl: boolean, about: boolean): Measure[] {
  const amount = (r: ItemRow) => (r.does ? AMOUNT[topic](r.does) : 0);
  const minute: Measure = {
    key: topic + "-minute",
    topic,
    label: "Per minute",
    help: "For each minute its owner has it",
    value: (r) => some(r.does && r.does.minutes > 0 ? amount(r) / r.does.minutes : 0),
    text: whole,
    about,
    best: "high",
    spare: true,
  };
  const souls: Measure = {
    key: topic + "-souls",
    topic,
    label: "Per 1,000 souls",
    help: "In a match, for every 1,000 souls it costs",
    value: (r) => some((amount(r) / r.tier.cost) * 1000),
    text: whole,
    about,
    best: "high",
    spare: true,
  };
  const all: Measure = {
    key: topic + "-all",
    topic,
    label: "In all matches",
    help: brawl ? "What it adds up to over everyone who had it in the last 30 days" : "What it adds up to over everyone who had it in the last 30 days at the ranks you chose",
    value: (r) => some(amount(r) * r.tier.matches),
    text: short,
    about,
    lead: true,
    how: (r) => t("{a} in a match × {n} times", { a: whole(amount(r)), n: whole(r.tier.matches) }),
  };
  // Nobody pays for an item in Street Brawl.
  return brawl ? [minute, all] : [minute, souls, all];
}

/** Everything the screen shows about an item, in order. `helps` tells whether it wins matches: by the chance to win
 *  where somebody works that out, else by its win rate next to the others at its cost. */
export function measures(brawl: boolean, helps: (r: ItemRow) => number | null, helpsHow: string): Measure[] {
  const does = (of: (e: ItemEffects) => number) => (r: ItemRow) => some(r.does && of(r.does));
  const control = (key: "stun" | "silence" | "disarm" | "root" | "slow", label: string, help: string): Measure => ({
    key,
    topic: "control",
    label,
    help,
    value: does((e) => e[key]),
    text: (v) => withUnit(fmt(v, 1), "s"),
    about: true,
    best: "high",
  });
  return [
    {
      key: "times",
      topic: "wins",
      label: brawl ? "Times picked" : "Times bought",
      help: brawl ? "In the last 30 days" : "In the last 30 days at the ranks you chose",
      value: (r) => r.tier.matches,
      text: short,
      how: (r) => whole(r.tier.matches),
    },
    {
      key: "pick_rate",
      topic: "wins",
      label: brawl ? "Picked by" : "Bought by",
      help: brawl ? "Share of players who picked it" : "Share of players who bought it",
      value: (r) => r.tier.pick_rate,
      text: share,
      minor: true,
    },
    {
      key: "win_rate",
      topic: "wins",
      label: "Win rate",
      help: brawl ? "Matches won by the players who picked it" : "Matches won by the players who bought it",
      value: (r) => r.tier.win_rate,
      text: share,
      best: "high",
      lead: true,
    },
    { key: "helps", topic: "wins", label: "Helps win", help: helpsHow, value: helps, text: (v) => signed(v, 1), best: "high", lead: true },
    ...(brawl
      ? []
      : ([
          { key: "buy_minute", topic: "wins", label: "Bought at", help: "When it's bought, on average", value: (r) => r.tier.buy_minute, text: minutes, minor: true },
          { key: "sold", topic: "wins", label: "Sold again", help: "Share of its buyers who sold it later to make room", value: (r) => r.does?.sold ?? null, text: share, spare: true },
        ] satisfies Measure[])),
    { key: "built", topic: "wins", label: "Upgraded", help: "Share of players with it who turned it into a bigger item", value: (r) => some(r.does?.built), text: share, detail: true },
    { key: "minutes", topic: "wins", label: "Kept for", help: "How long its owner has it in a match, on average", value: (r) => some(r.does?.minutes), text: minutes, detail: true },

    {
      key: "healing",
      topic: "healing",
      label: "Per match",
      help: "What one player heals with it in a match, teammates included",
      value: does(AMOUNT.healing),
      text: whole,
      best: "high",
      lead: true,
      parts: (r) => (r.does ? [["self", "For its owner", r.does.healing - r.does.healing_allies], ["allies", "For teammates", r.does.healing_allies]] : []),
    },
    { key: "healing-allies", topic: "healing", label: "To teammates", help: "The part of it that went to teammates", value: does((e) => e.healing_allies), text: whole, best: "high", minor: true },
    { key: "healing-cut", topic: "healing", label: "Healing denied", help: "The healing enemies didn't get because of it, in a match", value: does((e) => e.healing_cut), text: whole, best: "high", minor: true },
    ...ways("healing", brawl, false),

    {
      key: "damage",
      topic: "damage",
      label: "To heroes",
      help: "The damage to enemy heroes one player gets out of it in a match: what the item does itself, and what its stats add to the gun, the abilities and melee",
      value: does(AMOUNT.damage),
      text: whole,
      about: true,
      best: "high",
      lead: true,
      parts: (r) => (r.does ? [["own", "The item itself", r.does.damage], ["stats", "Through its stats", fromStats(r.does)]] : []),
    },
    { key: "damage-own", topic: "damage", label: "The item itself", help: "Damage the game puts down to the item", value: does((e) => e.damage), text: whole, best: "high", detail: true },
    { key: "damage-stats", topic: "damage", label: "Through its stats", help: "What its stats add to its owner's gun, abilities and melee", value: does(fromStats), text: whole, about: true, best: "high", detail: true },
    {
      key: "damage-kills",
      topic: "damage",
      label: "In kills",
      help: "How much of the item's own damage went into enemies who then died",
      value: (r) => some(r.does && r.does.damage > 0 ? (100 * r.does.damage_kills) / r.does.damage : 0),
      text: (v) => percent(fmt(v, 0)),
      best: "high",
      minor: true,
    },
    { key: "damage-other", topic: "damage", label: "To the rest", help: "The item's own damage to troopers, camps and buildings in a match", value: does((e) => e.damage_other), text: whole, best: "high", minor: true },
    ...ways("damage", brawl, true),

    {
      key: "blocked",
      topic: "protection",
      label: "Blocked",
      help: "The damage it keeps away in a match, teammates included",
      value: does(AMOUNT.protection),
      text: whole,
      about: true,
      best: "high",
      lead: true,
      parts: (r) =>
        r.does ? [["bullets", "Bullets and melee", r.does.blocked_bullets], ["spirit", "Spirit damage", r.does.blocked_spirit], ["any", "Any damage", r.does.blocked_any]] : [],
    },
    { key: "blocked-bullets", topic: "protection", label: "Bullets and melee", help: "What it takes off bullets and melee hits", value: does((e) => e.blocked_bullets), text: whole, about: true, best: "high", detail: true },
    { key: "blocked-spirit", topic: "protection", label: "Spirit damage", help: "What it takes off spirit damage", value: does((e) => e.blocked_spirit), text: whole, about: true, best: "high", detail: true },
    { key: "blocked-any", topic: "protection", label: "Any damage", help: "What its barrier soaks up, or what hits while nothing can hurt its owner", value: does((e) => e.blocked_any), text: whole, about: true, best: "high", detail: true },
    { key: "blocked-allies", topic: "protection", label: "For teammates", help: "The part of it that protected teammates", value: does((e) => e.blocked_allies), text: whole, about: true, best: "high", minor: true },
    { key: "health", topic: "protection", label: "Extra health", help: "The health its stats add", value: (r) => some(r.health), text: whole, best: "high", minor: true },
    ...ways("protection", brawl, true),

    control("stun", "Stun", "How long enemies can't do anything"),
    control("silence", "Silence", "How long enemies can't use abilities"),
    control("disarm", "Disarm", "How long enemies can't shoot"),
    control("root", "Root", "How long enemies can't move"),
    control("slow", "Slow", "How long enemies are slowed"),
  ];
}

/** The health an item's own stats add all the time. */
export const healthOf = (item: Item | undefined): number =>
  item?.props.filter((p) => p.section === "innate" && p.modifier === "MODIFIER_VALUE_HEALTH_MAX").reduce((n, p) => n + p.value, 0) ?? 0;

/** Which of some items is the best by a measure: its places in the list, none when they are all the same. An item that
 *  doesn't do it at all is beaten by any that does. */
export function bestOf(m: Measure, rows: ItemRow[]): Set<number> {
  const values = rows.map(m.value);
  const known = values.filter((v) => v !== null);
  if (!m.best || rows.length < 2 || known.length === 0) return new Set();
  const top = m.text(m.best === "high" ? Math.max(...known) : Math.min(...known));
  const best = values.flatMap((v, i) => (v !== null && m.text(v) === top ? [i] : []));
  return new Set(best.length < rows.length ? best : []);
}
