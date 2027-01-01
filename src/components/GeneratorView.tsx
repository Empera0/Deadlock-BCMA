import { useEffect, useRef, useState } from "react";
import { api, Build, EMPTY_MAP, fmt, Hero, JudgedItem, LiveMatch, MasterBuild, MasterItem, MasterReport, MatchPreset, PopularItem, PopularReport, signed } from "../api";
import PowerCurve from "./PowerCurve";
import LobbyScout from "./LobbyScout";
import { clock } from "./MatchCharts";
import { WEB } from "#platform";
import { CONDEBUG_HELP, findLiveMatch, NOT_IN_BRAWL, savedAccount } from "../live";
import { usePhone, useTouch } from "../phone";
import { readSetting, SETTINGS, useSetting } from "../settings";
import SuggestPanel from "./SuggestPanel";
import ErrorNote from "./ErrorNote";
import RankRange from "./RankRange";
import { COLON, COMMA, LOCALE, SPACE, STOP, between, bracketed, inside, listed, percent, t, tn } from "../i18n";
import { startsLike } from "../engineText";

interface Props {
  heroes: Hero[];
  hero: Hero;
  build: Build;
  souls: number;
  /** A match player handed over from the match analysis. */
  preset: MatchPreset | null;
  /** When last asked to open on the Popular tab (0: never). */
  popularAt?: number;
  /** Loads a build into the builder, with the abilities imbued items go into, for a hero when it is not the builder's. */
  onUse: (purchases: string[], what: string, imbues?: Record<string, number>, hero?: string) => void;
  /** Opens the combo with the player's build at some souls against an enemy's usual build at the same souls. */
  onFight: (fight: Fight) => void;
}

export interface Fight {
  hero: string;
  purchases: string[];
  imbues: Record<string, number>;
  souls: number;
  tiers: number[];
  enemy: Build;
  what: string;
}

/** Ability upgrade tiers the master builder assumes in each phase. */
const PHASE_TIERS = [
  [0, 0, 0, 0],
  [1, 1, 1, 0],
  [2, 2, 1, 1],
  [3, 3, 3, 3],
];

const minute = (m: number) => clock(m * 60);

/** A small item tile with its numbers underneath. */
function Tile({ item, picked, onClick }: { item: PopularItem; picked?: boolean; onClick?: () => void }) {
  return (
    <button
      className={"gen-tile " + item.category + (picked ? " picked" : "")}
      onClick={onClick}
      title={`${item.name} · ${t("{n} souls", { n: fmt(item.cost) })}\n${t("Bought in {a}% of matches and kept to the end in {b}%. Wins {c}%, usually bought around {m}", { a: fmt(item.bought_pct, 0), b: fmt(item.kept_pct, 0), c: fmt(item.win_pct, 1), m: minute(item.buy_minute) })}${item.description ? "\n\n" + item.description : ""}`}
    >
      <img src={item.icon} alt="" loading="lazy" />
      {item.active && <em>{t("Active")}</em>}
      <span>{item.name}</span>
      <small>
        {percent(fmt(item.kept_pct, 0))} · {minute(item.buy_minute)}
      </small>
    </button>
  );
}

/** The build most players at a good rank go for with this hero, and the picks for the counter slot. */
function PopularPanel({ hero, onUse }: { hero: Hero; onUse: Props["onUse"] }) {
  const [report, setReport] = useState<PopularReport | null>(null);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const [counter, setCounter] = useState<string | null>(null);
  const [attempt, setAttempt] = useState(0);
  const [minBadge] = useSetting(SETTINGS.buildBadge);
  const [maxBadge] = useSetting(SETTINGS.buildMaxBadge);
  useEffect(() => {
    setBusy(true);
    setError("");
    setCounter(null);
    api
      .popularBuild(hero.id)
      .then(setReport)
      .catch((e) => {
        setReport(null);
        setError(String(e));
      })
      .finally(() => setBusy(false));
  }, [hero.id, attempt, minBadge, maxBadge]);

  if (busy) return <p className="muted">{t("Looking at what players build on {hero}…", { hero: hero.name })}</p>;
  if (error) return <ErrorNote error={error} onRetry={() => setAttempt((a) => a + 1)} />;
  if (!report) return null;
  const b = report.build;
  const picked = b.situational.find((s) => s.item === counter);
  return (
    <>
      <p className="muted">
        {t(
          "From {n} {hero} matches in {rank} lobbies over the last {days} days (community Deadlock API). The core is the 8 items most players buy and keep, in the order they buy them. Under each you see how often it's kept to the end and when it's bought.",
          { n: fmt(b.matches), hero: hero.name, days: report.days, rank: report.rank },
        )}
      </p>
      <div className="group">
        <h3>{t("Core build")}</h3>
        <div className="gen-tiles">
          {b.core.map((item) => (
            <Tile key={item.item} item={item} />
          ))}
        </div>
      </div>
      <div className="group">
        <h3>{t("Counter slot")}</h3>
        <p className="muted">
          {t(
            "Players change this slot to fit the enemy, so these show up often but not in most matches. Pick one to add it. The Master builder tab tells you which ones your match needs.",
          )}
        </p>
        <div className="gen-tiles">
          {b.situational.map((item) => (
            <Tile key={item.item} item={item} picked={item.item === counter} onClick={() => setCounter(counter === item.item ? null : item.item)} />
          ))}
        </div>
        {picked && <p className="gen-desc">{picked.description}</p>}
      </div>
      <button
        onClick={() =>
          onUse(
            [...b.core.map((c) => c.item), ...(counter ? [counter] : [])],
            picked ? t("Loaded the popular {hero} build with {item}", { hero: hero.name, item: picked.name }) : t("Loaded the popular {hero} build", { hero: hero.name }),
          )
        }
      >
        {picked ? t("Use this build with {item}", { item: picked.name }) : t("Use this build")}
      </button>
    </>
  );
}

