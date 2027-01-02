import { command, saveBackup } from "#platform";
import { engineError, translateDeep } from "./engineText";
import { LOCALE, withUnit } from "./i18n";
import { rankRange, SETTINGS } from "./settings";

/** A command of the app's backend, its answer and its errors in the app's language. */
const call = <T>(name: string, args?: Record<string, unknown>): Promise<T> => translated(command<T>(name, args));

async function translated<T>(asked: Promise<T>): Promise<T> {
  try {
    return translateDeep(await asked);
  } catch (e) {
    throw typeof e === "string" ? engineError(e) : e;
  }
}

export type Category = "weapon" | "vitality" | "spirit";

export interface Scale {
  class: string;
  stat: string;
  coef: number;
}

export interface Prop {
  key: string;
  label: string;
  value: number;
  postfix: string;
  section: string;
  modifier: string | null;
  scale: Scale | null;
}

export interface Item {
  id: number;
  class_name: string;
  name: string;
  icon: string;
  /** The game's white glyph for the item's slot; empty in data read before it was kept. */
  glyph?: string;
  category: Category;
  tier: number;
  cost: number;
  active: boolean;
  components: string[];
  props: Prop[];
  imbue: string;
  description: string;
}

/** Whether the shop of 6v6 sells an item. The legendary ones are only offered in Street Brawl. */
export const inShop = (i: Item) => i.tier <= 4;

export interface Hero {
  id: number;
  class_name: string;
  name: string;
  icon: string;
  card: string;
  /** The hero's background art; empty in data read before it was kept. */
  background?: string;
  hero_type: string;
  levels: { level: number; required_souls: number }[];
  invest: Record<Category, InvestTier[]>;
  /** Its abilities in slot order (the first four are the ones upgraded). */
  abilities?: { class_name: string; name: string; icon: string }[];
}

export interface InvestTier {
  threshold: number;
  bonus: number;
}

export interface GameData {
  client_version: number | null;
  fetched_at: number;
  heroes: Hero[];
  items: Item[];
}

export interface Target {
  health: number;
  bullet_resist: number;
  spirit_resist: number;
}

export interface Build {
  hero: string;
  purchases: string[];
  upto: number | null;
  souls: number | null;
  active: string[];
  ability_tiers: number[];
  target: Target;
  /** Hero whose ultimate Sinclair has copied. */
  copied_ult: string | null;
  /** Imbue items: item class name -> index of the ability. */
  imbues: Record<string, number>;
  /** Powerups and permanent statue buffs. */
  map: MapBuffs;
}

export interface Statues {
  fire_rate: number;
  ammo: number;
  cooldown: number;
  weapon: number;
  health: number;
  spirit: number;
  bullet_resist: number;
  spirit_resist: number;
}

export interface MapBuffs {
  minute: number;
  casting: boolean;
  gun: boolean;
  statues: Statues;
}

export const EMPTY_MAP: MapBuffs = {
  minute: 20,
  casting: false,
  gun: false,
  statues: { fire_rate: 0, ammo: 0, cooldown: 0, weapon: 0, health: 0, spirit: 0, bullet_resist: 0, spirit_resist: 0 },
};

export interface Term {
  label: string;
  value: number;
  unit: string;
}

export type Group = "weapon" | "vitality" | "spirit" | "target" | "other";

export interface Stat {
  key: string;
  label: string;
  group: Group;
  /** Infinite values arrive as null in JSON. */
  value: number | null;
  unit: string;
  formula: string;
  terms: Term[];
}

export interface ScaledProp {
  key: string;
  label: string;
  value: number;
  unit: string;
  formula: string;
  vs_target: number | null;
  note: string | null;
}

export interface AbilitySheet {
  class_name: string;
  name: string;
  icon: string;
  tier: number;
  max_tier: number;
  props: ScaledProp[];
  imbued: string[];
  slot_class: string;
  /** The game's own description of the ability and its one-line summary. */
  description: string;
  quip: string;
  /** What each upgrade tier changes, in tier order. */
  upgrade_notes: string[];
}

export interface SuggestedBuild {
  /** The playstyle's key and name. */
  key: string;
  name: string;
  goal: string;
  /** Every item in the order it was bought, sold ones included. */
  items: {
    item: string;
    name: string;
    icon: string;
    category: Category;
    cost: number;
    /** Has to be used to do its main thing; used once in the rotation. */
    active: boolean;
    /** Part of what it gives needs a condition: how much of a fight that part is counted for, percent. */
    conditional: number | null;
    description: string;
    stage: number;
    share: number;
    sold: boolean;
    upgraded: boolean;
  }[];
  /** The stages of the match the build was put together in; damage is per window. */
  stages: { name: string; souls: number; max_cost: number; min_cost: number; spent: number; sold: string[]; damage: number[]; effective_health: number }[];
  /** What the build ends with, in the order it was bought. */
  purchases: string[];
  spent: number;
  budget: number;
  /** Damage in every window, without items and with the build. */
  damage_before: number[];
  damage_after: number[];
  effective_health_before: number;
  effective_health_after: number;
}

export interface Suggestions {
  /** The damage windows by name, in the order every damage list uses. */
  windows: string[];
  /** What the hero does in each window without items. */
  bare: number[];
  ability_share: number;
  /** The souls each stage ends at, and how many matches they were read from (0: built-in defaults). */
  stage_souls: { lane: number; mid: number; late: number; matches: number; players: number };
  playstyles: { key: string; name: string; goal: string }[];
  builds: SuggestedBuild[];
}

export interface Step {
  item: string;
  name: string;
  paid: number;
  total_spent: number;
}

export interface Sheet {
  hero: string;
  level: number;
  boons: number;
  souls: number;
  spent: number;
  spent_weapon: number;
  spent_vitality: number;
  spent_spirit: number;
  ability_points: number;
  ability_points_used: number;
  slots_used: number;
  slot_limit: number;
  owned: string[];
  steps: Step[];
  errors: string[];
  stats: Stat[];
  abilities: AbilitySheet[];
  item_effects: { item: string; name: string; props: ScaledProp[] }[];
}

export interface Ranked {
  item: string;
  name: string;
  category: Category;
  cost: number;
  paid: number;
  delta: number;
  delta_pct: number;
  per_1k: number;
}

export type Action =
  | { kind: "shoot"; seconds: number }
  | { kind: "melee"; heavy: boolean }
  | { kind: "ability"; index: number; duration: number | null; hits: number | null }
  | { kind: "item"; item: string }
  | { kind: "condition"; item: string; count: number | null }
  | { kind: "wait"; seconds: number }
  | { kind: "parry" }
  | { kind: "enemy_item"; item: string };

export interface Combo {
  actions: Action[];
  headshot_rate: number;
  /** Own health at the start of the combo, % of max. */
  own_health: number;
  /** An enemy hero with its items as the target; null uses the build's target. */
  enemy: Build | null;
  zone: Zone;
}

/** Map objects around a combo's fight. */
export interface Zone {
  rift: boolean;
  minute: number;
  own_souls: number;
  enemy_souls: number;
  enemy_walker: boolean;
  own_walker: boolean;
}

export const EMPTY_ZONE: Zone = { rift: false, minute: 25, own_souls: 100_000, enemy_souls: 90_000, enemy_walker: false, own_walker: false };

export type DamageKind = "bullet" | "spirit" | "melee" | "pure";

/** An item that finishes heroes the combo leaves alive. */
export interface Closer {
  item: string;
  name: string;
  icon: string;
  category: Category;
  paid: number;
  kills: number;
}

/** What the combo does to a hero at a minute. */
export interface KillCell {
  health: number;
  bullet_resist: number;
  spirit_resist: number;
  left: number;
  kill_time: number | null;
  /** The cheapest item that finishes the hero. */
  closer: Closer | null;
}

