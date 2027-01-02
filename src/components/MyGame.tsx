import { ReactNode, useEffect, useRef, useState } from "react";
import { api, DeathMap, DeathTrend, Fit, FitsReport, fmt, Growth, GROWTH_STATS, GrowthPoint, GrowthStat, HABIT_KINDS, HeroTiming, Item, MinuteShares, RecentReport, Timeline, YearReport, signed } from "../api";
import { gameName } from "../engineText";
import { COLON, STOP, capital, date, percent, t, tn } from "../i18n";
import { useShown } from "../phone";
import { SETTINGS, TIERS, useSetting, writeSetting } from "../settings";
import { DeathTrendView } from "./DeathAnalysisPanel";
import ErrorNote from "./ErrorNote";
import { clock } from "./MatchCharts";
import { MatchTrend } from "./MatchExtras";
import { KIND_COLORS } from "./MatchHabits";
import { MasteryTable, rankName, rankSpan } from "./MyHeroes";
import OwnItemsView from "./OwnItems";
import RankRange from "./RankRange";
import SessionView from "./SessionView";
import YearView from "./YearView";

type Section = "lessons" | "time" | "deaths" | "items" | "buys" | "heroes" | "growth" | "sessions" | "year" | "matches";
/** The parts of the screen, in order; the names translated where shown. */
const SECTIONS: [Section, string, string][] = [
  ["lessons", "Lessons", "What keeps costing you points"],
  ["time", "Time", "Where your minutes go"],
  ["deaths", "Deaths", "Where and when you die"],
  ["items", "Items", "When your items come"],
  ["buys", "What to buy", "The items that work for you"],
  ["heroes", "Heroes", "The heroes that suit you"],
  ["growth", "Growth", "How you grow on each hero"],
  ["sessions", "Sessions", "How you do over a sitting"],
  ["year", "Year", "How your whole year went"],
  ["matches", "Matches", "Every match side by side"],
];
/** The parts read from the last matches together, and those of them that put other players beside the player. */
const FROM_RECENT: Section[] = ["lessons", "time", "deaths", "items", "matches"];
const COMPARED: Section[] = ["time", "items", "buys"];
/** The phases of a match: up to 10 minutes, to 20, and after; translated where shown. */
const PHASES = ["Laning (0–10 min)", "Mid game (10–20 min)", "Late game (20+ min)"];
const PHASE_SPANS: [number, number][] = [
  [0, 10],
  [10, 20],
  [20, 45],
];

/** Something loaded for a key (the account and what it depends on) once it is wanted; asked again on `again`. */
function useLoad<T>(key: string, wanted: boolean, load: () => Promise<T>) {
  const [data, setData] = useState<T | null>(null);
  const [error, setError] = useState<unknown>(null);
  const [busy, setBusy] = useState(false);
  const [attempt, setAttempt] = useState(0);
  const started = useRef("");
  const full = `${key}#${attempt}`;
  useEffect(() => {
    if (!wanted || !key || started.current === full) return;
    started.current = full;
    setBusy(true);
    setError(null);
    load()
      .then((d) => started.current === full && setData(d))
      .catch((e) => started.current === full && setError(e))
      .finally(() => started.current === full && setBusy(false));
  }, [wanted, full]);
  // Another account's numbers are not shown while its own load.
  useEffect(() => setData(null), [key]);
  return { data, error, busy, again: () => setAttempt((a) => a + 1) };
}

function Loaded<T>({ state, working, children }: { state: ReturnType<typeof useLoad<T>>; working: string; children: (data: T) => ReactNode }) {
  return (
    <>
      {state.busy && <p className="mg-working">{working}</p>}
      {Boolean(state.error) && <ErrorNote error={state.error} onRetry={state.again} />}
      {state.data !== null && !state.busy && children(state.data)}
    </>
  );
}

/** The players a report is compared with, by name: the top players or those of a rank. As a label, or as it stands
 *  inside a sentence. */
function whoOf(against: RecentReport["against"], label = true): string {
  if (!against) return label ? t("Top players") : t("the top players");
  const who = t("{rank} players", { rank: gameName(TIERS[Math.floor(against[0] / 10) - 1]) });
  return label ? capital(who) : who;
}

/** Whose matches the player's are put beside: the top players', those of a rank near the player's, or of any rank. */
function CompareWith({ badge }: { badge: number }) {
  const [against, setAgainst] = useSetting(SETTINGS.compareWith);
  const own = Math.floor(badge / 10);
  const named = (label: string, tier: string | undefined) => (tier ? `${label} · ${gameName(tier)}` : label);
  return (
    <label className="mg-count">
      {t("Compare with")}
      <select value={against} onChange={(e) => setAgainst(e.target.value)}>
        <option value="top">{t("Top players")}</option>
        {own < TIERS.length && <option value="above">{named(t("One rank up"), own > 0 ? TIERS[own] : undefined)}</option>}
        <option value="own">{named(t("Your own rank"), TIERS[own - 1])}</option>
        <optgroup label={t("Another rank")}>
          {TIERS.map((name, i) => (
            <option key={name} value={i + 1}>
              {gameName(name)}
            </option>
          ))}
        </optgroup>
      </select>
    </label>
  );
}