/** The roles and damage the master builder can build for; translated where shown. */
export const FOCUSES: [string, string, string][] = [
  ["auto", "Auto", "Picked from the teams: tempo if a teammate already carries late, carry if not"],
  ["carry", "Carry", "Your own damage first: bigger items that scale into the late game"],
  ["tempo", "Tempo", "Power early in the mid game, so you can fight before their carries get strong"],
  ["support", "Support", "Items that answer their team and help yours"],
  ["frontline", "Frontline", "You stay alive up front while your carries deal the damage"],
];
/** What the role of this key is called on screen. */
export const focusName = (key: string): string => t(FOCUSES.find((f) => f[0] === key)?.[1] ?? key);
/** What it is about. */
const focusGoal = (key: string): string => t(FOCUSES.find((f) => f[0] === key)?.[2] ?? "");
/** The damage kinds; translated where shown. */
export const DAMAGES: [string, string][] = [
  ["auto", "Auto"],
  ["gun", "Gun"],
  ["spirit", "Spirit"],
  ["hybrid", "Hybrid"],
  ["melee", "Melee"],
];

/** How often the console log is read while watching, how long a failed team fetch waits, and how many tries a
 * match gets. */
const LIVE_CHECK_MS = 20_000;
const LIVE_RETRY_MS = 120_000;
const LIVE_TRIES = 3;

/** Both teams, the lane and the role: a full build for the player's hero, phase by phase. */
/** A small item tile for the comparison. */
function MiniItem({ item, cost }: { item: { name: string; icon: string; category: string; description: string }; cost: number }) {
  return (
    <span className={"mini-item " + item.category} title={`${item.name} · ${t("{n} souls", { n: fmt(cost) })}\n\n${item.description}`}>
      <img src={item.icon} alt="" />
      <span>
        <b>{item.name}</b>
        <small>{fmt(cost)}</small>
      </span>
    </span>
  );
}

/** Why the suggested item beats the one bought, in a few words each. */
/** How top players do with an item next to everything else they buy there. `named`: a sentence before this one has
 *  already said who "they" are. */
function winsWith(pp: number, named: boolean): string[] {
  const n = Math.round(Math.abs(pp));
  if (Math.abs(pp) < 1) return [];
  if (named)
    return [
      pp > 0
        ? tn(n, "They win {n} point more often with it than with other items", "They win {n} points more often with it than with other items")
        : tn(n, "They win {n} point less often with it than with other items", "They win {n} points less often with it than with other items"),
    ];
  return [
    pp > 0
      ? tn(n, "The few top players who buy it here win {n} point more often with it than with other items", "The few top players who buy it here win {n} points more often with it than with other items")
      : tn(n, "The few top players who buy it here win {n} point less often with it than with other items", "The few top players who buy it here win {n} points less often with it than with other items"),
  ];
}

function whyOut(j: JudgedItem): string[] {
  return [
    j.popular_pct >= 0.5 ? t("{n}% of top players buy it at this point", { n: fmt(j.popular_pct, 0) }) : t("Top players rarely buy it at this point"),
    ...winsWith(j.win_pp, true),
    ...j.notes.filter((n) => startsLike(n, "Your team has it") || startsLike(n, "Works within") || startsLike(n, "Harder")),
  ];
}

function whyIn(x: MasterItem, style: string): string[] {
  return [
    ...(x.popular_pct >= 0.5 ? [t("{n}% of top players buy it here", { n: fmt(x.popular_pct, 0) })] : []),
    ...winsWith(x.win_pp, x.popular_pct >= 0.5),
    ...(x.engine_pct >= 1 ? [t("Adds +{n}% to your {style} damage", { n: fmt(x.engine_pct, 0), style: t(style) })] : []),
    ...(x.jobs.length > 0 ? [itsJob(x.jobs)] : []),
  ];
}

/** What an item does against the enemy team: "Its job: cut their healing". */
function itsJob(jobs: string[]): string {
  return t("Its job: {jobs}", { jobs: jobs.map((j) => inside(j)).join(COMMA) });
}