export interface KillRow {
  hero_id: number;
  hero: string;
  name: string;
  icon: string;
  /** One per stage. */
  cells: KillCell[];
}

/** The combo against every hero at minutes 10, 20 and 30. */
export interface KillChart {
  matches: number;
  stages: { minute: number; souls: number; items: string[]; tiers: number[]; kills: number; closers: Closer[] }[];
  heroes: KillRow[];
}

/** An item that keeps the player alive. */
export interface Saver {
  item: string;
  name: string;
  icon: string;
  category: Category;
  /** Nothing for an active item of the build itself, used as the fight starts. */
  paid: number;
  owned: boolean;
  /** How many heroes no longer kill the player in time. */
  saves: number;
}

/** A hero at a minute and what its all-in does to the player. */
export interface ThreatCell {
  souls: number;
  /** The items it usually has by then, as `class_name`s. */
  items: string[];
  kill_time: number | null;
  in_time: boolean;
  left: number;
  hits: { name: string; amount: number }[];
  gun_share: number;
  /** For a hero that kills in time, the cheapest item that stops it. */
  saver: Saver | null;
}

export interface ThreatRow {
  hero_id: number;
  hero: string;
  name: string;
  icon: string;
  /** One per stage. */
  cells: ThreatCell[];
}

/** Every hero with its usual build going all in on the player at minutes 10, 20 and 30. */
export interface Threats {
  matches: number;
  /** A kill counts within this many seconds. */
  seconds: number;
  stages: { minute: number; souls: number; items: string[]; tiers: number[]; health: number; bullet_resist: number; spirit_resist: number; killers: number; savers: Saver[] }[];
  heroes: ThreatRow[];
}

export interface ComboResult {
  total: number;
  duration: number;
  full_duration: number;
  dps: number;
  target_health: number;
  target: { health: number; bullet_resist: number; spirit_resist: number; hero: string | null; notes: string[]; items: string[] };
  kill_time: number | null;
  sources: { source: string; kind: DamageKind; damage: number }[];
  events: { time: number; source: string; detail: string; damage: number | null; heal: number | null }[];
  abilities: { name: string; castable: boolean; lines: string[] }[];
  passives: string[];
  usable_items: { item: string; name: string; description: string; condition: boolean; max_count: number | null; unit: string }[];
  enemy_items: { item: string; name: string; description: string }[];
  absorbed: number;
  unsupported: string[];
  healing: number;
  heal_sources: { source: string; amount: number }[];
  own_max_health: number;
  own_health_start: number;
  own_health_end: number;
}

export interface OrderStep {
  index: number;
  ability: string;
  icon: string;
  tier: number;
  ap: number;
  total_ap: number;
  level: number;
  souls: number;
  gain_pct: number;
  upgrade: string;
}

export interface OrderReport {
  order: { steps: OrderStep[]; note: string };
  popular: { steps: [number, number][]; matches: number; win_pct: number }[];
  rank: string;
}

export interface DeathTrend {
  matches: number;
  deaths: number;
  bullet_share: number;
  killers: [string, number, number][];
  solo_kills: number;
  fixes: [DeathFix, number, number][];
  per_match: [number, string, number][];
  summary: string;
}

export interface LiveMatch {
  match_id: number;
  duration_s: number;
  brawl: boolean;
  hero: number;
  allies: number[];
  enemies: number[];
  /** The enemies in the player's lane, when known. */
  lane: number[];
  /** Everyone in the match, the player first. */
  players: LivePlayer[];
}

export interface LivePlayer {
  account_id: number;
  hero: number;
  ally: boolean;
  lane: number;
}

export interface Scout {
  account_id: number;
  name: string;
  avatar: string;
  ally: boolean;
  lane: number;
  hero: number;
  hero_name: string;
  rank: string;
  badge: number;
  hero_matches: number;
  hero_win_pct: number;
  hero_kda: [number, number, number];
  matches: number;
  win_pct: number;
  most_played: [string, number, number][];
  streak: number;
  party: string[];
  /** What to know about the player; `warn` when it is something to be wary of. */
  tags: { text: string; warn: boolean }[];
}

export interface ConsoleState {
  path: string;
  found: boolean;
  match_id: number | null;
  account_id: number | null;
  /** Matches the log shows created and then ended, oldest first. */
  finished: number[];
}

export interface ReplayStudy {
  deaths: {
    time: number;
    killer: string;
    health_start: number | null;
    hits: { at: number; until: number; hero: string; source: string; damage: number; hits: number; health_after: number }[];
    statuses: { at: number; hero: string; source: string; statuses: string[] }[];
    by_hero: [string, number, [string, number][]][];
    summary: string;
  }[];
  abilities: {
    ability: string;
    icon: string;
    casts: number;
    enemies_per_cast: number;
    usual: number | null;
    damage_per_cast: number;
    held_per_cast: number;
    verdict: string;
  }[];
}

export interface ItemTiming {
  item: string;
  name: string;
  icon: string;
  cost: number;
  bought_at: number;
  median_s: number;
  early_s: number;
  late_s: number;
  buyers: number;
  tone: string;
  minutes_off: number;
  /** Minutes the purchase was pushed back by items bought ahead of their time, and those items. */
  shift_min: number;
  shifted_by: string[];
  win_pp_then: number | null;
}

export interface ItemTimingReport {
  items: ItemTiming[];
  missing: { item: string; name: string; icon: string; cost: number; median_s: number; share: number }[];
  summary: string;
}

/** A finished match shared with the statistics service: whether its metadata and replay can now be read. */
export interface SharedMatch {
  match_id: number;
  metadata: boolean;
  replay: boolean;
}

export interface DraftReason {
  label: string;
  points: number;
  matches: number;
}

export interface DraftPick {
  hero_id: number;
  hero: string;
  name: string;
  icon: string;
  hero_type: string;
  edge: number;
  team_rate: number | null;
  base_rate: number;
  matches: number;
  strength: number;
  counter: number;
  lane: number;
  comfort: number;
  mine: [number, number] | null;
  reasons: DraftReason[];
}

export interface DraftReport {
  picks: DraftPick[];
  bans: { hero_id: number; name: string; icon: string; edge: number; ban_share: number; reasons: DraftReason[] }[];
  threats: { hero_id: number; name: string; icon: string; edge: number; reasons: DraftReason[] }[];
  team_rate: number | null;
  notes: string[];
  /** Every placed hero, and how each other hero fares with it (an ally) or against it (an enemy). */
  fits: DraftFocus[];
}

export interface DraftFit {
  hero_id: number;
  rate: number | null;
  matches: number;
  points: number;
}

export interface DraftFocus {
  hero_id: number;
  ally: boolean;
  fits: DraftFit[];
}

/** The modes of the game the tier lists are about. */
export type Mode = "normal" | "street_brawl";

export interface HeroTier {
  hero_id: number;
  hero: string;
  name: string;
  icon: string;
  hero_type: string;
  tier: string;
  matches: number;
  win_rate: number;
  ranked_rate: number;
  pick_rate: number;
  ban_share: number;
  kills: number;
  deaths: number;
  assists: number;
  net_worth: number;
  damage: number;
}

export interface PatchValue {
  label: string;
  from: number | null;
  to: number | null;
  postfix: string;
}

export interface PatchChange {
  kind: "hero" | "ability" | "item";
  class_name: string;
  name: string;
  icon: string;
  owner: string | null;
  /** The class name of the hero an ability belongs to. */
  hero: string | null;
  status: "changed" | "added" | "removed";
  values: PatchValue[];
}

export interface PatchNotes {
  from_version: number | null;
  to_version: number | null;
  from_fetched: number;
  to_fetched: number;
  changes: PatchChange[];
}