/** Everything about the player's own game, from their matches: lessons, time, deaths, items, heroes, growth. */
export default function MyGame({ shown, catalog, onOpenMatch }: { shown: boolean; catalog: Map<string, Item>; onOpenMatch: (matchId: number) => void }) {
  const [account] = useSetting(SETTINGS.account);
  const id = account.trim();
  const [section, setSection] = useState<Section>("lessons");
  const menu = useShown<HTMLElement>(section);
  const [count, setCount] = useState(10);
  const [badgeSetting] = useSetting(SETTINGS.draftBadge);
  const [maxSetting] = useSetting(SETTINGS.draftMaxBadge);
  const badge = Number(badgeSetting) || 0;
  const maxBadge = maxSetting ? Number(maxSetting) : null;
  const [duelsWanted, setDuelsWanted] = useState(false);
  // One hero's matches only, picked from the heroes the last report named (kept while another one loads).
  const [hero, setHero] = useState<number | null>(null);
  const [played, setPlayed] = useState<RecentReport["played"]>([]);
  const [buyHeroes, setBuyHeroes] = useState<RecentReport["played"]>([]);
  // The newest year with enough matches until another is picked from those the last report named.
  const [year, setYear] = useState<number | null>(null);
  const [years, setYears] = useState<YearReport["years"]>([]);
  const [against] = useSetting(SETTINGS.compareWith);
  const only = hero === null ? null : ([...played, ...buyHeroes].find((p) => p.hero_id === hero) ?? null);
  useEffect(() => {
    setHero(null);
    setPlayed([]);
    setBuyHeroes([]);
    setYear(null);
    setYears([]);
  }, [id]);

  const fromRecent = FROM_RECENT.includes(section);
  const recent = useLoad(id && `${id}:${count}:${hero ?? ""}:${against}`, shown && fromRecent, () => api.recentReview(id, count, hero, against));
  useEffect(() => {
    if (recent.data) setPlayed(recent.data.played);
  }, [recent.data]);
  // What to buy is about one hero: the most played one until another is picked.
  const buys = useLoad(id && `${id}:${hero ?? ""}:${against}`, shown && section === "buys", () => api.ownItems(id, hero, against));
  useEffect(() => {
    if (buys.data) setBuyHeroes(buys.data.played);
  }, [buys.data]);
  const fits = useLoad(id && `${id}:${badge}:${maxBadge}`, shown && section === "heroes", () => api.heroFits(id, badge, maxBadge));
  const growth = useLoad(id, shown && section === "growth", () => api.growth(id));
  const sessions = useLoad(id, shown && section === "sessions", () => api.sessionReport(id));
  const whole = useLoad(id && `${id}:${year ?? ""}`, shown && section === "year", () => api.yearReport(id, year));
  useEffect(() => {
    if (whole.data) setYears(whole.data.years);
  }, [whole.data]);
  const duels = useLoad<DeathTrend>(id && `${id}:${count}:${hero ?? ""}`, shown && section === "deaths" && duelsWanted, () => api.deathTrend(id, count, hero));

  if (!id) return <Welcome />;
  const reading = only
    ? t("Going through your last {hero} matches. The first time takes a little longer, since each match is downloaded once.", { hero: only.name })
    : t("Going through your last {n} matches. The first time takes a little longer, since each match is downloaded once.", { n: count });
  const r = recent.data;
  const compared = section === "buys" ? buys.data : r;
  // The rank picked to compare with is not known, so the top players stand in for it.
  const unranked = compared !== null && compared.against === null && (against === "own" || against === "above") && compared.badge === 0;
  const wins = r ? r.rows.filter((m) => m.won).length : 0;
  const current = SECTIONS.find((x) => x[0] === section) ?? SECTIONS[0];
  // The heroes to pick from. One picked in another part may be missing here: not played in the last days, or too little.
  const heroes = fromRecent ? played : buyHeroes;
  const choices = only && !heroes.some((p) => p.hero_id === hero) ? [...heroes, fromRecent ? only : { ...only, matches: 0 }] : heroes;
  const picked = fromRecent ? hero : (hero ?? buyHeroes[0]?.hero_id);

  return (
    <div className="mygame">
      <aside className="mg-nav">
        <div className="mg-who">
          <small>{t("Account")}</small>
          <b>{id}</b>
          {r && (
            <small>
              {tn(r.matches, "{n} match · {w} won", "{n} matches · {w} won", { w: wins })}
              {r.skipped > 0 && ` · ${t("couldn't get {n}", { n: r.skipped })}`}
            </small>
          )}
        </div>
        <nav ref={menu}>
          {SECTIONS.map(([key, label, help], i) => (
            <button key={key} className={section === key ? "on" : ""} onClick={() => setSection(key)}>
              <span className="mg-num">{String(i + 1).padStart(2, "0")}</span>
              <b>{t(label)}</b>
              <small>{t(help)}</small>
            </button>
          ))}
        </nav>
        {(fromRecent || section === "buys") && (
          <div className="mg-filters">
            <label className="mg-count">
              {t("Hero")}
              <select value={picked ?? ""} onChange={(e) => setHero(e.target.value ? Number(e.target.value) : null)} disabled={choices.length === 0}>
                {fromRecent && <option value="">{t("All heroes")}</option>}
                {choices.map((p) => (
                  <option key={p.hero_id} value={p.hero_id}>
                    {p.name} ({p.matches})
                  </option>
                ))}
              </select>
            </label>
            {fromRecent && (
              <label className="mg-count">
                {t("How many matches")}
                <select value={count} onChange={(e) => setCount(Number(e.target.value))}>
                  {[10, 20].map((n) => (
                    <option key={n} value={n}>
                      {t("Last {n}", { n })}
                    </option>
                  ))}
                </select>
              </label>
            )}
            {COMPARED.includes(section) && <CompareWith badge={compared?.badge ?? r?.badge ?? fits.data?.badge ?? 0} />}
          </div>
        )}
        {section === "year" && years.length > 1 && (
          <div className="mg-filters">
            <label className="mg-count">
              {t("Year")}
              <select value={year ?? whole.data?.year ?? ""} onChange={(e) => setYear(Number(e.target.value))}>
                {years.map(([y, n]) => (
                  <option key={y} value={y}>
                    {y} ({fmt(n)})
                  </option>
                ))}
              </select>
            </label>
          </div>
        )}
      </aside>

      <div className="mg-main">
        <span className="eyebrow">
          {String(SECTIONS.indexOf(current) + 1).padStart(2, "0")} / {String(SECTIONS.length).padStart(2, "0")} · {t("My game")}
        </span>
        <h2 className="mg-title">
          {(section === "year" && whole.data ? t("The year {year}", { year: whole.data.year }) : t(current[1])) + STOP}
          <small>{t(current[2]) + STOP}</small>
        </h2>
        {fromRecent && only && (
          <p className="mg-only">
            <img src={only.icon} alt="" />
            <span>{t("Only your {hero} matches", { hero: only.name })}</span>
            <button className="ghost small" onClick={() => setHero(null)}>
              {t("Show all heroes")}
            </button>
          </p>
        )}
        {COMPARED.includes(section) && unranked && <p className="muted">{t("Your rank couldn't be found, so you're compared with the top players.")}</p>}
        {section === "heroes" ? (
          <Loaded state={fits} working={t("Comparing your heroes with your rank…")}>
            {(f) => <HeroesView report={f} />}
          </Loaded>
        ) : section === "growth" ? (
          <Loaded state={growth} working={t("Getting the match history…")}>
            {(g) => <GrowthView growth={g} />}
          </Loaded>
        ) : section === "buys" ? (
          <Loaded state={buys} working={t("Looking at what you buy…")}>
            {(b) => <OwnItemsView report={b} catalog={catalog} who={whoOf(b.against)} inText={whoOf(b.against, false)} />}
          </Loaded>
        ) : section === "sessions" ? (
          <Loaded state={sessions} working={t("Getting the match history…")}>
            {(s) => <SessionView report={s} />}
          </Loaded>
        ) : section === "year" ? (
          <Loaded state={whole} working={t("Getting the match history…")}>
            {(y) => <YearView report={y} />}
          </Loaded>
        ) : (
          <Loaded state={recent} working={reading}>
            {(rep) =>
              section === "lessons" ? (
                <LessonsView report={rep} onOpen={onOpenMatch} />
              ) : section === "time" ? (
                <TimeView timeline={rep.timeline} who={whoOf(rep.against)} inText={whoOf(rep.against, false)} />
              ) : section === "deaths" ? (
                <>
                  <DeathsView map={rep.deaths} onOpen={onOpenMatch} />
                  <div className="mg-duels">
                    {!duelsWanted && (
                      <button className="primary" onClick={() => setDuelsWanted(true)}>
                        {t("Why do I die? Look at each death as a duel")} →
                      </button>
                    )}
                    <Loaded state={duels} working={t("Going through the deaths of your last {n} matches…", { n: count })}>
                      {(d) => <DeathTrendView trend={d} onOpen={onOpenMatch} />}
                    </Loaded>
                  </div>
                </>
              ) : section === "items" ? (
                <ItemsView timing={rep.timing} matches={rep.matches} who={whoOf(rep.against)} inText={whoOf(rep.against, false)} />
              ) : (
                <MatchTrend rows={rep.rows} skipped={rep.skipped} onOpen={onOpenMatch} />
              )
            }
          </Loaded>
        )}
      </div>
    </div>
  );
}