/** The player's purchases in the match set against the master build, phase by phase: what to buy instead of what. */
function MatchComparison({ master, preset }: { master: MasterBuild; preset: MatchPreset }) {
  const bought = new Set(master.judged.map((j) => j.item));
  return (
    <div className="group compare-match">
      <h3>
        {t("Match {id}: {player}'s build next to the suggested one", { id: preset.match_id, player: preset.player_name })}{" "}
        <small className="muted">
          · {t("ended at {n} souls", { n: fmt(preset.net_worth) })} · {preset.won ? t("won") : t("lost")}
        </small>
      </h3>
      {master.phases.map((phase, i) => {
        const mine = master.judged.filter((j) => j.phase === i);
        const suggested = master.items.filter((x) => x.phase === i);
        const kept = mine.filter((j) => j.in_master);
        const extra = mine.filter((j) => !j.in_master);
        const missing = suggested.filter((x) => !bought.has(x.item)).sort((a, b) => b.score - a.score);
        // Each missing item takes the place of a bought one: the same kind first, then the closest price.
        const left = [...extra];
        const swaps: { out: JudgedItem; in: MasterItem }[] = [];
        const add: MasterItem[] = [];
        for (const m of missing) {
          if (left.length === 0) {
            add.push(m);
            continue;
          }
          const pool = left.some((j) => j.category === m.category) ? left.filter((j) => j.category === m.category) : left;
          const out = pool.reduce((a, b) => (Math.abs(b.cost - m.cost) < Math.abs(a.cost - m.cost) ? b : a));
          left.splice(left.indexOf(out), 1);
          swaps.push({ out, in: m });
        }
        const reached = preset.net_worth > phase.souls_from;
        return (
          <div key={phase.key} className="compare-phase">
            <div className="master-phase-head">
              <b>{phase.title}</b>
              <small>{t("{from}–{to} souls", { from: fmt(phase.souls_from), to: fmt(phase.souls_to) })}</small>
              {!reached && <small className="muted">{t("the match didn't get this far")}</small>}
            </div>
            {swaps.map((sw) => (
              <div key={sw.out.item + sw.in.item} className="swap">
                <MiniItem item={sw.out} cost={sw.out.cost} />
                <span className="swap-arrow">→</span>
                <MiniItem item={sw.in} cost={sw.in.cost} />
                <span className="swap-why">
                  <span className="out">
                    {sw.out.name + COLON}
                    {whyOut(sw.out).join(STOP + between(" ")) + STOP}
                  </span>
                  <span className="in">
                    {sw.in.name + COLON}
                    {(whyIn(sw.in, master.style).join(STOP + between(" ")) || t("It fits the build better")) + STOP}
                  </span>
                </span>
              </div>
            ))}
            {add.length > 0 && (
              <div className="compare-line">
                <small>{(reached ? t("Also buy") : t("Next")) + COLON}</small>
                {add.map((x) => (
                  <MiniItem key={x.item} item={x} cost={x.cost} />
                ))}
              </div>
            )}
            {left.length > 0 && (
              <div className="compare-line">
                <small>{t("Didn't need:")}</small>
                {left.map((j) => (
                  <span key={j.item} title={whyOut(j).join("\n")}>
                    <MiniItem item={j} cost={j.cost} />
                  </span>
                ))}
              </div>
            )}
            {kept.length > 0 && (
              <div className="compare-line good">
                <small>{t("Good picks:")}</small>
                {kept.map((j) => (
                  <MiniItem key={j.item} item={j} cost={j.cost} />
                ))}
              </div>
            )}
            {mine.length === 0 && suggested.length === 0 && <small className="muted">{t("Nothing in this phase.")}</small>}
          </div>
        );
      })}
    </div>
  );
}