export interface DraftFitRow {
  hero_id: number;
  rate: number | null;
  matches: number;
  points: number;
}

export interface HeroPageReport {
  tier: HeroTier | null;
  against: DraftFitRow[];
  with: DraftFitRow[];
}

export interface ItemTier {
  item: string;
  name: string;
  icon: string;
  category: Category;
  cost: number;
  tier: string;
  matches: number;
  win_rate: number;
  ranked_rate: number;
  /** Points the ranked win rate is above its cost's average. */
  edge: number;
  pick_rate: number;
  buy_minute: number;
}

/** What buying an item does to the chance to win, next to what else its buyers could have bought at that moment. */
export interface ItemWorth {
  item: string;
  /** Matches won more in 100. */
  wins: number;
  tier: string;
  purchases: number;
}

/** What an item does for one buyer in a match, on average: amounts of health, and seconds added up over the enemies. */
export interface ItemEffects {
  item: string;
  /** The hero the numbers are for; null for all of them together. */
  hero_id: number | null;
  /** Players in the measured matches who bought it, and their percent of all, or of that hero's. */
  buyers: number;
  share: number;
  /** Minutes it is held. */
  minutes: number;
  /** Percent of its buyers who built it into a bigger item, and who sold it. */
  built: number;
  sold: number;
  healing: number;
  healing_allies: number;
  healing_cut: number;
  /** Its own damage to heroes, the part of it in kills, and its damage to everything else. */
  damage: number;
  damage_kills: number;
  damage_other: number;
  /** What its stats add to its owner's damage to heroes. */
  stats_gun: number;
  stats_spirit: number;
  stats_melee: number;
  blocked_bullets: number;
  blocked_spirit: number;
  blocked_any: number;
  blocked_allies: number;
  stun: number;
  silence: number;
  disarm: number;
  root: number;
  slow: number;
}

export interface EffectsReport {
  matches: number;
  /** Days of the first and the last match measured, like 2027-01-02. */
  from: string;
  to: string;
  items: ItemEffects[];
}

/** An ability upgrade: the ability's slot (0 to 3) and the tier it reaches (1 to 3). */
export type PointStep = [number, number];

/** An item of a build made in the game. What its author wrote is in `written` fields, kept as it is. */
export interface GameBuildItem {
  item: string;
  written_note: string;
  imbue: number | null;
  /** The author sells the ones with the highest number first; 0 for an item that is kept. */
  sell: number;
}

export interface GameBuildGroup {
  /** One of the game's own headings, or empty for the author's. */
  heading: "" | "lane" | "early" | "mid" | "late";
  written: string;
  written_note: string;
  optional: boolean;
  items: GameBuildItem[];
}

export interface GameBuildRecord {
  matches: number;
  players: number;
  win_rate: number;
  /** Points above the average of the hero's in-game builds, pulled toward it when there are few matches. */
  edge: number;
}

/** A build that a player made and shared inside the game. */
export interface GameBuild {
  id: number;
  version: number;
  hero_id: number;
  written: string;
  written_note: string;
  updated: number | null;
  groups: GameBuildGroup[];
  order: PointStep[];
  /** Items it lists that are no longer in the game. */
  gone: number;
  /** Null when too few matches with it are known. */
  record: GameBuildRecord | null;
}

export interface GameBuilds {
  /** Percent of the matches won with any in-game build of the hero, and how many those are. */
  average: number;
  matches: number;
  builds: GameBuild[];
}

/** An item that does badly on a hero and one of its kind and cost that does well, by the points each is over or under
 *  others of their cost. The build may list the other one as a choice. */
export interface ItemSwap {
  item: string;
  edge: number;
  other: string;
  other_edge: number;
  listed: boolean;
}

export interface GameBuildStudy {
  /** What its players do with its items; empty when too few matches are known. */
  used: { item: string; bought: number; kept: number; minute: number }[];
  /** Points each item's win rate on the hero is over others of its cost. */
  edges: Record<string, number>;
  swaps: ItemSwap[];
  build: Build;
  /** Items always bought but sold later: they are not in `build`. */
  sold: string[];
}

/** Where a hero's ability points win the most in Street Brawl. */
export interface BrawlPoints {
  rounds: PointStep[][];
  /** Ways to spend the first round's points, the best first; `usual` is the one most players take. */
  openings: { steps: PointStep[]; matches: number; win_rate: number; edge: number; usual: boolean }[];
}

export interface BrawlGuide {
  items: ItemTier[];
  points: BrawlPoints | null;
}

export interface BrawlPick {
  item: string;
  name: string;
  icon: string;
  category: Category;
  cost: number;
  /** Offered in its stronger version. */
  enhanced: boolean;
  /** Not picked: given for an item that another one was built from. */
  given: boolean;
}

/** A Street Brawl match round by round, with what each player took before each round. */
export interface BrawlRounds {
  rounds: { duration_s: number; winning_team: number }[];
  taken: [number, { picks: BrawlPick[]; points: PointStep[] }[]][];
}

export interface Versus {
  mine: number;
  average: number;
}

export interface Mastery {
  hero_id: number;
  hero: string;
  name: string;
  icon: string;
  matches: number;
  win_rate: Versus;
  kills: Versus;
  deaths: Versus;
  assists: Versus;
  souls: Versus;
  damage: Versus;
  last_hits: Versus;
  accuracy: Versus | null;
}

export interface MyHeroes {
  badge: number;
  min_badge: number;
  max_badge: number | null;
  heroes: Mastery[];
}

export interface LaneEnemy {
  hero_id: number;
  name: string;
  icon: string;
  lane: DraftFitRow;
  overall: DraftFitRow;
  /** Win rate points it gains in long matches over short ones. */
  late: number | null;
  /** The best item against it for each stage of the match, the cheapest first. */
  counters: CounterItem[];
}

/** An item that wins more against a hero than others of its price. */
export interface CounterItem {
  item: string;
  name: string;
  icon: string;
  category: string;
  cost: number;
  /** How many times as often as usual it is bought against the hero. */
  bought: number;
  win_pp: number;
}

export interface AdviceMove {
  kind: "buy" | "upgrade" | "swap";
  sell: string | null;
  sell_name: string | null;
  sell_icon: string | null;
  refund: number;
  removes: string[];
  buy: string;
  buy_name: string;
  buy_icon: string;
  paid: number;
  net_cost: number;
  gain: number;
  imbue: number | null;
}

export interface Advice {
  style: string;
  free_souls: number;
  slots_used: number;
  slot_limit: number;
  buys: AdviceMove[];
  upgrades: AdviceMove[];
  swaps: AdviceMove[];
  worth: { item: string; name: string; icon: string; cost: number; loss: number }[];
}

/** A change to the player's build and what the killer's fight does to it then. */
export interface DeathFix {
  item: string;
  name: string;
  icon: string;
  cost: number;
  owned: boolean;
  health_taken: number;
  kill_time: number | null;
  /** With every slot taken, the item sold to make room for it. */
  replaces: string | null;
  /** `defense` or `offense`. */
  kind: string;
  /** Seconds more alive through the killer's fight. */
  seconds_gained: number;
  /** Seconds the player's own fight takes to kill the killer with the item. */
  my_time_to_kill: number;
  /** The player kills the killer first with it. */
  wins_duel: boolean;
}

export interface DeathStudy {
  time: number;
  killer_slot: number;
  killer_hero: string;
  time_to_kill: number;
  my_items: string[];
  killer_items: string[];
  window_from: number;
  window_to: number;
  taken: { name: string; amount: number }[];
  bullet_share: number;
  fight_damage: number;
  my_health: number;
  health_taken: number;
  kill_time: number | null;
  fight_bullet_share: number;
  /** The duel, seconds: the killer's fight to kill the player, and the player's to kill the killer. */
  their_time_to_kill: number;
  my_time_to_kill: number;
  fixes: DeathFix[];
  verdict: string;
}