/** The screen before an account is set: what it does, and the account field. */
function Welcome() {
  const [value, setValue] = useState("");
  const save = () => value.trim() && writeSetting(SETTINGS.account, value.trim());
  return (
    <div className="mygame welcome">
      <div className="mg-welcome">
        <span className="eyebrow">{t("My game")}</span>
        <h2 className="mg-title">
          {t("Your matches.")}
          <small>{t("Read together.")}</small>
        </h2>
        <p>
          {t(
            "Everything here comes from your own matches: the mistakes that keep coming back, where your minutes go, where you die, when your items come, which heroes suit you and how you're growing on them.",
          )}
        </p>
        <label>
          {t("Steam account ID")}
          <input value={value} onChange={(e) => setValue(e.target.value)} onKeyDown={(e) => e.key === "Enter" && save()} placeholder="7656…" />
        </label>
        <button className="primary" onClick={save} disabled={!value.trim()}>
          {t("Start")} →
        </button>
        <p className="muted">{t("Your SteamID. The long 7656… number and the short account ID both work. It's kept in Settings.")}</p>
      </div>
    </div>
  );
}

/** The lessons that came up in more than one match, the most frequent first. */
function LessonsView({ report, onOpen }: { report: RecentReport; onOpen: (matchId: number) => void }) {
  const order = [...report.rows].sort((a, b) => a.start_time - b.start_time);
  const lessons = report.lessons.filter((l) => l.count >= 2);
  // The newer half of the matches has one more when they are odd, as the engine splits them.
  const newerOf = Math.ceil(report.matches / 2);
  const olderOf = report.matches - newerOf;
  return (
    <>
      <p className="muted">
        {t("What cost you points in more than one of these matches. Each square is a match, the oldest on the left. A filled one means it happened in that match.")}
      </p>
      {lessons.length === 0 && <p className="mg-empty">{t("Nothing cost you points in more than one match.")}</p>}
      <ol className="mg-lessons">
        {lessons.map((l, i) => {
          const seen = new Set(l.seen.map((s) => s.match_id));
          const newer = newerOf > 0 ? l.newer / newerOf : 0;
          const older = olderOf > 0 ? l.older / olderOf : 0;
          const trend = olderOf === 0 || Math.abs(newer - older) < 0.2 ? "" : newer < older ? "good" : "bad";
          return (
            <li key={l.title} className="mg-lesson">
              <span className="mg-index">{String(i + 1).padStart(2, "0")}</span>
              <div className="mg-lesson-body">
                <div className="mg-lesson-head">
                  <b>{l.title}</b>
                  <span className={"mg-tag " + trend}>{trend === "good" ? t("Less often lately") : trend === "bad" ? t("More often lately") : t("Steady")}</span>
                </div>
                <small className="muted">{t("In {n} of {m} matches · {p} points lost each time", { n: l.count, m: l.of, p: fmt(l.points, 1) })}</small>
                <div className="mg-strip">
                  {order.map((m) => (
                    <i key={m.match_id} className={seen.has(m.match_id) ? "on" : ""} title={`${m.hero_name} · ${date(m.start_time)}`} />
                  ))}
                </div>
                <details>
                  <summary>{t("Where it happened")}</summary>
                  {l.seen.map((s) => (
                    <button key={s.match_id} className="mg-seen" onClick={() => onOpen(s.match_id)} title={t("Open the match")}>
                      <img src={s.hero_icon} alt="" loading="lazy" />
                      <span>{s.detail}</span>
                      <small>{date(s.start_time)}</small>
                    </button>
                  ))}
                </details>
              </div>
            </li>
          );
        })}
      </ol>
    </>
  );
}