function MasterPanel({
  heroes,
  hero,
  preset,
  onUse,
  onFight,
}: {
  heroes: Hero[];
  hero: Hero;
  preset: MatchPreset | null;
  onUse: Props["onUse"];
  onFight: Props["onFight"];
}) {
  const [fighting, setFighting] = useState("");
  // The enemy's usual build at some souls: its core items in the order they are bought, while the souls last.
  const fight = async (master: MasterBuild, phase: number, enemyId: number) => {
    const enemy = heroes.find((h) => h.id === enemyId);
    const p = master.phases[phase];
    if (!enemy || !p) return;
    setFighting(`${phase}-${enemyId}`);
    try {
      const report = await api.popularBuild(enemyId);
      let spent = 0;
      const purchases = report.build.core.filter((c) => (spent += c.cost) <= p.souls_to).map((c) => c.item);
      const tiers = PHASE_TIERS[phase] ?? [0, 0, 0, 0];
      const mine = master.items.filter((x) => x.phase <= phase && !x.sold).map((x) => x.item);
      onFight({
        hero: master.hero,
        purchases: mine,
        imbues: Object.fromEntries(Object.entries(master.imbues).filter(([k]) => mine.includes(k))),
        souls: p.souls_to,
        tiers,
        enemy: {
          hero: enemy.class_name,
          purchases,
          upto: null,
          souls: p.souls_to,
          active: [],
          ability_tiers: tiers,
          imbues: {},
          copied_ult: null,
          target: { health: 2000, bullet_resist: 0, spirit_resist: 0 },
          map: EMPTY_MAP,
        },
        what: t("Fighting {hero} at the end of {phase} ({n} souls each)", { hero: enemy.name, phase: p.title, n: fmt(p.souls_to) }),
      });
    } finally {
      setFighting("");
    }
  };
  // The defaults come from Settings; a change here holds for this screen only.
  const [focus, setFocus] = useState(() => readSetting(SETTINGS.masterFocus));
  const [damage, setDamage] = useState(() => readSetting(SETTINGS.masterDamage));
  const [enemies, setEnemies] = useState<number[]>([]);
  const [mine, setMine] = useState(hero.class_name);
  useEffect(() => {
    if (!preset) setMine(hero.class_name);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [hero.class_name]);
  const me = heroes.find((h) => h.class_name === mine) ?? hero;
  const [allies, setAllies] = useState<number[]>([]);
  const [lane, setLane] = useState<number[]>([]);
  // The same hero cannot be on both teams.
  useEffect(() => {
    setEnemies((on) => on.filter((id) => id !== me.id));
    setAllies((on) => on.filter((id) => id !== me.id));
  }, [me.id]);
  useEffect(() => setLane((on) => on.filter((id) => enemies.includes(id))), [enemies]);
  const [report, setReport] = useState<MasterReport | null>(null);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  // Click: enemy team. Right-click: your team. Fingers pick the team first. A hero moves from one team to the other.
  const phone = usePhone();
  const touch = useTouch();
  const [filling, setFilling] = useState<"allies" | "enemies">("enemies");
  const toggle = (id: number) => {
    if (id === me.id) return;
    setAllies((on) => on.filter((x) => x !== id));
    setEnemies((on) => (on.includes(id) ? on.filter((x) => x !== id) : on.length >= 6 ? on : [...on, id]));
  };
  const toggleAlly = (id: number) => {
    if (id === me.id) return;
    setEnemies((on) => on.filter((x) => x !== id));
    setAllies((on) => (on.includes(id) ? on.filter((x) => x !== id) : on.length >= 5 ? on : [...on, id]));
  };
  const toggleLane = (id: number) => setLane((on) => (on.includes(id) ? on.filter((x) => x !== id) : on.length >= 3 ? on : [...on, id]));
  // Playing a teammate: the old hero takes its place on the team.
  const playAs = (h: Hero) => {
    setAllies((on) => [...on.filter((x) => x !== h.id), me.id]);
    setMine(h.class_name);
  };
  const byId = (id: number) => heroes.find((h) => h.id === id);
  const run = (who: string, al: number[], en: number[], ln: number[]) => {
    setBusy(true);
    setError("");
    const bought = preset && preset.hero === who ? preset.bought.map((b) => [b.item, b.net_worth] as [string, number]) : null;
    api
      .masterBuild(who, al, en, ln, focus, damage, bought)
      .then(setReport)
      .catch((e) => setError(String(e)))
      .finally(() => setBusy(false));
  };
  const find = () => run(mine, allies, enemies, lane);
  // The player's match being played now, from the game's console log.
  const [liveNote, setLiveNote] = useState("");
  // The match the teams were last filled from, so a watched match is built once.
  const [liveId, setLiveId] = useState<number | null>(null);
  const [lastLive, setLastLive] = useState<LiveMatch | null>(null);
  const applyLive = (live: LiveMatch) => {
    const cls = heroes.find((h) => h.id === live.hero)?.class_name;
    if (!cls) throw new Error(t("Your hero isn't in your game data. Press Update data"));
    setLiveId(live.match_id);
    if (live.brawl) return setLiveNote(NOT_IN_BRAWL);
    setLastLive(live);
    setMine(cls);
    setAllies(live.allies);
    setEnemies(live.enemies);
    setLane(live.lane);
    setLiveNote(t(live.lane.length ? "Match {id} loaded: both teams and your lane." : "Match {id} loaded: both teams.", { id: live.match_id }));
    run(cls, live.allies, live.enemies, live.lane);
  };
  const [liveBusy, setLiveBusy] = useState(false);
  const loadLive = () => {
    setLiveBusy(true);
    setLiveNote(t("Looking for your match… The teams take about a minute the first time."));
    findLiveMatch()
      .then(applyLive)
      .catch((e) => setLiveNote(String(e instanceof Error ? e.message : e)))
      .finally(() => setLiveBusy(false));
  };
  // A match number typed by hand, for when the console log is not there.
  const [typedMatch, setTypedMatch] = useState("");
  const loadTyped = () => {
    const id = Number(typedMatch.trim());
    const account = savedAccount();
    if (!Number.isInteger(id) || id <= 0) return setLiveNote(t("Type the match number (digits only)."));
    if (!account) return setLiveNote(t("Add your Steam account ID in Settings first."));
    setLiveBusy(true);
    setLiveNote(t("Getting the teams of match {id}, about a minute…", { id }));
    api
      .matchTeams(id, account)
      .then(applyLive)
      .catch((e) => setLiveNote(String(e instanceof Error ? e.message : e)))
      .finally(() => setLiveBusy(false));
  };
  // Watching: while this screen is open, the game's console log is read every 20 seconds; a new match in it has
  // its teams fetched (about a minute), and is built for. A failed fetch is tried again after two minutes, at most
  // three times a match: the spectating service takes only a few matches an hour from one computer.
  const [watchSetting, setWatchSetting] = useSetting(SETTINGS.watchLive);
  const watching = !WEB && watchSetting === "1";
  const toggleWatch = (on: boolean) => setWatchSetting(on ? "1" : "0");
  const tries = useRef<{ match: number; count: number; next: number }>({ match: 0, count: 0, next: 0 });
  const pending = useRef(false);
  useEffect(() => {
    if (!watching) return;
    let stopped = false;
    const look = async () => {
      if (pending.current) return;
      const time = new Date().toLocaleTimeString(LOCALE, { hour: "2-digit", minute: "2-digit" });
      try {
        const c = await api.consoleMatch();
        if (stopped) return;
        if (!c.found) return setLiveNote(`${t("Watching, but the game's console log wasn't found.")} ${CONDEBUG_HELP}`);
        if (!c.match_id) return setLiveNote(t("Watching. You're not in a match yet (checked at {time}).", { time }));
        if (c.match_id === liveId) return;
        const tried = tries.current;
        if (tried.match !== c.match_id) tries.current = { match: c.match_id, count: 0, next: 0 };
        if (tries.current.count >= LIVE_TRIES || Date.now() < tries.current.next) return;
        const account = c.account_id ? String(c.account_id) : savedAccount();
        if (!account) return setLiveNote(t("Watching, but the console log doesn't say which account you're on. Add your Steam account ID in Settings."));
        pending.current = true;
        tries.current.count += 1;
        setLiveNote(t("Match {id} started. Getting the teams, about a minute…", { id: c.match_id }));
        try {
          const live = await api.matchTeams(c.match_id, account);
          if (!stopped) applyLive(live);
        } catch (e) {
          tries.current.next = Date.now() + LIVE_RETRY_MS;
          if (!stopped) {
            const left = LIVE_TRIES - tries.current.count;
            setLiveNote(`${t("Match {id}:", { id: c.match_id })} ${String(e instanceof Error ? e.message : e)} ${left > 0 ? t("Trying again in two minutes.") : t("Press the button to try once more.")}`);
          }
        } finally {
          pending.current = false;
        }
      } catch (e) {
        if (!stopped) setLiveNote(String(e instanceof Error ? e.message : e));
      }
    };
    look();
    const timer = setInterval(look, LIVE_CHECK_MS);
    return () => {
      stopped = true;
      clearInterval(timer);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [watching, liveId]);
  // A player handed over from a match: both teams, the lane, and a build to set the purchases against.
  useEffect(() => {
    if (!preset) return;
    const ids = (classes: string[]) => classes.map((c) => heroes.find((h) => h.class_name === c)?.id).filter((x): x is number => x !== undefined);
    const al = ids(preset.allies);
    const en = ids(preset.enemies);
    const ln = ids(preset.lane);
    setMine(preset.hero);
    setAllies(al);
    setEnemies(en);
    setLane(ln);
    run(preset.hero, al, en, ln);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [preset?.key]);

  return (
    <>
      <p className="muted">
        {touch ? t("Pick a team, then tap the heroes on it.") : t("Click a hero to put them on the enemy team, right-click to put them on yours.")}
        {SPACE}
        {t(
          "Mark the enemies in your lane and pick your role. Everyone else is assumed to build like top players do. Your build comes together in phases by souls: lane up to 6k, first rift to 15k, second rift to 25k, all boons to 40k. For every item it looks at three things: how many top players of your hero buy it then, what it adds to you, and what it answers on their team. What your teammates already bring counts for less.",
        )}
      </p>
      {touch && (
        <div className="segmented">
          {(["allies", "enemies"] as const).map((team) => (
            <button key={team} className={filling === team ? "on " + team : team} onClick={() => setFilling(team)}>
              {t(team === "allies" ? "Your team" : "Enemy team")}
            </button>
          ))}
        </div>
      )}
      <div className="enemy-grid">
        {heroes.map((h) => (
          <button
            key={h.id}
            className={
              "enemy-cell" + (enemies.includes(h.id) ? " on" : "") + (allies.includes(h.id) ? " ally" : "") + (h.id === me.id ? " mine" : "")
            }
            onClick={() => (touch && filling === "allies" ? toggleAlly : toggle)(h.id)}
            onContextMenu={(e) => {
              e.preventDefault();
              toggleAlly(h.id);
            }}
            title={h.id === me.id ? t("You play {hero}", { hero: h.name }) : t("{hero}: click for the enemy team, right-click for your team", { hero: h.name })}
          >
            <img src={h.icon} alt="" loading="lazy" />
            <span>{h.name}</span>
          </button>
        ))}
      </div>
      <div className="teams">
        <div className="team-row">
          <span className="team-label">{t("Your team")}</span>
          <span className="team-chip you" title={t("You")}>
            <img src={me.icon} alt="" />
            {me.name}
            <small>{t("you")}</small>
          </span>
          {allies.map((id) => {
            const h = byId(id);
            return (
              h && (
                <button key={id} className="team-chip" onClick={() => playAs(h)} title={t("Play {hero} instead", { hero: h.name })}>
                  <img src={h.icon} alt="" />
                  {h.name}
                </button>
              )
            );
          })}
          {allies.length === 0 && !touch && <small className="muted">{t("right-click heroes to add your teammates")}</small>}
        </div>
        <div className="team-row">
          <span className="team-label">{t("Enemy team")}</span>
          {enemies.map((id) => {
            const h = byId(id);
            return (
              h && (
                <button
                  key={id}
                  className={"team-chip enemy" + (lane.includes(id) ? " lane" : "")}
                  onClick={() => toggleLane(id)}
                  title={lane.includes(id) ? t("{hero} is in your lane", { hero: h.name }) : t("Mark {hero} as in your lane", { hero: h.name })}
                >
                  <img src={h.icon} alt="" />
                  {h.name}
                  {lane.includes(id) && <small>{t("lane")}</small>}
                </button>
              )
            );
          })}
          {enemies.length === 0 ? (
            !touch && <small className="muted">{t("click heroes to add the enemy team")}</small>
          ) : (
            lane.length === 0 && <small className="muted">{t("click the enemies in your lane")}</small>
          )}
        </div>
        <div className="team-row">
          <span className="team-label">{t("Your role")}</span>
          {FOCUSES.map(([key, name, goal]) => (
            <button key={key} className={"choice" + (focus === key ? " on" : "")} title={t(goal)} onClick={() => setFocus(key)}>
              {t(name)}
            </button>
          ))}
        </div>
        <div className="team-row">
          <span className="team-label">{t("Damage")}</span>
          {DAMAGES.map(([key, name]) => (
            <button key={key} className={"choice" + (damage === key ? " on" : "")} onClick={() => setDamage(key)}>
              {t(name)}
            </button>
          ))}
        </div>
        <div className="gen-actions">
          <button disabled={busy} onClick={find}>
            {busy ? t("Working…") : t("Build for {hero}", { hero: me.name })}
          </button>
          {!WEB && (
            <>
              <button className="ghost" disabled={busy || liveBusy} onClick={loadLive} title={t("Fills in both teams and your lane from the match you're in right now, using the game's console log (-condebug)")}>
                {t("Load my live match")}
              </button>
              <label className="check" title={t("While this screen is open, looks for a new match every 20 seconds and makes your build as soon as the teams are known")}>
                <input type="checkbox" checked={watching} onChange={(e) => toggleWatch(e.target.checked)} />
                {t("Watch for my match")}
              </label>
              <input
                className="match-number"
                placeholder={t("or match number")}
                value={typedMatch}
                onChange={(e) => setTypedMatch(e.target.value)}
                onKeyDown={(e) => e.key === "Enter" && loadTyped()}
                title={t("The match number, if there's no console log")}
              />
            </>
          )}
          {liveNote && <span className="muted">{liveNote}</span>}
        </div>
      </div>
      <ErrorNote error={error} onRetry={find} />
      {lastLive && <LobbyScout live={lastLive} heroes={heroes} />}

      {report && (
        <>
          {preset && report.master.hero === preset.hero && report.master.judged.length > 0 && <MatchComparison master={report.master} preset={preset} />}
          <div className="group master">
            <h3>
              {t("{hero} as {role}", { hero: report.master.hero_name, role: focusName(report.master.focus) })}{" "}
              <small className="muted">
                {focusGoal(report.master.focus)} · {t("{style} damage", { style: t(report.master.style) })}
              </small>
            </h3>
            {report.master.notes.map((n) => (
              <p key={n} className="muted team-note">
                {n + STOP}
              </p>
            ))}
            {report.master.phases.map((phase, i) => (
              <div key={phase.key} className="master-phase">
                <div className="master-phase-head">
                  <b>{phase.title}</b>
                  <small>{t("{from}–{to} souls", { from: fmt(phase.souls_from), to: fmt(phase.souls_to) })}</small>
                  {phase.sold.length > 0 && <small className="muted">{t("sells {items}", { items: listed(phase.sold) })}</small>}
                  {enemies.length > 0 && (
                    <span className="fight-row" title={t("Try this build in the combo against the enemy's usual build at the same souls")}>
                      <small className="muted">{t("fight")}</small>
                      {[...lane, ...enemies.filter((id) => !lane.includes(id))].map((id) => {
                        const h = byId(id);
                        return (
                          h && (
                            <button
                              key={id}
                              className="fight-btn"
                              disabled={fighting !== ""}
                              title={t("Combo against {hero}'s usual build at {n} souls", { hero: h.name, n: fmt(phase.souls_to) })}
                              onClick={() => fight(report.master, i, id)}
                            >
                              <img src={h.icon} alt={h.name} />
                            </button>
                          )
                        );
                      })}
                    </span>
                  )}
                </div>
                <div className="master-items">
                  {report.master.items
                    .filter((x) => x.phase === i)
                    .map((x) => (
                      <div
                        key={x.item}
                        className={"master-item " + x.category + (x.sold || x.upgraded ? " sold" : "") + (x.counter ? " counter" : "")}
                        title={`${x.name} · ${t("{n} souls", { n: fmt(x.cost) })}${x.paid < x.cost ? ` ${t("({n} if you upgrade)", { n: fmt(x.paid) })}` : ""}\n\n${x.description}${x.notes.length ? "\n\n" + x.notes.join("\n") : ""}`}
                      >
                        <img src={x.icon} alt="" loading="lazy" />
                        <div>
                          <b>
                            {x.name}{" "}
                            {x.counter && (
                              <em className="counter-tag" title={t("Bought to answer the enemy team")}>
                                {t("Counter")}
                              </em>
                            )}
                          </b>
                          <small>
                            {fmt(x.cost)}
                            {x.upgrades ? ` · ${t("{n} on top of {item}", { n: fmt(x.paid), item: x.upgrades })}` : ""}
                            {x.imbued ? ` · ${t("on {ability}", { ability: x.imbued })}` : ""}
                            {x.active ? ` · ${t("active")}` : ""}
                            {x.sold ? ` · ${t("sold later")}` : ""}
                            {x.upgraded ? ` · ${t("upgraded later")}` : ""}
                          </small>
                          <span className="master-why">
                            {x.popular_pct >= 0.5 && <i className="why-pop">{t("{n}% of top players", { n: fmt(x.popular_pct, 0) })}</i>}
                            {Math.abs(x.win_pp) >= 1 && (
                              <i className={x.win_pp > 0 ? "why-win" : "why-lose"} title={t("When top players buy it at this point, they win {n}% of those matches", { n: fmt(x.win_pct, 0) })}>
                                {t("win rate {n}", { n: signed(x.win_pp) })}
                              </i>
                            )}
                            {x.engine_pct >= 1 && <i className="why-engine">{t("+{n}% {style}", { n: fmt(x.engine_pct, 0), style: t(report.master.style) })}</i>}
                            {x.notes.some((n) => startsLike(n, "Your team has it")) && <i className="why-team">{t("team has it")}</i>}
                            {x.jobs.map((j) => (
                              <i key={j} className="why-job">
                                {j}
                              </i>
                            ))}
                          </span>
                        </div>
                      </div>
                    ))}
                </div>
                {phase.considered.length > 0 && (
                  <details className="considered" open={!phone}>
                    <summary>{t("Why not something else? The best items you don't buy here")}</summary>
                    <table className="match-table compare">
                      <thead>
                        <tr>
                          <th className="left">{t("Item")}</th>
                          <th title={t("How good the item is here: how popular it is, what it adds to you and what it answers on their team, weighed by your role")}>{t("Score")}</th>
                          <th title={t("How many of your hero's top players buy it at this point")}>{t("Top players")}</th>
                          <th title={t("How much more often they win with it than with everything else bought at this point, in points. With few matches it counts for less")}>{t("Wins")}</th>
                          <th title={t("What it adds to your own damage in a team fight. An area ability counts once for every enemy it hits, so range and radius items help too")}>{t("Your numbers")}</th>
                          <th title={t("How well it answers the enemy team, next to the best answer at this point")}>{t("Answer")}</th>
                          <th className="left">{t("Why")}</th>
                        </tr>
                      </thead>
                      <tbody>
                        {phase.considered.map((c) => (
                          <tr key={c.item} className={c.left_out ? "left-out" : ""}>
                            <td className="left">
                              <span className="other-item">
                                <img src={c.icon} alt="" />
                                <span>
                                  <b>{c.name}</b>
                                  <small className="muted">{fmt(c.cost)}</small>
                                </span>
                              </span>
                            </td>
                            <td>{c.score.toLocaleString(LOCALE, { minimumFractionDigits: 2, maximumFractionDigits: 2 })}</td>
                            <td>{percent(fmt(c.popular_pct, 0))}</td>
                            <td>{c.win_pct > 0 ? percent(fmt(c.win_pct, 0)) + bracketed(signed(c.win_pp, 1)) : "–"}</td>
                            <td>{percent(signed(c.engine_pct))}</td>
                            <td>{percent(fmt(c.counter_pct, 0))}</td>
                            <td className="left other-what">
                              <span className="verdict">{c.verdict + STOP}</span>
                              {c.jobs.length > 0 && <small>{itsJob(c.jobs)}</small>}
                            </td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  </details>
                )}
              </div>
            ))}
            <button
              onClick={() =>
                onUse(
                  report.master.purchases,
                  t("Loaded the master build for {hero} as {role}", { hero: report.master.hero_name, role: focusName(report.master.focus) }),
                  report.master.imbues,
                  report.master.hero,
                )
              }
            >
              {t("Use this build")}
            </button>
          </div>

          <PowerCurve master={report.master} />


          <div className="group">
            <h3>{t("One hero at a time")}</h3>
            {report.plan.team.map((line) => (
              <p key={line} className="muted team-note">
                {line + STOP}
              </p>
            ))}
            <table className="match-table compare hero-answers">
              <thead>
                <tr>
                  <th className="left">{t("Enemy")}</th>
                  <th className="left">{t("What they bring")}</th>
                  <th className="left">{t("Answered by")}</th>
                </tr>
              </thead>
              <tbody>
                {report.plan.heroes.map((h) => {
                  const icon = heroes.find((x) => x.class_name === h.hero)?.icon;
                  return (
                    <tr key={h.hero}>
                      <td className="left">
                        <span className="other-item">
                          {icon && <img src={icon} alt="" />}
                          <span>
                            <b>{h.hero_name}</b>
                            {h.in_lane && <small className="lane-tag">{t("in your lane")}</small>}
                          </span>
                        </span>
                      </td>
                      <td className="left">
                        <ul className="plain">
                          {h.threats.map((threat) => (
                            <li key={threat}>{threat}</li>
                          ))}
                        </ul>
                      </td>
                      <td className="left">
                        {h.answers.length > 0 ? (
                          <ul className="plain">
                            {h.answers.map((a) => (
                              <li key={a}>{a}</li>
                            ))}
                          </ul>
                        ) : (
                          <span className="muted">{t("Nothing above. Look at the other counter items")}</span>
                        )}
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>


          <details className="counter-details">
            <summary>{t("The enemy team and all your options, job by job")}</summary>
          <div className="group">
            <h3>{t("The enemy team")}</h3>
            <p className="muted">
              {t("From their abilities and what they've built in {rank} lobbies over the last {days} days.", { rank: report.rank, days: report.days })}
              {report.plan.own_escape.length > 0 &&
                ` ${t("You can already get out of trouble with {abilities} on {hero}, so answers to crowd control count for less.", { hero: me.name, abilities: listed(report.plan.own_escape) })}`}
            </p>
            <table className="match-table compare enemy-table">
              <thead>
                <tr>
                  <th className="left">{t("Hero")}</th>
                  <th className="left">{t("Usual build")}</th>
                  <th title={t("How its damage splits between gun and spirit in a fight, with its usual build late in the match")}>{t("Gun / spirit")}</th>
                  <th className="left">{t("Heals with")}</th>
                  <th className="left">{t("Moves with")}</th>
                  <th className="left">{t("Locks down with")}</th>
                </tr>
              </thead>
              <tbody>
                {report.plan.enemies.map((p) => {
                  const b = report.builds.find((x) => x.hero === p.hero);
                  return (
                    <tr key={p.hero}>
                      <td className="left">
                        <b>{p.hero_name}</b>
                      </td>
                      <td className="left">
                        <span className="enemy-build-items">
                          {b?.core.map((c) => (
                            <img key={c.item} src={c.icon} alt={c.name} title={`${c.name} · ${t("kept in {n}%", { n: fmt(c.kept_pct, 0) })} · ${t("bought at {m}", { m: minute(c.buy_minute) })}`} />
                          ))}
                        </span>
                      </td>
                      <td>
                        {percent(fmt(Math.abs(p.weapon_pct), 0))} / {percent(fmt(Math.abs(100 - p.weapon_pct), 0))}
                      </td>
                      <td className="left">{p.heals.join(COMMA) || "–"}</td>
                      <td className="left">{[...p.mobility, ...p.flying].join(COMMA) || "–"}</td>
                      <td className="left">{p.lockdown.join(COMMA) || "–"}</td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>

          {report.plan.roles.map((role) => (
            <div key={role.key} className="group">
              <h3>{role.title}</h3>
              <p className="role-need">{role.need + STOP}</p>
              <div className="counter-row">
                {role.items.map((a) => (
                  <div key={a.item} className={"counter-card " + a.category} title={a.description}>
                    <img src={a.icon} alt="" loading="lazy" />
                    <div>
                      <div className="counter-head">
                        <b>{a.name}</b>
                        <small>{fmt(a.cost)}</small>
                        {a.active && <small className="tag-active">{t("active")}</small>}
                      </div>
                      <div className="counter-effect">{a.effect}</div>
                      <p className="counter-what">{a.description || t("No description in the game data.")}</p>
                      {a.reasons
                        .filter((r) => startsLike(r, "Top players"))
                        .map((r) => (
                          <small key={r} className="counter-lift">
                            {r}
                          </small>
                        ))}
                      <small className="counter-when">{a.when}</small>
                    </div>
                  </div>
                ))}
              </div>
            </div>
          ))}
          </details>
        </>
      )}
    </>
  );
}

/** Builds put together for the hero: by the calculator, from what players build, and for a match by the master builder. */
export default function GeneratorView({ heroes, hero, build, souls, preset, popularAt = 0, onUse, onFight }: Props) {
  const [tab, setTab] = useState<"calculated" | "popular" | "master">(preset ? "master" : popularAt ? "popular" : "calculated");
  useEffect(() => {
    if (preset) setTab("master");
  }, [preset?.key]);
  useEffect(() => {
    if (popularAt) setTab("popular");
  }, [popularAt]);
  return (
    <div className="generator-view">
      <div className="side-tabs gen-tabs">
        <button className={tab === "calculated" ? "on" : ""} onClick={() => setTab("calculated")}>
          {t("Calculated")}
        </button>
        <button className={tab === "popular" ? "on" : ""} onClick={() => setTab("popular")}>
          {t("Popular")}
        </button>
        <button className={tab === "master" ? "on" : ""} onClick={() => setTab("master")}>
          {t("Master builder")}
        </button>
      </div>
      <div className="gen-body">
        {tab !== "calculated" && (
          <div className="gen-ranks">
            <RankRange inline fromKey={SETTINGS.buildBadge} toKey={SETTINGS.buildMaxBadge} top label="Builds from" />
          </div>
        )}
        {tab === "calculated" && <SuggestPanel hero={hero} build={build} souls={souls} onUse={(p) => onUse(p, t("Loaded a build the calculator put together"))} />}
        {tab === "popular" && <PopularPanel hero={hero} onUse={onUse} />}
        {tab === "master" && <MasterPanel heroes={heroes} hero={hero} preset={preset} onUse={onUse} onFight={onFight} />}
      </div>
    </div>
  );
}