export interface DeathAnalysis {
  slot: number;
  hero: string;
  deaths: DeathStudy[];
  bullet_share: number;
  killers: [string, number][];
  fixes: [DeathFix, number][];
  summary: string;
}

export const api = {
  getData: () => call<GameData>("get_data"),
  /** Gets the game data again when the game has a newer version, or in any case with `force`. */
  refreshData: (force: boolean) => call<GameData>("refresh_data", { force }),
  compute: (build: Build) => call<Sheet>("compute", { build }),
  powerCurve: (builds: Build[]) => call<(PowerPoint | null)[]>("power_curve", { builds }),
  farmReport: (build: Build, minute: number) => call<FarmReport>("farm_report", { build, minute }),
  // Builds are read at the ranks set for them.
  popularBuild: (heroId: number) => call<PopularReport>("popular_build", { heroId, ...rankRange(SETTINGS.buildBadge, SETTINGS.buildMaxBadge) }),
  masterBuild: (myHero: string, allies: number[], enemies: number[], lane: number[], focus: string, damage: string, bought: [string, number][] | null) =>
    call<MasterReport>("master_build", { myHero, allies, enemies, lane, focus, damage, bought, ...rankRange(SETTINGS.buildBadge, SETTINGS.buildMaxBadge) }),
  riftComeback: (minute: number, ownSouls: number, enemySouls: number) =>
    call<RiftComeback>("rift_comeback", { minute, ownSouls, enemySouls }),
  suggestBuilds: (build: Build, styles: string[]) => call<Suggestions>("suggest_builds", { build, styles }),
  rankNext: (build: Build, metric: string, conditional: boolean) =>
    call<Ranked[]>("rank_next", { build, metric, conditional }),
  draftPicks: (allies: number[], enemies: number[], lane: number[], banned: number[], badge: number, maxBadge: number | null, accountId: string | null) =>
    call<DraftReport>("draft_picks", { allies, enemies, lane, banned, badge, maxBadge, accountId }),
  patchNotes: () => call<PatchNotes | null>("patch_notes"),
  myHeroes: (mode: Mode, accountId: string, badge: number, maxBadge: number | null) => call<MyHeroes>("my_heroes", { mode, accountId, badge, maxBadge }),
  laneNote: (heroId: number, lane: number[], badge: number, maxBadge: number | null) => call<LaneEnemy[]>("lane_note", { heroId, lane, badge, maxBadge }),
  playedHeroes: (accountId: string) => call<string[]>("played_heroes", { accountId }),
  exportBackup: (settings: Record<string, string>, includeMatches: boolean) => translated(saveBackup(settings, includeMatches)),
  importBackup: (content: string) => call<{ settings: Record<string, string>; builds: number; matches: number }>("import_backup", { content }),
  heroPage: (mode: Mode, heroId: number, badge: number, maxBadge: number | null) => call<HeroPageReport>("hero_page", { mode, heroId, badge, maxBadge }),
  /** The items that win more against a hero than others of their price, the best first. */
  heroCounters: (mode: Mode, heroId: number, badge: number, maxBadge: number | null) => call<CounterItem[]>("hero_counters", { mode, heroId, badge, maxBadge }),
  itemTiers: (mode: Mode, badge: number, maxBadge: number | null, heroId: number | null) => call<ItemTier[]>("item_tiers", { mode, badge, maxBadge, heroId }),
  /** What each item does to the chance to win in 6v6; the statistics service knows it for no other mode. */
  itemWorth: (badge: number, maxBadge: number | null, heroId: number | null) => call<ItemWorth[]>("item_worth", { badge, maxBadge, heroId }),
  itemEffects: (mode: Mode, heroId: number | null) => call<EffectsReport>("item_effects", { mode, heroId }),
  /** What one item does on each hero that buys it, the most frequent buyers first. */
  itemHeroes: (mode: Mode, item: string) => call<ItemEffects[]>("item_heroes", { mode, item }),
  /** In-game builds of a hero: the most played and most winning ones, or the ones with the text in their name. */
  gameBuilds: (heroId: number, search: string, badge: number, maxBadge: number | null) => call<GameBuilds>("game_builds", { heroId, search, badge, maxBadge }),
  gameBuildStudy: (heroId: number, buildId: number, badge: number, maxBadge: number | null) => call<GameBuildStudy>("game_build_study", { heroId, buildId, badge, maxBadge }),
  heroTiers: (mode: Mode, badge: number, maxBadge: number | null) => call<HeroTier[]>("hero_tiers", { mode, badge, maxBadge }),
  brawlGuide: (heroId: number) => call<BrawlGuide>("brawl_guide", { heroId }),
  abilityOrder: (build: Build) => call<OrderReport>("ability_order", { build }),
  deathTrend: (accountId: string, count: number, hero: number | null) => call<DeathTrend>("death_trend", { accountId, count, hero }),
  consoleMatch: () => call<ConsoleState>("console_match"),
  shareMatch: (matchId: number) => call<SharedMatch>("share_match", { matchId }),
  openToOthers: (matchId: number) => call<boolean>("open_to_others", { matchId }),
  itemTiming: (matchId: number, slot: number) => call<ItemTimingReport>("item_timing", { matchId, slot }),
  replayStudy: (matchId: number, slot: number) => call<ReplayStudy>("replay_study", { matchId, slot }),
  matchReview: (matchId: number, slot: number) => call<MatchReview>("match_review", { matchId, slot }),
  topHabits: (matchId: number, slot: number) => call<Habits>("top_habits", { matchId, slot }),
  heroAverage: (matchId: number, slot: number) => call<VersusAverage | null>("hero_average", { matchId, slot }),
  matchTeams: (matchId: number, accountId: string) => call<LiveMatch>("match_teams", { matchId, accountId }),
  scoutLobby: (players: LivePlayer[]) => call<Scout[]>("scout_lobby", { players }),
  adviseBuild: (build: Build, style: string) => call<Advice>("advise_build", { build, style }),
  simulateCombo: (build: Build, combo: Combo) => call<ComboResult>("simulate_combo", { build, combo }),
  comboKills: (build: Build, combo: Combo, closers: boolean) => call<KillChart>("combo_kills", { build, combo, closers }),
  buildThreats: (build: Build, savers: boolean) => call<Threats>("build_threats", { build, savers }),
  saveBuild: (name: string, build: Build) => call<void>("save_build", { name, build }),
  listBuilds: () => command<string[]>("list_builds"),
  loadBuild: (name: string) => command<Build>("load_build", { name }),
  deleteBuild: (name: string) => call<void>("delete_build", { name }),
  fetchMatch: (matchId: number) => call<MatchReport>("fetch_match", { matchId }),
  deathAnalysis: (matchId: number, slot: number) => call<DeathAnalysis>("death_analysis", { matchId, slot }),
  matchHistory: (accountId: string) => call<HistoryEntry[]>("match_history", { accountId }),
  shareCachedSalts: () => call<number>("share_cached_salts"),
  itemPayoff: (matchId: number, slot: number) => call<ItemPayoff[]>("item_payoff", { matchId, slot }),
  matchOrder: (matchId: number, slot: number) => call<OrderCompare | null>("match_order", { matchId, slot }),
  sessionReport: (accountId: string) => call<SessionReport>("session_report", { accountId, utcOffsetS: -new Date().getTimezoneOffset() * 60 }),
  yearReport: (accountId: string, year: number | null) => call<YearReport>("year_report", { accountId, year, utcOffsetS: -new Date().getTimezoneOffset() * 60 }),
  metaShift: (mode: Mode, patch: number | null, badge: number, maxBadge: number | null) => call<MetaReport>("meta_shift", { mode, patch, badge, maxBadge }),
  shareHistory: (accountId: string) => call<HistoryShare>("share_history", { accountId }),
  findLocalMatches: () => call<LocalScan>("find_local_matches"),
  heroFits: (accountId: string, badge: number, maxBadge: number | null) => call<FitsReport>("hero_fits", { accountId, badge, maxBadge }),
  growth: (accountId: string) => call<Growth>("growth", { accountId }),
  recentReview: (accountId: string, count: number, hero: number | null, against: string) =>
    call<RecentReport>("recent_review", { accountId, count, hero, against }),
  ownItems: (accountId: string, hero: number | null, against: string) => call<OwnItemsReport>("own_items", { accountId, hero, against }),
  heroNote: (accountId: string, heroId: number) => call<HeroNote | null>("hero_note", { accountId, heroId }),
  lessonHabits: (accountId: string, except: number) => call<LessonHabits>("lesson_habits", { accountId, except }),
};