/** A part's share of a kind of time, in percent: the part's minutes weighted by the matches that lasted into them. */
function partShare(minutes: MinuteShares[], weights: number[] | null, phase: number, kind: number): number | null {
  const [from, to] = PHASE_SPANS[phase];
  let sum = 0;
  let weight = 0;
  minutes.slice(from, to).forEach((m, i) => {
    const w = weights ? (weights[from + i] ?? 0) : 1;
    sum += m[kind] * w;
    weight += w;
  });
  return weight > 0 ? (sum / weight) * 100 : null;
}

/** Minute by minute, what the time went to: two ribbons, the player's and top players', on one minute scale. */
function Ribbon({ minutes, length, label }: { minutes: MinuteShares[]; length: number; label: string }) {
  return (
    <div className="mg-ribbon">
      <span>{label}</span>
      <svg viewBox={`0 0 ${length} 100`} preserveAspectRatio="none">
        {minutes.map((m, i) => {
          let y = 0;
          return (
            <g key={i}>
              <title>
                {`${t("{n} min", { n: `${i}–${i + 1}` })}\n` +
                  HABIT_KINDS.map((k, j) => t(k) + COLON + percent(fmt(m[j] * 100, 0)))
                    .filter((_, j) => m[j] >= 0.005)
                    .join("\n")}
              </title>
              {m.map((share, k) => {
                const h = share * 100;
                const rect = <rect key={k} x={i + 0.06} y={y} width={0.88} height={h} fill={KIND_COLORS[k]} />;
                y += h;
                return rect;
              })}
            </g>
          );
        })}
      </svg>
    </div>
  );
}