/** A number as the language writes it, with a true minus sign and never "-0". */
export function fmt(v: number | null | undefined, digits = 2): string {
  if (v === null || v === undefined || !Number.isFinite(v)) return "∞";
  const text = v.toLocaleString(LOCALE, { maximumFractionDigits: digits });
  return text === "-0" ? "0" : text.replace("-", "−");
}

/** Souls in thousands: "12.4k". */
export const thousands = (souls: number, digits = 1): string => withUnit(fmt(souls / 1000, digits), "k");

/** A difference with its sign: "+12", "−3", and "±0" when rounding leaves nothing of it. */
export function signed(v: number, digits = 0): string {
  const size = fmt(Math.abs(v), digits);
  return (size === "0" ? "±" : v > 0 ? "+" : "−") + size;
}

export const CATEGORY_LABEL: Record<Category, string> = {
  weapon: "Weapon",
  vitality: "Vitality",
  spirit: "Spirit",
};

export interface MatchSample {
  time: number;
  level: number;
  net_worth: number;
  kills: number;
  deaths: number;
  assists: number;
  hero_damage: number;
  damage_taken: number;
  healing: number;
  objective_damage: number;
  creep_damage: number;
  neutral_damage: number;
  mitigated: number;
  last_hits: number;
  denies: number;
  souls: { name: string; amount: number }[];
  game_health: number;
  game_spirit: number;
  game_weapon: number;
  calc_health: number | null;
  calc_spirit: number | null;
  calc_weapon: number | null;
  /** The calculator's resists for the build at this moment, percent. */
  bullet_resist: number;
  spirit_resist: number;
  build: Build;
}

export interface MatchPlayer {
  slot: number;
  account_id: number;
  /** Steam name; empty when it could not be looked up. */
  player_name: string;
  team: number;
  won: boolean;
  hero: string;
  hero_name: string;
  hero_icon: string;
  /** Frontliner, Support, Assassin, Marksman or Caster, and what decided it. */
  role: string;
  role_why: string;
  kills: number;
  deaths: number;
  assists: number;
  net_worth: number;
  level: number;
  last_hits: number;
  denies: number;
  hero_damage: number;
  damage_taken: number;
  healing: number;
  objective_damage: number;
  creep_damage: number;
  neutral_damage: number;
  mitigated: number;
  game_mvp_rank: number | null;
  /** Rank badge (tier × 10 + subrank, 0 unknown); `match` when the match records it, `now` for the current rank. */
  badge: number;
  badge_from: "" | "match" | "now";
  macro_stats: { name: string; amount: number }[];
  souls: { name: string; amount: number }[];
  kills_at: { time: number; other: number }[];
  deaths_at: { time: number; other: number }[];
  heal_prevented: number;
  self_healing: number;
  teammate_support: number;
  close_calls: number;
  revives_at: number[];
  late_fights_skipped: number;
  objectives_taken: { time: number; name: string }[];
  fights_won: number;
  fights_lost: number;
  first_deaths: number;
  /** Against the lane opponents in the laning phase. */
  lane_damage_dealt: number;
  lane_damage_taken: number;
  lane_kills_on: number;
  lane_deaths_to: number;
  roams: { start: number; seconds: number; lane: number; name: string; enemy_deaths: number; kills: number; died: boolean }[];
  /** Clearly won team fights the team took nothing from, after which this player went to neutral camps. */
  wins_farmed: number;
  /** Mid boss kills the team went to that the player was alive for, and how many of those the player was at. */
  mid_boss_alive: number;
  mid_boss_present: number;
  lane_detail: LaneDetail;
  /** Titles for leading the match in something, good and bad. */
  titles: { name: string; what: string; value: string; tone: "good" | "bad" }[];
  /** The parts of the score the most points came from, and the ones the most were lost in. */
  strengths: { name: string; amount: number }[];
  gaps: { name: string; amount: number }[];
  /** Temporary power-ups picked up under the bridges, by kind, and the running count at every snapshot. */
  bridge_buffs: { name: string; amount: number }[];
  bridge_buffs_at: number[];
  /** Deaths outside a team fight with no teammate near, to several enemies or deep on the enemy's side. */
  caught_deaths: number;
  /** Deaths outside a team fight that left the team short for a fight or a mid boss. */
  costly_deaths: number;
  lane: number;
  /** Where the lane runs: West, Middle or East. Empty when the match doesn't say. */
  lane_name: string;
  lane_opponents: number[];
  lane_time: number;
  lane_souls: number;
  lane_souls_diff: number;
  lane_last_hits: number;
  lane_denies: number;
  lane_kills: number;
  lane_deaths: number;
  lane_hero_damage: number;
  last_hit_pct: number;
  trooper_last_hits: number;
  possible_last_hits: number;
  avg_unspent_souls: number;
  avg_unspent_ap: number;
  dead_seconds: number;
  souls_lost_on_death: number;
  time_split: { name: string; amount: number }[];
  fights_possible: number;
  fights_joined: number;
  fights_missed: number;
  insights: { tone: "good" | "bad" | "info"; title: string; text: string }[];
  /** When the match started calling for an item, and when it was bought. */
  build_timing: { tone: "good" | "bad" | "info"; need: string; needed_at: number | null; bought_at: number | null; item: string; text: string; credit: number | null; advice: BuildAdvice[]; spent_on: string[] }[];
  /** Why each item that answers enemies was bought: whom it was aimed at when it was bought. */
  item_reasons: { time: number; item: string; icon: string; lane: boolean; tone: "good" | "bad" | "info"; effect: string; text: string }[];
  /** How well the build answered the enemy team, percent; null when the match called for nothing. */
  counter_score: number | null;
  enabled: { source: string; effect: string; amplified: number; bonus: number; by_teammate: { name: string; amount: number }[]; needs: string }[];
  enabled_total: number;
  hero_shots: number;
  hero_hits: number;
  hero_headshots: number;
  purchases: { time: number; item: string; name: string; icon: string; category: Category; cost: number; sold_at: number | null }[];
  abilities: { time: number; index: number; name: string; icon: string; tier: number }[];
  timeline: MatchSample[];
  damage_sources: { name: string; amount: number }[];
  heal_sources: { name: string; amount: number }[];
  unknown_items: number;
  build: Build;
}

export interface MatchReport {
  /** Set for a Street Brawl match. */
  brawl: BrawlRounds | null;
  match_id: number;
  start_time: number;
  duration_s: number;
  winning_team: number;
  players: MatchPlayer[];
  objectives: {
    team: number;
    name: string;
    /** The lane it stands in: West, Middle or East. */
    lane: string | null;
    destroyed_at: number | null;
    /** Enemy players who were at it when it fell. */
    takers: number[];
    player_damage: number;
    trooper_damage: number;
    left: number | null;
    top: number | null;
  }[];
  mid_boss: MidBossKill[];
  deaths: MatchDeath[];
  lanes: MatchLane[];
  /** How likely each team was to win through the match; none for Street Brawl and for records with gaps. */
  chance: WinChances | null;
  /** The match in a few sentences. */
  story: { tone: "good" | "bad" | "info"; title: string; text: string }[];
  ranking: { slot: number; score: number; parts: { label: string; value: number; points: number; max_points: number }[] }[];
  fights: TeamFight[];
  duels: { from: number; to: number; damage: number; kills: number }[];
  map: {
    image: string;
    step: number;
    paths: { slot: number; points: { time: number; left: number; top: number }[] }[];
    deaths: { time: number; victim: number; killer: number; left: number; top: number }[];
    fights: { time: number; left: number; top: number }[];
    frame_step: number;
    /** Thousandths of the minimap, and health percent (0 while dead), every `frame_step` seconds. */
    frames: { slot: number; x: number[]; y: number[]; hp: number[] }[];
  };
  /** The three biggest things each player could have done better, as [slot, lessons]. */
  lessons: [number, { title: string; detail: string; points: number; section: string }[]][];
}

export interface PhaseHabits {
  seconds: number;
  /** Shares of `HABIT_KINDS`, 0-1. */
  time: number[];
  /** `HABIT_GRID` × `HABIT_GRID` shares of the seconds alive, own base at the bottom. */
  heat: number[];
  base: number;
  own_half: number;
  enemy_half: number;
  /** Not counted by the game in newer matches. */
  unspent: number | null;
  /** Souls a minute by `INCOME_KINDS`. */
  income: number[];
}

export interface Habits {
  /** Laning, mid game, late game, then the whole match. */
  phases: PhaseHabits[];
  matches: number;
}

export const HABIT_KINDS = ["Fighting heroes", "Troopers and objectives", "Neutral camps", "Moving", "In base", "Waiting", "Dead"];
export const HABIT_GRID = 24;
export const INCOME_KINDS = ["Heroes", "Lane troopers", "Neutral camps", "Objectives", "Boxes, statues and urns", "Other"];

export interface LaneFlow {
  opponents: number[];
  minutes: { minute: number; lost: number; their_lost: number; fighting: number; kills: number; deaths: number }[];
  marks: { time: number; souls: number; their_souls: number; last_hits: number; their_last_hits: number; dealt: number; taken: number }[];
  health: [number, number[]][];
  turn: [number, number, number] | null;
}

export interface MetaShiftRow {
  key: string;
  name: string;
  icon: string;
  category: string;
  cost: number;
  matches_before: number;
  matches_after: number;
  win_before: number;
  win_after: number;
  win_change: number;
  pick_before: number;
  pick_after: number;
  pick_change: number;
  clear: boolean;
}

export interface MetaReport {
  patches: { title: string; day: number }[];
  patch: { title: string; day: number };
  days_before: number;
  days_after: number;
  shift: { heroes: MetaShiftRow[]; items: MetaShiftRow[] };
}

export interface ItemPayoff {
  item: string;
  name: string;
  icon: string;
  category: string;
  cost: number;
  bought_at: number;
  sold_at: number | null;
  held_s: number;
  damage: number;
  healing: number;
  heal_prevented: number;
  enabled: number;
  total: number;
  /** Null for items that leave no record of their own. */
  per_1k: number | null;
  weak: boolean;
}

export interface OrderCompare {
  mine: { index: number; ability: string; icon: string; tier: number; time: number; same: boolean }[];
  top: [number, number][];
  top_matches: number;
  top_win_pct: number;
  shared: number;
  first_max_mine: number | null;
  first_max_top: number | null;
  names: string[];
  icons: string[];
}

export interface SessionGroup {
  label: string;
  matches: number;
  wins: number;
  win_pct: number;
  deaths: number;
  diff: number;
  clear: boolean;
}

export interface SessionReport {
  matches: number;
  sessions: number;
  win_pct: number;
  per_session: number;
  by_place: SessionGroup[];
  by_streak: SessionGroup[];
  by_hour: SessionGroup[];
}

/** A hero of the year: its matches as a group beside the others, with the hero's name as the label. */
export interface YearHero extends SessionGroup {
  hero_id: number;
  icon: string;
  souls_min: number;
  deaths_10: number;
  kda: number;
}

/** A year of a player's normal matches. */
export interface YearReport {
  year: number;
  /** Every year with matches, the newest first, and how many it has. */
  years: [number, number][];
  matches: number;
  win_pct: number;
  hours: number;
  /** Street Brawl matches, counted nowhere else. */
  brawl: number;
  first: number;
  last: number;
  /** The year before, when it had enough matches: how many, and the win rate. */
  before: [number, number] | null;
  /** Rank badges of the ranked matches. */
  ranks: { first: number; last: number; best: number } | null;
  /** January to December. */
  months: { matches: number; wins: number }[];
  /** The two halves of the matches on the heroes played in both; `at` is when the second one starts. */
  halves: { at: number; matches: number; heroes: number; changes: GrowthChange[] } | null;
  heroes: YearHero[];
  other_heroes: number;
  others: SessionGroup;
  by_hero: SessionGroup[];
  by_length: SessionGroup[];
  by_kind: [SessionGroup, SessionGroup][];
  by_place: SessionGroup[];
  by_streak: SessionGroup[];
  by_hour: SessionGroup[];
}

/** A stat of the player's on a hero against the average player of the rank: a share (0.12 is 12% more), or
 * points of win rate for `win_rate`. Fewer deaths reads as a negative share and good. */
export interface FitReason {
  stat: "win_rate" | "souls" | "damage" | "kills" | "assists" | "deaths" | "last_hits";
  value: number;
  good: boolean;
}

export interface Fit {
  hero_id: number;
  hero: string;
  name: string;
  icon: string;
  matches: number;
  win_rate: number;
  average_win_rate: number;
  score: number;
  reasons: FitReason[];
}

export interface TryHero {
  hero_id: number;
  hero: string;
  name: string;
  icon: string;
  win_rate: number;
  gun_pct: number;
  /** The player's best hero it plays like. */
  like: string;
}

export interface FitsReport {
  badge: number;
  min_badge: number;
  max_badge: number | null;
  fits: { best: Fit[]; weak: Fit[]; try_next: TryHero[]; min_matches: number };
  heroes: Mastery[];
}

export interface GrowthPoint {
  match_id: number;
  start_time: number;
  won: boolean;
  souls_min: number;
  deaths_10: number;
  kda: number;
  last_hits_min: number;
}

export type GrowthStat = "win_rate" | "souls_min" | "deaths_10" | "kda" | "last_hits_min";

/** The stats of the growth charts and the digits shown; translated where shown. */
export const GROWTH_STATS: [Exclude<GrowthStat, "win_rate">, string, number][] = [
  ["souls_min", "Souls a minute", 0],
  ["deaths_10", "Deaths per 10 minutes", 1],
  ["kda", "KDA", 1],
  ["last_hits_min", "Last hits a minute", 1],
];

/** A stat in older matches and in newer ones, and whether it moved by more than luck. */
export interface GrowthChange {
  stat: GrowthStat;
  before: number;
  after: number;
  better: boolean;
  clear: boolean;
}

export interface HeroGrowth {
  hero_id: number;
  hero: string;
  name: string;
  icon: string;
  /** Oldest first. */
  points: GrowthPoint[];
  trend: GrowthChange[];
}

export interface Growth {
  heroes: HeroGrowth[];
  days: number;
  min_matches: number;
}

export interface RecurringLesson {
  title: string;
  section: string;
  count: number;
  of: number;
  points: number;
  older: number;
  newer: number;
  seen: { match_id: number; start_time: number; hero_name: string; hero_icon: string; detail: string; points: number }[];
}