/** Where the player's minutes go beside those of the players compared with, with the biggest differences first. */
function TimeView({ timeline, who, inText }: { timeline: Timeline; who: string; inText: string }) {
  const length = Math.max(timeline.mine.length, timeline.top.length, 1);
  const hasTop = timeline.top.length > 0;
  // More of these is better, less of these is better; the rest is neither.
  const more = new Set([0, 1, 2]);
  const less = new Set([5, 6]);
  const tone = (kind: number, diff: number) => (Math.abs(diff) < 4 ? "" : (more.has(kind) ? diff > 0 : less.has(kind) ? diff < 0 : null) === null ? "" : (more.has(kind) ? diff > 0 : diff < 0) ? "good" : "bad");
  const ticks = Array.from({ length: Math.floor(length / 5) + 1 }, (_, i) => i * 5).filter((m) => m < length);
  return (
    <>
      <p className="muted">
        {hasTop
          ? t("Each column is one minute, averaged over your matches. The row below it is {who}: {p} players in {m} recent matches. Hover a column for the numbers.", {
              who: inText,
              p: timeline.top_players,
              m: timeline.top_matches,
            })
          : t("Each column is one minute, averaged over your matches. The other players' minutes couldn't be loaded this time.")}
      </p>
      {timeline.notes.length > 0 && (
        <ul className="mg-notes">
          {timeline.notes.map((n, i) => (
            <li key={i} className={tone(n.kind, n.mine - n.top)}>
              <b>{t(PHASES[n.phase])}</b>
              <span>
                {t("{kind}: you {mine}, {who} {top}", { kind: t(HABIT_KINDS[n.kind]), mine: percent(fmt(n.mine, 0)), who: inText, top: percent(fmt(n.top, 0)) })}
              </span>
            </li>
          ))}
        </ul>
      )}
      <div className="mg-ribbons">
        <Ribbon minutes={timeline.mine} length={length} label={t("You")} />
        {hasTop && <Ribbon minutes={timeline.top} length={length} label={who} />}
        <div className="mg-ticks">
          {ticks.map((m) => (
            <span key={m} style={{ left: `${(m / length) * 100}%` }}>
              {m}
            </span>
          ))}
        </div>
      </div>
      <div className="mg-legend">
        {HABIT_KINDS.map((k, i) => (
          <span key={k}>
            <i style={{ background: KIND_COLORS[i] }} />
            {t(k)}
          </span>
        ))}
      </div>
      <table className="mg-table">
        <thead>
          <tr>
            <th />
            {PHASES.map((p) => (
              <th key={p}>{t(p)}</th>
            ))}
          </tr>
        </thead>
        <tbody>
          {HABIT_KINDS.map((k, kind) => (
            <tr key={k}>
              <td>
                <i className="mg-swatch" style={{ background: KIND_COLORS[kind] }} />
                {t(k)}
              </td>
              {PHASES.map((p, phase) => {
                const mine = partShare(timeline.mine, timeline.mine_matches, phase, kind);
                const top = hasTop ? partShare(timeline.top, null, phase, kind) : null;
                return (
                  <td key={p} className={mine !== null && top !== null ? tone(kind, mine - top) : ""}>
                    <b>{mine === null ? "–" : percent(fmt(mine, 0))}</b>
                    {top !== null && <small title={who}>{t("them {n}", { n: percent(fmt(top, 0)) })}</small>}
                  </td>
                );
              })}
            </tr>
          ))}
        </tbody>
      </table>
    </>
  );
}