/** Shares of `HABIT_KINDS` in one minute, 0-1. */
export type MinuteShares = [number, number, number, number, number, number, number];

export interface Timeline {
  kinds: string[];
  mine: MinuteShares[];
  mine_matches: number[];
  top: MinuteShares[];
  top_players: number;
  top_matches: number;
  /** Phase 0 is the laning phase (to 10 minutes), 1 the mid game (to 20), 2 the late game; shares in percent. */
  notes: { phase: number; kind: number; mine: number; top: number }[];
}

export interface DeathMark {
  match_id: number;
  time: number;
  left: number;
  top: number;
  hero_icon: string;
  killer_name: string;
  killer_icon: string;
  in_fight: boolean;
  caught: boolean;
}

export interface DeathMap {
  image: string;
  deaths: DeathMark[];
  matches: number;
  by_phase: [number, number, number];
  by_half: [number, number, number];
  by_side: [number, number, number];
  in_fight: number;
  caught: number;
}

export interface UsualTiming {
  item: string;
  name: string;
  icon: string;
  cost: number;
  times: number;
  mine_s: number;
  top_s: number;
  early_s: number;
  late_s: number;
  raw_min: number;
  late_min: number;
  tone: "early" | "on time" | "late" | "very late";
}

export interface HeroTiming {
  hero: string;
  hero_name: string;
  hero_icon: string;
  matches: number;
  items: UsualTiming[];
  missing: { item: string; name: string; icon: string; cost: number; median_s: number; missed: number }[];
  big_late_min: number | null;
}

export interface RecentReport {
  matches: number;
  skipped: number;
  rows: MatchSummary[];
  lessons: RecurringLesson[];
  timeline: Timeline;
  deaths: DeathMap;
  timing: HeroTiming[];
  /** The heroes played often enough to be read on their own, the most played first. */
  played: { hero_id: number; name: string; icon: string; matches: number }[];
  /** The player's rank badge (0 unknown), and the ranks compared with, lowest and highest (null for top players). */
  badge: number;
  against: [number, number | null] | null;
}

/** How one side does with an item on a hero: matches with it, the percent of them won, the percent of all matches on
 *  the hero it is bought in, and when on average. */
export interface OwnItemSide {
  matches: number;
  win_rate: number;
  bought: number;
  minute: number;
}

export interface OwnItem {
  item: string;
  mine: OwnItemSide;
  others: OwnItemSide;
  /** Points it wins more than others of its cost on the hero, and how far the player's own matches moved that. */
  edge: number;
  own: number;
}

/** What the player buys on a hero beside what others of some ranks buy on it. */
export interface OwnItemsReport {
  /** `null` when the player hasn't played in those days; without items when there are too few matches on the hero. */
  items: {
    hero_id: number;
    mine: { matches: number; wins: number };
    others: { matches: number; wins: number };
    items: OwnItem[];
    works: string[];
    swaps: ItemSwap[];
    tries: string[];
  } | null;
  /** The heroes played in those days, the most played first. */
  played: RecentReport["played"];
  days: number;
  /** The fewest matches on a hero that say something. */
  enough: number;
  badge: number;
  against: RecentReport["against"];
}

/** What the player's own last matches on a hero say as the next one starts. */
export interface HeroNote {
  matches: number;
  wins: number;
  lesson: RecurringLesson | null;
  items: UsualTiming[];
}

/** How often each lesson came up in the matches before one, by its title. */
export interface LessonHabits {
  of: number;
  lessons: [string, number][];
}

export interface HistoryShare {
  checked: number;
  missing: number;
  shared: number[];
  failed: number[];
}

export interface MatchReview {
  habits: Habits;
  lane: LaneFlow;
}

export interface VersusAverage {
  matches: number;
  wins: number;
  rows: { label: string; this: number; average: number; higher_is_better: boolean }[];
}

export interface MatchSummary {
  /** The minute the first item of 3,200 souls or more was bought. */
  first_big_item_minute: number | null;
  match_id: number;
  start_time: number;
  duration_s: number;
  hero_name: string;
  hero_icon: string;
  won: boolean;
  kills: number;
  deaths: number;
  assists: number;
  net_worth: number;
  score: number;
  place: number;
  parts: { label: string; value: number; points: number; max_points: number }[];
  hero_damage: number;
  objective_damage: number;
  lane_souls_diff: number;
  last_hit_pct: number;
  fights_joined: number;
  fights_possible: number;
  late_fights_skipped: number;
  avg_unspent_souls: number;
  dead_seconds: number;
  enabled_total: number;
  role: string;
  /** Late-game team fights with the match even that the player stayed out of. */
  even_fights_skipped: number;
  caught_deaths: number;
  costly_deaths: number;
  /** Mid boss kills the player was alive for, and how many of those the player was at the pit for. */
  mid_boss_alive: number;
  mid_boss_present: number;
  counter_score: number | null;
  /** What the match called for that came very late or never, by name. */
  late_needs: string[];
  titles: string[];
  bad_titles: string[];
  lane_damage_dealt: number;
  lane_damage_taken: number;
  lane_kills_on: number;
  lane_deaths_to: number;
  roams: number;
  roams_paid: number;
  wins_farmed: number;
}

export interface FightSide {
  present: number[];
  absent: { slot: number; doing: string; distance: number; missed: boolean }[];
  dead: number[];
  deaths: number[];
}

/** A moment that moved the chance to win: a team fight, kills, a building, the mid boss. */
export interface WinMoment {
  start: number;
  end: number;
  /** Its place in the report's `fights` and `mid_boss`. */
  fight: number | null;
  boss: number | null;
  /** Slots of the players who died in it, by team. */
  deaths: [number[], number[]];
  /** Places in the report's `objectives` of what fell in it. */
  objectives: number[];
  /** The first team's chance before and after it, percent. */
  before: number;
  after: number;
}

export interface WinChances {
  /** Matches the chance was measured on. */
  matches: number;
  /** The first team's chance, percent. */
  points: { time: number; chance: number }[];
  /** The biggest change first. */
  moments: WinMoment[];
}

export interface TeamFight {
  start: number;
  end: number;
  sides: FightSide[];
  /** [destroying team, objective name] */
  objectives: [number, string][];
  late: boolean;
  kills: { time: number; victim: number; killer: number }[];
  /** Souls of the players present on each side when the fight started. */
  souls: number[];
  winner: number | null;
  /** A late-game fight with the match still in the balance. */
  even: boolean;
  /** Walkers each team still had, and each team's souls, when the fight started. */
  walkers: number[];
  team_souls: number[];
  /** What the winner made of a fight it clearly won; null without a clear winner. */
  follow: FightFollowUp | null;
}

export interface HistoryEntry {
  match_id: number;
  start_time: number;
  duration_s: number;
  hero_name: string;
  hero_icon: string;
  kills: number;
  deaths: number;
  assists: number;
  net_worth: number;
  won: boolean;
  brawl: boolean;
}

export interface LocalScan {
  folder: string;
  found: boolean;
  files: number;
  matches: { match_id: number; seen_at: number; has_replay: boolean; has_details: boolean }[];
}

/** A mid boss kill: who was at the pit and what the rejuvenator was turned into. */
export interface MidBossKill {
  time: number;
  team_killed: number;
  team_claimed: number;
  /** One team killed the boss, the other took the rejuvenator. */
  stolen: boolean;
  sides: FightSide[];
  /** Both teams had at least two players at the pit. */
  contested: boolean;
  late: boolean;
  even: boolean;
  walkers: number[];
  team_souls: number[];
  /** Seconds the rejuvenator lasted, and what happened in them. */
  window_s: number;
  taken: { time: number; name: string }[];
  lost: { time: number; name: string }[];
  kills: number[];
  lead_change: number;
}

/** An item that would have answered a need, with an estimate of what it would have changed. */
export interface BuildAdvice {
  item: string;
  icon: string;
  cost: number;
  effect: string;
  estimate: number | null;
  note: string;
}

/** One death: who was around, where it happened, and what the team then did without the player. */
export interface MatchDeath {
  time: number;
  slot: number;
  killer: number;
  enemies: number;
  allies: number;
  nearest_ally_m: number | null;
  /** Meters past the middle of the map toward the enemy base; negative on the own side. */
  depth_m: number;
  alone: boolean;
  deep: boolean;
  in_fight: boolean;
  /** In the player's own lane while it was still being laned. */
  in_lane: boolean;
  caught: boolean;
  cost: string[];
  left: number;
  top: number;
}

/** A lane: who played it and how the laning phase went between the two sides. */
export interface MatchLane {
  lane: number;
  /** West, Middle or East on the minimap. */
  name: string;
  sides: {
    players: number[];
    souls: number;
    last_hits: number;
    denies: number;
    kills: number;
    damage: number;
    guardian_lost_at: number | null;
    guardian_first_hit: number | null;
    guardian_player_damage: number;
    guardian_trooper_damage: number;
    souls_at: number[];
  }[];
  winner: number | null;
}

/** The time right after a team fight one team clearly won. */
export interface FightFollowUp {
  window_s: number;
  lead: number;
  taken: string[];
  boss: boolean;
  farming: number[];
}

/** One player's laning phase in numbers, from the game's snapshots up to 9:00. */
export interface LaneDetail {
  souls_at: number[];
  trooper_last_hits: number;
  possible_last_hits: number;
  denies: number;
  deny_souls: number;
  kills: number;
  deaths: number;
  assists: number;
  hero_damage: number;
  damage_taken: number;
  healing: number;
  guardian_damage: number;
  camp_kills: number;
  camp_souls: number;
  box_souls: number;
  statue_buffs: number;
  souls_lost_on_death: number;
  accuracy_pct: number;
}

/** The Unstable Rift's comeback bonus for the team behind in net worth. */
export interface RiftComeback {
  behind_pct: number;
  /** Share of the full bonus, 0-1: it is full at 15% behind. */
  scale: number;
  max_resist: number;
  /** Bullet, spirit and debuff resist the trailing team gets inside the rift. */
  resist: number;
  capture_trailing: number;
  capture_leading: number;
  troopers_if_trailing_wins: number;
  own_team_trails: boolean;
}

/** An item as players build it: how often it is bought and kept, and when. */
export interface PopularItem {
  item: string;
  name: string;
  icon: string;
  category: Category;
  cost: number;
  active: boolean;
  description: string;
  bought_pct: number;
  kept_pct: number;
  win_pct: number;
  buy_minute: number;
}

export interface PopularBuild {
  hero: string;
  hero_name: string;
  matches: number;
  core: PopularItem[];
  situational: PopularItem[];
}

export interface PopularReport {
  build: PopularBuild;
  days: number;
  /** The rank the numbers come from, e.g. Eternus. */
  rank: string;
}

export interface CounterAdvice {
  item: string;
  name: string;
  icon: string;
  category: Category;
  cost: number;
  active: boolean;
  description: string;
  /** What it does for its job, e.g. -35% healing on whoever it hits. */
  effect: string;
  score: number;
  reasons: string[];
  when: string;
  against: string[];
}

/** What an enemy hero brings, from its kit and its usual build. */
export interface EnemyProfile {
  hero: string;
  hero_name: string;
  weapon_pct: number;
  heals: string[];
  mobility: string[];
  lockdown: string[];
  resists: string[];
  flying: string[];
}

/** A job items do against the enemy team: why the team calls for it, and the best items for it by price. */
export interface RoleAdvice {
  key: string;
  title: string;
  need: string;
  weight: number;
  items: CounterAdvice[];
}

/** An item for a counter slot, with every job it does against the team. */
export interface CounterPick {
  advice: CounterAdvice;
  /** Already in the player's usual build. */
  in_core: boolean;
  jobs: string[];
}

/** One enemy: what it threatens and which planned item answers it, stage by stage. */
export interface HeroAnswer {
  hero: string;
  hero_name: string;
  in_lane: boolean;
  threats: string[];
  answers: string[];
}

/** The two counter items for one stage of the game. */
export interface CounterStage {
  key: string;
  title: string;
  note: string;
  picks: CounterPick[];
  alternatives: CounterPick[];
}

/** An item of the master build, with the three things it was weighed on. */
export interface MasterItem {
  item: string;
  name: string;
  icon: string;
  category: Category;
  cost: number;
  active: boolean;
  description: string;
  phase: number;
  paid: number;
  score: number;
  popular_pct: number;
  win_pct: number;
  win_pp: number;
  engine_pct: number;
  jobs: string[];
  notes: string[];
  sold: boolean;
  upgrades: string | null;
  upgraded: boolean;
  /** The ability it is imbued into. */
  imbued: string | null;
  /** Bought to answer the enemy team: one of the counter plan's picks. */
  counter: boolean;
  /** Its answer to the enemy team against the best answer at this point, percent. */
  answer_pct: number;
}

/** An item weighed in a phase and not bought. */
export interface Considered {
  item: string;
  name: string;
  icon: string;
  category: Category;
  cost: number;
  score: number;
  popular_pct: number;
  win_pct: number;
  win_pp: number;
  engine_pct: number;
  counter_pct: number;
  jobs: string[];
  notes: string[];
  left_out: boolean;
  /** What it would have cost on top of the build. */
  paid: number;
  /** Why it lost, in a sentence. */
  verdict: string;
}

export interface MasterPhase {
  key: string;
  title: string;
  souls_from: number;
  souls_to: number;
  sold: string[];
  considered: Considered[];
}

/** An item a player bought in a match, judged on the same terms as the master build's items. */
export interface JudgedItem {
  item: string;
  name: string;
  icon: string;
  category: Category;
  cost: number;
  active: boolean;
  description: string;
  phase: number;
  net_worth: number;
  popular_pct: number;
  win_pct: number;
  win_pp: number;
  jobs: string[];
  notes: string[];
  in_master: boolean;
}

/** A player of a match handed to the master builder: who played what, and what the player bought. */
export interface MatchPreset {
  /** Match and slot, so the same player is not built twice. */
  key: string;
  match_id: number;
  player_name: string;
  /** Hero class names. */
  hero: string;
  allies: string[];
  enemies: string[];
  lane: string[];
  net_worth: number;
  won: boolean;
  /** Every purchase with the player's net worth at the time. */
  bought: { item: string; net_worth: number; time: number }[];
}

export interface MasterBuild {
  hero: string;
  hero_name: string;
  focus: string;
  focus_name: string;
  style: string;
  phases: MasterPhase[];
  items: MasterItem[];
  purchases: string[];
  imbues: Record<string, number>;
  notes: string[];
  judged: JudgedItem[];
}

export interface MasterReport {
  master: MasterBuild;
  builds: PopularBuild[];
  plan: { enemies: EnemyProfile[]; roles: RoleAdvice[]; own_escape: string[];
    stages: CounterStage[];
    others: CounterPick[];
    allies: EnemyProfile[];
    heroes: HeroAnswer[];
    team: string[];
  };
  days: number;
  rank: string;
}

/** A build's strength at some souls. */
export interface PowerPoint {
  souls: number;
  /** Every ability and active item once and six seconds of shooting. */
  fight_damage: number;
  effective_health: number;
}

export interface CampFarm {
  name: string;
  health: number;
  souls: number;
  clear_seconds: number;
  souls_per_minute: number;
  available: boolean;
}

export interface FarmReport {
  minute: number;
  gun_dps: number;
  camps: CampFarm[];
  cultist_per_minute: number;
  notes: string[];
}