/** Every death of the matches read on one map, own base at the bottom, with where and when they came. */
function DeathsView({ map, onOpen }: { map: DeathMap; onOpen: (matchId: number) => void }) {
  const SIZE = 1000;
  const total = map.deaths.length;
  const share = (n: number) => (total > 0 ? n / total : 0);
  const other = total - map.in_fight - map.caught;
  const groups: [string, [string, number][]][] = [
    [
      t("When"),
      [
        [t(PHASES[0]), map.by_phase[0]],
        [t(PHASES[1]), map.by_phase[1]],
        [t(PHASES[2]), map.by_phase[2]],
      ],
    ],
    [
      t("Where"),
      [
        [t("In your base"), map.by_half[0]],
        [t("Your half"), map.by_half[1]],
        [t("Enemy half"), map.by_half[2]],
      ],
    ],
    [
      t("Side of the map"),
      [
        [t("Left"), map.by_side[0]],
        [t("Middle"), map.by_side[1]],
        [t("Right"), map.by_side[2]],
      ],
    ],
    [
      t("How"),
      [
        [t("In a team fight"), map.in_fight],
        [t("Caught alone"), map.caught],
        [t("Other"), other],
      ],
    ],
  ];
  const notes = [
    share(map.by_half[2]) >= 0.5 && t("{p} of your deaths come in the enemy's half.", { p: percent(fmt(share(map.by_half[2]) * 100, 0)) }),
    share(map.caught) >= 0.3 && t("{p} of your deaths are you getting caught alone, outside a team fight.", { p: percent(fmt(share(map.caught) * 100, 0)) }),
    share(map.by_phase[2]) >= 0.5 && t("{p} of your deaths come after 20 minutes, when a death costs the most.", { p: percent(fmt(share(map.by_phase[2]) * 100, 0)) }),
  ].filter(Boolean) as string[];
  const color = (d: DeathMap["deaths"][number]) => (d.caught ? "var(--danger)" : d.in_fight ? "var(--warn)" : "var(--muted)");
  return (
    <>
      <p className="muted">{t("{d} deaths in {m} matches, all on one map with your base at the bottom. Click a mark to open its match.", { d: total, m: map.matches })}</p>
      {notes.length > 0 && (
        <ul className="mg-notes">
          {notes.map((n) => (
            <li key={n} className="bad">
              <span>{n}</span>
            </li>
          ))}
        </ul>
      )}
      <div className="mg-deaths">
        <svg className="map" viewBox={`0 0 ${SIZE} ${SIZE}`}>
          {map.image && <image href={map.image} width={SIZE} height={SIZE} className="mg-map-image" />}
          {map.deaths.map((d, i) => (
            <rect
              key={i}
              x={d.left * SIZE - 9}
              y={d.top * SIZE - 9}
              width={18}
              height={18}
              fill={color(d)}
              stroke="#000"
              strokeWidth={2}
              className="mg-death"
              onClick={() => onOpen(d.match_id)}
            >
              <title>
                {clock(d.time)} · {d.killer_name ? t("Killed by {hero}", { hero: d.killer_name }) : t("Died")}
                {d.caught ? ` · ${t("Caught alone")}` : d.in_fight ? ` · ${t("In a team fight")}` : ""}
              </title>
            </rect>
          ))}
        </svg>
        <div className="mg-death-side">
          <div className="mg-legend">
            <span>
              <i style={{ background: "var(--danger)" }} />
              {t("Caught alone")}
            </span>
            <span>
              <i style={{ background: "var(--warn)" }} />
              {t("In a team fight")}
            </span>
            <span>
              <i style={{ background: "var(--muted)" }} />
              {t("Other")}
            </span>
          </div>
          {groups.map(([title, rows]) => (
            <div key={title} className="mg-bars">
              <h4>{title}</h4>
              {rows.map(([label, n]) => (
                <div key={label} className="mg-bar">
                  <span>{label}</span>
                  <span className="mg-bar-track">
                    <i style={{ width: `${share(n) * 100}%` }} />
                  </span>
                  <b>{percent(fmt(share(n) * 100, 0))}</b>
                </div>
              ))}
            </div>
          ))}
        </div>
      </div>
    </>
  );
}

const TONE: Record<string, string> = { early: "good", "on time": "good", "late by order": "info", late: "info", "very late": "bad" };
const minutesOff = (m: number) => (Math.abs(m) < 0.5 ? "±0" : signed(m, 1));

/** When the items of each hero played often enough came, against the players compared with, over the matches. */
function ItemsView({ timing, matches, who, inText }: { timing: HeroTiming[]; matches: number; who: string; inText: string }) {
  if (timing.length === 0)
    return (
      <p className="mg-empty">
        {matches === 1
          ? t("One match doesn't show when you usually buy things. Play this hero again and look back.")
          : t("You played a different hero in each of these {n} matches. Play one twice, or pick one on the left, to see when your items come.", { n: matches })}
      </p>
    );
  return (
    <>
      <p className="muted">
        {t("When you usually buy each item, and when {who} buy it on the same hero. Only heroes you played at least twice are here. If an item came late because you bought something else first, it says so.", { who: inText })}
      </p>
      {timing.map((h) => (
        <section key={h.hero} className="mg-card">
          <header>
            <img src={h.hero_icon} alt="" />
            <b>{h.hero_name}</b>
            <small className="muted">{t("{n} matches", { n: h.matches })}</small>
            {h.big_late_min !== null && (
              <span className={"mg-tag " + (h.big_late_min >= 3 ? "bad" : h.big_late_min >= 1 ? "" : "good")}>
                {h.big_late_min >= 1 ? t("Big items {n} min late", { n: fmt(h.big_late_min, 1) }) : t("Big items on time")}
              </span>
            )}
          </header>
          <table className="mg-table">
            <thead>
              <tr>
                <th>{t("Item")}</th>
                <th>{t("Bought in")}</th>
                <th>{t("You")}</th>
                <th>{who}</th>
                <th>{t("Difference")}</th>
              </tr>
            </thead>
            <tbody>
              {h.items.map((i) => {
                // Late by minutes, but only for the items bought before it: the order, not a want of souls.
                const byOrder = i.raw_min >= 3 && i.raw_min - i.late_min >= 1;
                const tone = byOrder && (i.tone === "on time" || i.tone === "early") ? "late by order" : i.tone;
                return (
                <tr key={i.item}>
                  <td>
                    <span className="mg-item">
                      <img src={i.icon} alt="" loading="lazy" />
                      {i.name}
                    </span>
                  </td>
                  <td>{t("{n} of {m}", { n: i.times, m: h.matches })}</td>
                  <td>{clock(i.mine_s)}</td>
                  <td>{clock(i.top_s)}</td>
                  <td className={"timing-" + (TONE[tone] ?? "info")}>
                    {t("{n} min", { n: minutesOff(i.raw_min) })} · {t(tone)}
                    {byOrder && <small>{t("{n} min of it because other items came first", { n: fmt(i.raw_min - i.late_min, 1) })}</small>}
                  </td>
                </tr>
                );
              })}
            </tbody>
          </table>
          {h.missing.length > 0 && (
            <div className="mg-missing">
              <h4>{t("{who} usually buy these, you didn't", { who })}</h4>
              {h.missing.map((m) => (
                <span key={m.item} className="mg-item">
                  <img src={m.icon} alt="" loading="lazy" />
                  {m.name}
                  <small className="muted">{t("by {time} · missing in {n} of {m}", { time: clock(m.median_s), n: m.missed, m: h.matches })}</small>
                </span>
              ))}
            </div>
          )}
        </section>
      ))}
    </>
  );
}

/** The stats a reason can be about; translated where shown. */
const REASON_NAMES: Record<string, string> = {
  souls: "Souls",
  damage: "Hero damage",
  kills: "Kills",
  assists: "Assists",
  deaths: "Deaths",
  last_hits: "Last hits",
};

function FitCard({ fit }: { fit: Fit }) {
  return (
    <div className="mg-fit">
      <img src={fit.icon} alt="" loading="lazy" />
      <div>
        <b>{fit.name}</b>
        <small>
          {t("{n} matches · you win {w}, the rank's average player {a}", {
            n: fmt(fit.matches),
            w: percent(fmt(fit.win_rate, 0)),
            a: percent(fmt(fit.average_win_rate, 0)),
          })}
        </small>
        <span className="mg-chips">
          {fit.reasons
            .filter((r) => r.stat !== "win_rate")
            .map((r) => (
              <i key={r.stat} className={r.good ? "good" : "bad"}>
                {t(REASON_NAMES[r.stat] ?? r.stat)} {percent(signed(r.value * 100))}
              </i>
            ))}
        </span>
      </div>
    </div>
  );
}

/** The heroes the player plays better and worse than the rank, heroes worth a try, and every hero's numbers. */
function HeroesView({ report }: { report: FitsReport }) {
  const { fits } = report;
  const span = rankSpan(report.min_badge, report.max_badge);
  return (
    <>
      <p className="muted">
        {report.badge >= 10
          ? t("Your rank is {rank}. Each hero is compared with the average {tier} player on it over the last 30 days. Only heroes with at least {n} of your matches are here.", {
              rank: rankName(report.badge),
              tier: span,
              n: fits.min_matches,
            })
          : t("You have no rank yet, so each hero is compared with the average player of these ranks ({tier}) over the last 30 days. Only heroes with at least {n} of your matches are here.", {
              tier: span,
              n: fits.min_matches,
            })}
      </p>
      {report.badge < 10 && <RankRange inline />}
      <div className="mg-fits">
        <section>
          <h3>{t("Suits you")}</h3>
          {fits.best.length === 0 && <p className="mg-empty">{t("No hero clearly goes better for you than for your rank yet.")}</p>}
          {fits.best.map((f) => (
            <FitCard key={f.hero_id} fit={f} />
          ))}
        </section>
        <section>
          <h3>{t("Harder for you")}</h3>
          {fits.weak.length === 0 && <p className="mg-empty">{t("No hero clearly goes worse for you than for your rank.")}</p>}
          {fits.weak.map((f) => (
            <FitCard key={f.hero_id} fit={f} />
          ))}
        </section>
        <section>
          <h3>{t("Worth a try")}</h3>
          {fits.try_next.length === 0 && <p className="mg-empty">{t("Nothing to suggest yet.")}</p>}
          {fits.try_next.map((x) => (
            <div key={x.hero_id} className="mg-fit">
              <img src={x.icon} alt="" loading="lazy" />
              <div>
                <b>{x.name}</b>
                <small>{t("Wins {w} at your rank · plays like {hero}, one of your best", { w: percent(fmt(x.win_rate, 1)), hero: x.like })}</small>
              </div>
            </div>
          ))}
        </section>
      </div>
      {report.heroes.length > 0 && (
        <>
          <h3 className="mg-subtitle">{t("Every hero")}</h3>
          <MasteryTable heroes={report.heroes} />
        </>
      )}
    </>
  );
}

/** A stat over the matches, oldest on the left: each match a dot, the average of the last five a line. */
function Spark({ points, stat, digits, label, trend }: { points: GrowthPoint[]; stat: Exclude<GrowthStat, "win_rate">; digits: number; label: string; trend?: Growth["heroes"][number]["trend"][number] }) {
  const values = points.map((p) => p[stat]);
  const W = 300;
  const H = 90;
  const lo = Math.min(...values);
  const hi = Math.max(...values);
  const pad = (hi - lo) * 0.1 || 1;
  const y = (v: number) => H - ((v - lo + pad) / (hi - lo + pad * 2)) * H;
  const x = (i: number) => (values.length > 1 ? (i / (values.length - 1)) * W : W / 2);
  const rolling = values.map((_, i) => {
    const part = values.slice(Math.max(0, i - 4), i + 1);
    return part.reduce((a, b) => a + b, 0) / part.length;
  });
  const tone = trend ? (trend.clear ? (trend.better ? "good" : "bad") : "") : "";
  return (
    <div className="mg-spark">
      <div className="mg-spark-head">
        <span>{label}</span>
        {trend && (
          <b className={tone}>
            {fmt(trend.before, digits)} → {fmt(trend.after, digits)}
          </b>
        )}
      </div>
      <svg viewBox={`0 0 ${W} ${H}`} preserveAspectRatio="none">
        {values.map((v, i) => (
          // A line of no length with square ends: a square that keeps its size however the chart is stretched.
          <line key={i} x1={x(i)} y1={y(v)} x2={x(i)} y2={y(v)} className={points[i].won ? "won" : "lost"} vectorEffect="non-scaling-stroke">
            <title>{`${date(points[i].start_time)} · ${fmt(v, digits)}`}</title>
          </line>
        ))}
        <polyline points={rolling.map((v, i) => `${x(i)},${y(v)}`).join(" ")} fill="none" vectorEffect="non-scaling-stroke" />
      </svg>
      <small className="muted">{trend ? (trend.clear ? (trend.better ? t("Better than before") : t("Worse than before")) : t("No clear change yet")) : ""}</small>
    </div>
  );
}

/** How the player's numbers on each hero moved from their older matches to their newer ones. */
function GrowthView({ growth }: { growth: Growth }) {
  const [heroId, setHeroId] = useState<number | null>(null);
  const hero = growth.heroes.find((h) => h.hero_id === heroId) ?? growth.heroes[0];
  if (!hero) return <p className="mg-empty">{t("You need at least {n} matches on a hero in the last {d} days to see how you're growing.", { n: growth.min_matches, d: growth.days })}</p>;
  const trend = (stat: GrowthStat) => hero.trend.find((x) => x.stat === stat);
  const win = trend("win_rate");
  return (
    <>
      <p className="muted">
        {t("Your matches on each hero over the last {d} days, the oldest on the left. Each square is a match (green for a win, red for a loss), and the line is the average of the last five. Above each chart, the older half of your matches is next to the newer half.", {
          d: growth.days,
        })}
      </p>
      <div className="mg-heroes">
        {growth.heroes.map((h) => (
          <button key={h.hero_id} className={h.hero_id === hero.hero_id ? "on" : ""} onClick={() => setHeroId(h.hero_id)} title={h.name}>
            <img src={h.icon} alt="" loading="lazy" />
            <span>{h.name}</span>
            <small>{h.points.length}</small>
          </button>
        ))}
      </div>
      <div className="mg-wins">
        <span>
          {t("Win rate")}
          {win && (
            <b className={win.clear ? (win.better ? "good" : "bad") : ""}>
              {percent(fmt(win.before, 0))} → {percent(fmt(win.after, 0))}
            </b>
          )}
        </span>
        <div className="mg-strip">
          {hero.points.map((p) => (
            <i key={p.match_id} className={p.won ? "won" : "lost"} title={date(p.start_time)} />
          ))}
        </div>
      </div>
      <div className="mg-sparks">
        {GROWTH_STATS.map(([stat, label, digits]) => (
          <Spark key={stat} points={hero.points} stat={stat} digits={digits} label={t(label)} trend={trend(stat)} />
        ))}
      </div>
    </>
  );
}
