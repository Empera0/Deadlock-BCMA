import { MouseEvent, useEffect, useMemo, useState } from "react";
import { WEB } from "#platform";
import { api, Build, FightSide, fmt, Hero, HistoryEntry, LocalScan, MatchPlayer, MatchPreset, MatchReport, MatchSample, signed, thousands } from "../api";
import BrawlMatch from "./BrawlMatch";
import { MatchDuels, MatchLanes, MatchMap } from "./MatchExtras";
import { Bars, clock, FightStrip, LineChart, Marker, Series } from "./MatchCharts";
import MatchCompare from "./MatchCompare";
import DeathAnalysisPanel from "./DeathAnalysisPanel";
import ItemTimingPanel from "./ItemTimingPanel";
import ReplayPanel from "./ReplayPanel";
import MatchReplay from "./MatchReplay";
import WinChance from "./WinChance";
import MatchHabits from "./MatchHabits";
import { ItemPayoffPanel, OrderComparePanel } from "./BuildReviewPanels";
import { rankName } from "./MyHeroes";
import { matchCard } from "../matchCard";
import MatchNotes from "./MatchNotes";
import { allTags, useMatchNotes } from "../matchNotes";
import { useShown } from "../phone";
import { accountFrom, readSetting, SETTINGS, useSetting } from "../settings";
import ErrorNote from "./ErrorNote";
import { CLAUSE, COLON, COMMA, SPACE, STOP, between, bracketed, capital, counted, date, dateTime, inside, listed, percent, t, tn, withUnit } from "../i18n";

interface Props {
  heroes: Hero[];
  /** Opens a build from the match in the builder. */
  onOpenBuild: (build: Build, target?: Build["target"]) => void;
  /** Opens a player of the match in the master builder, teams and purchases included. */
  onOpenMaster: (preset: MatchPreset) => void;
  /** A match to open, handed over from elsewhere; `key` changes with each hand-over. */
  open?: { id: number; key: number } | null;
}

/** A player of the match as the master builder takes it: both teams, the lane, and every purchase with the
 * player's net worth at the time (read between the match's snapshots). */
function masterPreset(report: MatchReport, player: MatchPlayer): MatchPreset {
  const points = [{ time: 0, net_worth: 0 }, ...player.timeline.map((s) => ({ time: s.time, net_worth: s.net_worth }))];
  const worthAt = (t: number) => {
    const after = points.findIndex((p) => p.time >= t);
    if (after <= 0) return after === 0 ? points[0].net_worth : points[points.length - 1].net_worth;
    const a = points[after - 1];
    const b = points[after];
    return a.net_worth + ((b.net_worth - a.net_worth) * (t - a.time)) / Math.max(b.time - a.time, 1);
  };
  const hero = (slot: number) => report.players.find((o) => o.slot === slot)?.hero;
  return {
    key: `${report.match_id}-${player.slot}`,
    match_id: report.match_id,
    player_name: player.player_name || player.hero_name,
    hero: player.hero,
    allies: report.players.filter((o) => o.team === player.team && o.slot !== player.slot).map((o) => o.hero),
    enemies: report.players.filter((o) => o.team !== player.team).map((o) => o.hero),
    lane: player.lane_opponents.map(hero).filter((h): h is string => !!h),
    net_worth: player.net_worth,
    won: player.won,
    bought: player.purchases.map((p) => ({ item: p.item, net_worth: Math.round(worthAt(p.time)), time: p.time })),
  };
}

const TEAM_NAME = ["Hidden King", "Archmother"].map((x) => t(x));
const TEAM_COLOR = ["#f2b84b", "#4fc3f7"];
/** One color per player: warm for the first team, cool for the second. */
const PLAYER_COLORS = [
  ["#f2b84b", "#e8873a", "#e2574c", "#f08fb0", "#c9c227", "#b98a5a"],
  ["#4fc3f7", "#6f7fe0", "#26a69a", "#a184e0", "#81c784", "#9fb4c4"],
];
const PART_COLORS = [
  "#e2574c", "#f2b84b", "#f08fb0", "#c9c227", "#4fc3f7", "#9fb4c4", "#81c784", "#26a69a",
  "#5ce9a9", "#d98ad0", "#b98a5a", "#7fd6c2", "#e8873a", "#6f7fe0", "#a184e0", "#c3cad3", "#f6e58d", "#8fd14f",
  "#ff9aa2", "#5d8aa8", "#d4a373",
];

/** The heroes of one team in a fight: there, away (and why), or dead when it started. */
function FightTeam({ side, players }: { side: FightSide; players: Map<number, MatchPlayer> }) {
  const icon = (slot: number, className: string, title: string) => {
    const p = players.get(slot);
    return p ? <img key={slot} className={className} src={p.hero_icon} alt={p.hero_name} title={p.hero_name + COLON + title} loading="lazy" /> : null;
  };
  return (
    <span className="fight-team">
      {side.present.map((slot) => icon(slot, side.deaths.includes(slot) ? "died" : "", side.deaths.includes(slot) ? t("in the fight, died") : t("in the fight")))}
      {side.absent.map((a) => icon(a.slot, a.missed ? "away missed" : "away", `${t("{doing}, {n} m away", { doing: a.doing, n: fmt(a.distance, 0) })}${a.missed ? ` — ${t("the team needed everyone")}` : ""}`))}
      {side.dead.map((slot) => icon(slot, "dead", t("dead when the fight started")))}
    </span>
  );
}

interface Metric {
  key: string;
  label: string;
  value: (s: MatchSample) => number;
}

const METRICS: Metric[] = [
  { key: "souls", label: t("Souls"), value: (s) => s.net_worth },
  { key: "hero_damage", label: t("Hero damage"), value: (s) => s.hero_damage },
  { key: "objective_damage", label: t("Objective damage"), value: (s) => s.objective_damage },
  { key: "creep_damage", label: t("Trooper damage"), value: (s) => s.creep_damage },
  { key: "neutral_damage", label: t("Neutral camp damage"), value: (s) => s.neutral_damage },
  { key: "damage_taken", label: t("Damage taken"), value: (s) => s.damage_taken },
  { key: "mitigated", label: t("Damage mitigated"), value: (s) => s.mitigated },
  { key: "healing", label: t("Healing"), value: (s) => s.healing },
  { key: "kills", label: t("Kills"), value: (s) => s.kills },
  { key: "deaths", label: t("Deaths"), value: (s) => s.deaths },
  { key: "assists", label: t("Assists"), value: (s) => s.assists },
  { key: "last_hits", label: t("Last hits"), value: (s) => s.last_hits },
  { key: "denies", label: t("Denies"), value: (s) => s.denies },
];

const SPLIT_COLORS = ["#e2574c", "#f2b84b", "#26a69a", "#6b6f7a", "#2b2b2b"];
const inOrder = (taken: { time: number; name: string }[]) =>
  listed([...new Set(taken.map((o) => o.name))].map((name) => name + bracketed(taken.filter((o) => o.name === name).map((o) => clock(o.time)).join(COMMA))));

/** Buttons that jump to the headings of whatever the match screen is showing. */
function JumpBar({ watch }: { watch: string }) {
  const [titles, setTitles] = useState<string[]>([]);
  const headings = () => [...document.querySelectorAll<HTMLElement>(".match-main .group > h3")];
  useEffect(() => {
    // The heading's own text: past the picture some start with, without the counters some end with.
    const found = headings().map((h) => [...h.childNodes].map((n) => n.textContent?.trim()).find(Boolean) ?? "");
    setTitles((before) => (before.join("|") === found.join("|") ? before : found));
  }, [watch]);
  if (titles.length < 3) return null;
  return (
    <div className="jump-bar">
      {titles.map((title, i) => (
        <button key={i + title} onClick={() => headings()[i]?.parentElement?.scrollIntoView({ block: "start", behavior: "smooth" })}>
          {title}
        </button>
      ))}
    </div>
  );
}

/** The lane a player played, by where it runs on the map. */
const laneOf = (p: MatchPlayer) => (p.lane_name ? t("{name} lane", { name: p.lane_name }) : t("Lane"));

/** Clicks the match screen handles in one place: a heading shows or hides its explanation. */
function toggleDetails(e: MouseEvent<HTMLElement>) {
  const target = e.target as HTMLElement;
  if (target.closest("button, a, input, select")) return;
  const heading = target.closest(".group > h3");
  if (heading?.nextElementSibling?.classList.contains("muted")) heading.parentElement?.classList.toggle("help-open");
}

/** The biggest things a player could have done better, three at most, each with the points of the score it cost. */
function Lessons({ report, slot, onOpen }: { report: MatchReport; slot: number; onOpen: (slot: number, section: string) => void }) {
  const lessons = report.lessons.find(([s]) => s === slot)?.[1] ?? [];
  const player = report.players.find((p) => p.slot === slot);
  if (!player || lessons.length === 0) return null;
  return (
    <div className="group lessons">
      <h3>
        <img src={player.hero_icon} alt="" className="lessons-hero" />
        {t("Lessons for {hero}", { hero: player.hero_name })}
      </h3>
      <div className="lesson-list">
        {lessons.map((l, i) => (
          <div key={l.title} className="lesson">
            <span className="lesson-n">{i + 1}</span>
            <div>
              <b>{l.title}</b>
              <p>{l.detail}</p>
              <small className="muted">
                {t("Cost {n} points", { n: fmt(l.points, 1) })} ·{" "}
                <button className="link" onClick={() => onOpen(slot, l.section)}>
                  {t("Show")}
                </button>
              </small>
            </div>
          </div>
        ))}
      </div>
    </div>
  );
}

/** Copies a picture of a player's match to paste in a chat; saves it when the clipboard is not allowed. */
function MatchPicture({ report, slot }: { report: MatchReport; slot: number }) {
  const [note, setNote] = useState("");
  const hero = report.players.find((p) => p.slot === slot)?.hero_name ?? "";
  const copy = async () => {
    setNote(t("Working…"));
    try {
      const blob = await matchCard(report, slot);
      try {
        await navigator.clipboard.write([new ClipboardItem({ "image/png": blob })]);
        setNote(t("Match picture copied. Paste it into any chat"));
      } catch {
        const a = document.createElement("a");
        a.href = URL.createObjectURL(blob);
        a.download = `${report.match_id} ${hero}.png`;
        a.click();
        setNote(t("Match picture saved"));
      }
    } catch (e) {
      setNote(e instanceof Error ? e.message : String(e));
    }
  };
  return (
    <span className="match-picture">
      <button className="ghost small" onClick={copy} title={t("Copy {hero}'s match as a picture: the result, numbers, items and lessons", { hero })}>
        {t("Picture")}
      </button>
      {note && <small className="muted">{note}</small>}
    </span>
  );
}

/** The game's own picture of a rank tier. */
const rankImage = (badge: number) => `https://assets-bucket.deadlock-api.com/assets-api-res/images/ranks/rank${String(Math.floor(badge / 10)).padStart(2, "0")}_lg.webp`;

/** What a trip to another lane led to: "2 enemies died there, 1 to Haze. Haze died." */
function roamResult(r: MatchPlayer["roams"][number], hero: string): string {
  const deaths = r.enemy_deaths > 0 ? tn(r.enemy_deaths, "{n} enemy died there", "{n} enemies died there") : t("No enemy died there");
  const own = r.kills > 0 ? CLAUSE + t("{k} to {hero}", { k: r.kills, hero }) : "";
  return deaths + own + STOP + (r.died ? between(" ") + t("{hero} died", { hero }) + STOP : "");
}

/** A player's rank: the one the match records, or else their current one, marked as such. */
function RankChip({ player }: { player: MatchPlayer }) {
  if (player.badge <= 0 || !rankName(player.badge)) return null;
  const now = player.badge_from === "now";
  return (
    <span className={"rank-chip" + (now ? " now" : "")} title={now ? t("The player's rank now. This match doesn't record ranks, so they may have been a different rank at the time.") : t("The player's rank in this match.")}>
      <img src={rankImage(player.badge)} alt="" loading="lazy" />
      {rankName(player.badge)}
      {now && <small>{t("now")}</small>}
    </span>
  );
}

function Titles({ player }: { player: MatchPlayer }) {
  if (player.titles.length === 0) return null;
  return (
    <span className="titles">
      {player.titles.map((t) => (
        <i key={t.name} className={"title " + t.tone} title={t.what + COLON + t.value}>
          {t.name}
        </i>
      ))}
    </span>
  );
}

function TimeSplit({ player, duration }: { player: MatchPlayer; duration: number }) {
  return (
    <span className="time-split" title={player.time_split.map((t) => t.name + COLON + clock(t.amount)).join(" · ")}>
      {player.time_split.map((t, i) => (
        <i key={t.name} style={{ width: `${(t.amount / Math.max(duration, 1)) * 100}%`, background: SPLIT_COLORS[i] }} />
      ))}
    </span>
  );
}

/** Deaths, with the times a revive undid one shown next to them. */
const deathsText = (p: MatchPlayer) => (p.revives_at.length > 0 ? t("{n} (+{m} revived)", { n: p.deaths, m: p.revives_at.length }) : String(p.deaths));

/** Difference between the calculator and the game, as a class for coloring. */
function gap(game: number, calc: number | null): string {
  if (calc === null) return "";
  const off = Math.abs(calc - game) / Math.max(Math.abs(game), 1);
  return off < 0.01 || Math.abs(calc - game) < 1.5 ? "match" : off < 0.05 ? "near" : "off";
}

function PlayerDetail({
  report,
  player,
  color,
  names,
  onOpenBuild,
  onOpenMaster,
}: {
  report: MatchReport;
  player: MatchPlayer;
  color: string;
  names: Map<number, string>;
  onOpenBuild: (build: Build, target?: Build["target"]) => void;
  onOpenMaster: Props["onOpenMaster"];
}) {
  const accuracy = player.hero_shots > 0 ? (player.hero_hits / player.hero_shots) * 100 : null;
  const headshots = player.hero_hits > 0 ? (player.hero_headshots / player.hero_hits) * 100 : null;
  const minutes = Math.max(report.duration_s / 60, 1);
  const times = [0, ...player.timeline.map((s) => s.time)];
  const missed = report.fights.flatMap((f) => {
    const side = f.sides[player.team];
    const away = side?.absent.find((a) => a.slot === player.slot && a.missed);
    const other = f.sides[1 - player.team];
    return away && other
      ? [{ start: f.start, late: f.late, even: f.even, walkers: f.walkers, teamSouls: f.team_souls, own: side.present.length, enemy: other.present.length, lost: side.deaths.length, killed: other.deaths.length, ...away }]
      : [];
  });
  const soulNames = player.souls.map((s) => s.name);
  const soulSeries: Series[] = soulNames.map((name, i) => ({
    key: name,
    name,
    color: PART_COLORS[i % PART_COLORS.length],
    values: [0, ...player.timeline.map((s) => s.souls.find((x) => x.name === name)?.amount ?? 0)],
  }));
  return (
    <div className="match-detail">
      <div className="match-detail-head">
        <img src={player.hero_icon} alt="" />
        <div>
          <strong style={{ color }}>{player.hero_name}</strong>
          {player.player_name && <small className="player-name">{player.player_name}</small>}
          <RankChip player={player} />
          <small>
            {player.kills}/{player.deaths}/{player.assists} · {t("{n} souls", { n: fmt(player.net_worth) })} · {t("level {n}", { n: player.level })} · {TEAM_NAME[player.team]} ·{" "}
            {player.role}
          </small>
          <Titles player={player} />
          <small>
            {t("Scored most from {best}. Lost most in {worst}.", {
              best: listed(player.strengths.map((x) => x.name + bracketed(fmt(x.amount, 1)))),
              worst: listed(player.gaps.map((x) => x.name + bracketed(`−${fmt(x.amount, 1)}`))),
            })}
          </small>
        </div>
        <div className="open-against">
          <button onClick={() => onOpenBuild(player.build)}>{t("Open final build in the builder")}</button>
          <button
            title={t("Opens the master builder with this match's teams and lane, and puts what this player bought next to what it suggests")}
            onClick={() => onOpenMaster(masterPreset(report, player))}
          >
            {t("Compare with the master builder")}
          </button>
          <span title={t("Opens the final build with that enemy as the target, at their final health and resists, so you can see what the build does to them")}>
            <small>{t("against")}</small>
            {report.players
              .filter((o) => o.team !== player.team)
              .map((o) => {
                const last = o.timeline[o.timeline.length - 1];
                return (
                  <img
                    key={o.slot}
                    src={o.hero_icon}
                    alt={o.hero_name}
                    title={
                      last
                        ? `${o.hero_name}${COLON}${t("{h} health, {b}% bullet resist, {s}% spirit resist", { h: fmt(last.game_health, 0), b: fmt(last.bullet_resist, 0), s: fmt(last.spirit_resist, 0) })}`
                        : o.hero_name
                    }
                    onClick={() =>
                      last &&
                      onOpenBuild(player.build, { health: Math.round(last.game_health), bullet_resist: Math.round(last.bullet_resist), spirit_resist: Math.round(last.spirit_resist) })
                    }
                  />
                );
              })}
          </span>
        </div>
      </div>

      <div className="tiles">
        <div>
          <span>{t("Hero damage")}</span>
          <b>{fmt(player.hero_damage, 0)}</b>
        </div>
        <div>
          <span>{t("Objective damage")}</span>
          <b>{fmt(player.objective_damage, 0)}</b>
        </div>
        <div>
          <span>{t("Souls per minute")}</span>
          <b>{fmt(player.net_worth / minutes, 0)}</b>
        </div>
        <div>
          <span>{t("Damage taken")}</span>
          <b>{fmt(player.damage_taken, 0)}</b>
        </div>
        <div title={t("Healing on themselves / healing and barriers given to teammates")}>
          <span>{t("Healing: self / teammates")}</span>
          <b>
            {fmt(player.self_healing, 0)} / {fmt(player.teammate_support, 0)}
          </b>
        </div>
        <div title={t("{a} of {b} shots at heroes hit", { a: fmt(player.hero_hits, 0), b: fmt(player.hero_shots, 0) })}>
          <span>{t("Accuracy vs heroes")}</span>
          <b>{accuracy === null ? "–" : percent(fmt(accuracy, 1))}</b>
        </div>
        <div title={t("{a} of {b} hits were headshots", { a: fmt(player.hero_headshots, 0), b: fmt(player.hero_hits, 0) })}>
          <span>{t("Headshot share")}</span>
          <b>{headshots === null ? "–" : percent(fmt(headshots, 1))}</b>
        </div>
        <div>
          <span>{t("Last hits / denies")}</span>
          <b>
            {player.last_hits} / {player.denies}
          </b>
        </div>
        <div title={t("How many of the team fights they were alive for they joined")}>
          <span>{t("Team fights joined")}</span>
          <b>
            {player.fights_joined} / {player.fights_possible}
          </b>
        </div>
        <div title={t("Team fights they stayed away from while most of the enemy team was there and their own team was short")}>
          <span>{t("Fights the team had to take without them")}</span>
          <b className={player.fights_missed > 0 ? "warn" : ""}>{player.fights_missed}</b>
        </div>
        <div title={player.objectives_taken.map((o) => `${clock(o.time)} ${o.name}`).join("\n") || t("None")}>
          <span>{t("Objectives taken")}</span>
          <b>{player.objectives_taken.length}</b>
        </div>
        <div title={t("Team fights they were in that their team won (lost fewer players) or lost. Even fights don't count")}>
          <span>{t("Fights won / lost when there")}</span>
          <b>
            {player.fights_won} / {player.fights_lost}
          </b>
        </div>
        <div title={t("Team fights where they were the first of anyone to die")}>
          <span>{t("Died first in a team fight")}</span>
          <b className={player.first_deaths >= 3 ? "warn" : ""}>{player.first_deaths}</b>
        </div>
        <div title={t("Late-game team fights they were alive for but didn't join, whatever they were doing")}>
          <span>{t("Late-game fights skipped")}</span>
          <b className={player.late_fights_skipped > 0 ? "warn" : ""}>{player.late_fights_skipped}</b>
        </div>
      </div>

      <div className="group">
        <h3>{t("Macro habits")}</h3>
        <div className="tiles">
          <div
            title={t("{lane}, against {who}", { lane: laneOf(player), who: listed(player.lane_opponents.map((o) => names.get(o) ?? "?")) || t("nobody") })}
          >
            <span>{t("Souls at {time} vs lane opponent", { time: clock(player.lane_time) })}</span>
            <b>
              {fmt(player.lane_souls, 0)}{" "}
              <small className={player.lane_souls_diff < 0 ? "warn" : "good"}>{signed(player.lane_souls_diff)}</small>
            </b>
          </div>
          <div>
            <span>{t("Laning: last hits / denies / K / D")}</span>
            <b>
              {player.lane_last_hits} / {player.lane_denies} / {player.lane_kills} / {player.lane_deaths}
            </b>
          </div>
          <div title={t("{a} of {b} troopers that could have been last hit", { a: player.trooper_last_hits, b: player.possible_last_hits })}>
            <span>{t("Trooper last hits taken")}</span>
            <b>{percent(fmt(player.last_hit_pct, 0))}</b>
          </div>
          <div title={t("Souls they sat on instead of spending, on average over the match")}>
            <span>{t("Average unspent souls")}</span>
            <b>{fmt(player.avg_unspent_souls, 0)}</b>
          </div>
          <div title={t("Ability points they sat on instead of spending, on average over the match")}>
            <span>{t("Average unspent ability points")}</span>
            <b>{fmt(player.avg_unspent_ap, 1)}</b>
          </div>
          <div>
            <span>{t("Time dead")}</span>
            <b>
              {clock(player.dead_seconds)} <small>{percent(fmt((player.dead_seconds / Math.max(report.duration_s, 1)) * 100, 1))}</small>
            </b>
          </div>
          <div>
            <span>{t("Souls lost on death")}</span>
            <b>{fmt(player.souls_lost_on_death, 0)}</b>
          </div>
        </div>
        <div className="tiles">
          <div title={t("Damage they dealt to their lane opponents and took from them up to 9:00")}>
            <span>{t("Lane damage dealt / taken")}</span>
            <b>
              {fmt(player.lane_damage_dealt, 0)} / {fmt(player.lane_damage_taken, 0)}{" "}
              <small className={player.lane_damage_dealt < player.lane_damage_taken ? "warn" : "good"}>
                {signed(player.lane_damage_dealt - player.lane_damage_taken)}
              </small>
            </b>
          </div>
          <div title={t("Kills on their lane opponents and deaths to them up to 9:00")}>
            <span>{t("Against the lane opponents: K / D")}</span>
            <b>
              {player.lane_kills_on} / {player.lane_deaths_to}
            </b>
          </div>
          <div
            title={
              player.roams
                .map(
                  (r) =>
                    `${clock(r.start)} · ${t("roamed to {where} for {n}s", { where: r.name, n: r.seconds })}${STOP}${between(" ")}${roamResult(r, player.hero_name)}`,
                )
                .join("\n") || t("Stayed in the lane")
            }
          >
            <span>{t("Roams in the laning phase")}</span>
            <b>
              {player.roams.length}{" "}
              {player.roams.length > 0 && <small>{t("an enemy died in {n}", { n: player.roams.filter((r) => r.enemy_deaths > 0).length })}</small>}
            </b>
          </div>
          <div title={t("Team fights won by two or more players that led to nothing, after which this player went to neutral camps")}>
            <span>{t("Won a fight, then farmed")}</span>
            <b className={player.wins_farmed > 0 ? "warn" : ""}>{player.wins_farmed}</b>
          </div>
        </div>
        {player.roams.map((r) => (
          <div key={r.start} className={"insight " + (r.died ? "bad" : r.enemy_deaths > 0 ? "good" : "")}>
            <strong>
              {clock(r.start)} · {t("roamed to {where} for {n}s", { where: r.name, n: r.seconds })}
            </strong>
            <span>
              {roamResult(r, player.hero_name)}
            </span>
          </div>
        ))}
        <div className="time-split-row">
          <TimeSplit player={player} duration={report.duration_s} />
        </div>
        <div className="rank-legend">
          {player.time_split.map((part, i) => (
            <span key={part.name}>
              <i style={{ background: SPLIT_COLORS[i] }} />
              {part.name} {clock(part.amount)} ({percent(fmt((part.amount / Math.max(report.duration_s, 1)) * 100, 0))})
            </span>
          ))}
        </div>
      </div>

      <div className="group">
        <h3>{t("How the build fit the match")}</h3>
        {player.insights.map((i, n) => (
          <div key={n} className={"insight " + i.tone}>
            <strong>{i.title}</strong>
            <span>{i.text}</span>
          </div>
        ))}
      </div>

      {player.item_reasons.length > 0 && (
        <div className="group">
          <h3>{t("Who the items were bought against")}</h3>
          <div className="muted">
            {t(
              "Every item that answers enemies (a resist, a fire rate slow, healing reduction, resist reduction, an answer to an ability), judged by what the enemies were doing when it was bought. Up to 12:00 that means the lane{who} and all the damage they had dealt so far. After that it's the whole enemy team and the damage of the minutes before. Green means it fit, red means it didn't.",
              {
                who:
                  player.lane_opponents.length > 0
                    ? ` ${t("({lane}, against {who})", { lane: laneOf(player), who: listed(player.lane_opponents.map((slot) => names.get(slot) ?? "?")) })}`
                    : "",
              },
            )}
          </div>
          <table className="match-table compare timing">
            <thead>
              <tr>
                <th className="left">{t("Time")}</th>
                <th className="left">{t("Item")}</th>
                <th className="left">{t("Against")}</th>
                <th className="left">{t("What it does")}</th>
                <th className="left wide">{t("What the enemies were doing")}</th>
              </tr>
            </thead>
            <tbody>
              {player.item_reasons.map((r, i) => (
                <tr key={i}>
                  <td className="left">{clock(r.time)}</td>
                  <td className="left">
                    <span className="reason-item">
                      <img src={r.icon} alt="" loading="lazy" />
                      <b className={"timing-" + r.tone}>{r.item}</b>
                    </span>
                  </td>
                  <td className="left">{r.lane ? t("Lane") : t("Enemy team")}</td>
                  <td className="left short">{r.effect}</td>
                  <td className="left wide muted">{r.text}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}

      {player.build_timing.length > 0 && (
        <div className="group">
          <h3>{t("Build timing")}</h3>
          <div className="muted">
            {t(
              "When the match started calling for an item and when it came. The lane (rows marked Lane, up to 12:00) is judged against the lane opponents only. Everything after it is judged against the whole enemy team and the damage dealt since the lane ended. Within 4 minutes is on time (green). 10 minutes or more, or never, is late (red). The first big items are compared with the median of all twelve players. The Score column is what the row adds to \"Items bought against the enemy team\" in the ranking: 1 on time, 0.6 a little late, 0.3 very late, 0 never. A dash means it doesn't count, because a teammate covered it or it isn't an answer to the enemy.",
            )}
            {player.counter_score !== null ? ` ${t("{hero}'s average: {n}%.", { hero: player.hero_name, n: fmt(player.counter_score, 0) })}` : ""}
          </div>
          <table className="match-table compare timing">
            <thead>
              <tr>
                <th className="left">{t("What")}</th>
                <th>{t("Called for")}</th>
                <th>{t("Bought")}</th>
                <th>{t("Delay")}</th>
                <th>{t("Score")}</th>
                <th className="left wide">{t("Why")}</th>
              </tr>
            </thead>
            <tbody>
              {player.build_timing.map((row, i) => (
                <tr key={i}>
                  <td className="left">
                    <b className={"timing-" + row.tone}>{row.need}</b>
                    {row.item && <small> · {row.item}</small>}
                  </td>
                  <td>{row.needed_at !== null ? clock(row.needed_at) : "–"}</td>
                  <td>{row.bought_at !== null ? clock(row.bought_at) : t("never")}</td>
                  <td>
                    {row.needed_at !== null && row.bought_at !== null ? (row.bought_at > row.needed_at ? `+${clock(row.bought_at - row.needed_at)}` : t("in time")) : "–"}
                  </td>
                  <td>{row.credit !== null ? fmt(row.credit, 1) : "–"}</td>
                  <td className="left wide muted">{row.text}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}

      <ItemTimingPanel key={`timing-${report.match_id}-${player.slot}`} matchId={report.match_id} slot={player.slot} hero={player.hero_name} />
      <ItemPayoffPanel matchId={report.match_id} slot={player.slot} />
      <OrderComparePanel matchId={report.match_id} slot={player.slot} />

      {player.build_timing.some((row) => row.advice.length > 0) && (
        <div className="group">
          <h3>{t("Build suggestions")}</h3>
          <div className="muted">
            {t("For every answer that came late or never came: the item that would have covered it, and a rough idea of what it would have changed. The number comes from the damage actually dealt while the item was missing. For resists, the same damage is assumed to still come in. For resist reduction, it's assumed to be on every target hit, so take that number as the most it could have been.")}
          </div>
          {player.build_timing
            .filter((row) => row.advice.length > 0)
            .map((row, i) => (
              <div key={i} className="insight bad">
                <strong>
                  {row.need} · {t("needed since {time}", { time: clock(row.needed_at ?? 0) })} ·{" "}
                  {row.bought_at !== null ? t("{item} only came at {time}", { item: row.item ?? "", time: clock(row.bought_at) }) : t("never bought")}
                </strong>
                {row.advice.map((a) => (
                  <span key={a.item} className="advice">
                    <img src={a.icon} alt="" loading="lazy" />
                    <b>{a.item}</b>
                    <small>{t("{n} souls", { n: fmt(a.cost) })}</small>
                    <small>{a.effect}</small>
                    <span>{a.item === row.item ? t("Had it come on time: {note}.", { note: a.note }) : capital(a.note) + STOP}</span>
                  </span>
                ))}
                {row.spent_on.length > 0 && <span>{t("Meanwhile the souls went to {items}.", { items: listed(row.spent_on) })}</span>}
              </div>
            ))}
        </div>
      )}

      {player.objectives_taken.length > 0 && (
        <div className="group">
          <h3>{t("Objectives taken")}</h3>
          <div className="muted">
            {t("Enemy objectives {hero} was at when they fell, and what the rest of the team was doing at that moment.", { hero: player.hero_name })}
          </div>
          {player.objectives_taken.map((o) => {
            const fight = report.fights.find((f) => o.time + 10 >= f.start && o.time <= f.end + 20);
            const side = fight?.sides[player.team];
            const away = side?.absent.some((a) => a.slot === player.slot);
            const risky = Boolean(fight && away && fight.even);
            return (
              <div key={o.time + o.name} className={"insight " + (risky ? "bad" : fight && away ? "good" : "")}>
                <strong>
                  {clock(o.time)} · {o.name}
                  {risky ? ` · ${t("the fight should have come first")}` : ""}
                </strong>
                <span>
                  {fight && side
                    ? away
                      ? `${t("Taken while a team fight was going on elsewhere ({own} against {other}, started {time}). The team lost {lost} and killed {killed}.", {
                          own: side.present.length,
                          other: fight.sides[1 - player.team].present.length,
                          time: clock(fight.start),
                          lost: side.deaths.length,
                          killed: fight.sides[1 - player.team].deaths.length,
                        })}${
                          risky
                            ? ` ${t("The match was still even then (walkers {w1} v {w2}, souls {s1}k v {s2}k), so losing the fight would have cost more than this objective gave.", {
                                w1: fight.walkers[0],
                                w2: fight.walkers[1],
                                s1: fmt((fight.team_souls[0] ?? 0) / 1000, 0),
                                s2: fmt((fight.team_souls[1] ?? 0) / 1000, 0),
                              })}`
                            : fight.late
                              ? ` ${t("The team was clearly ahead or behind by then, so this counts as a trade.")}`
                              : ""
                        }`
                      : t("Taken right after a team fight {hero} was in (started {time}).", { hero: player.hero_name, time: clock(fight.start) })
                    : t("There was no team fight at the time.")}
                </span>
              </div>
            );
          })}
        </div>
      )}

      {player.enabled.length > 0 && (
        <div className="group">
          <h3>{t("Damage enabled for teammates")}</h3>
          <div className="muted">
            {t(
              "Roughly how much more damage teammates dealt because {hero} lowered the enemies' resists or made them take more damage: about {n} in all. The game doesn't record when a debuff was on someone. It's counted as on a target while {hero} was fighting that target, and for as long as it lasts afterwards.",
              { hero: player.hero_name, n: fmt(player.enabled_total, 0) },
            )}
          </div>
          {player.enabled.map((e) => (
            <div key={e.source} className="insight good">
              <strong>
                {e.source} · {e.effect} · {t("+{n} damage for teammates", { n: fmt(e.bonus, 0) })}
              </strong>
              <span>
                {t("Teammates dealt {a} damage of that kind while it was on the target, and {b} of it only exists because of the debuff.", { a: fmt(e.amplified, 0), b: fmt(e.bonus, 0) })}
                {SPACE}
                {e.by_teammate.map((m) => `${m.name} +${fmt(m.amount, 0)}`).join(COMMA) + STOP}
                {e.needs
                  ? ` ${t("Needs {what} to apply. This assumes it was on whenever {hero} was fighting, so take it as the most it could be.", { what: e.needs, hero: player.hero_name })}`
                  : ""}
              </span>
            </div>
          ))}
        </div>
      )}

      {report.deaths.some((d) => d.slot === player.slot) && (
        <div className="group">
          <h3>{t("Deaths")}</h3>
          <div className="muted">
            {t(
              "Who was around a second before each death, and where it happened. Caught means outside a team fight, no teammate within 40 m, and against two or more enemies or more than 50 m into the enemy's side. Dying in your own lane before both of its guardians have fallen is part of the lane (a gank, or a partner who went back) and never counts as caught. The last column is what the team went into while {hero} was still dead.",
              { hero: player.hero_name },
            )}
          </div>
          <DeathAnalysisPanel key={`${report.match_id}-${player.slot}`} matchId={report.match_id} slot={player.slot} hero={player.hero_name} />
          <table className="match-table compare timing">
            <thead>
              <tr>
                <th className="left">{t("Time")}</th>
                <th className="left">{t("Killed by")}</th>
                <th>{t("Numbers")}</th>
                <th>{t("Nearest teammate")}</th>
                <th>{t("Where")}</th>
                <th className="left">{t("Kind")}</th>
                <th className="left wide">{t("What the team went into without {hero}", { hero: player.hero_name })}</th>
              </tr>
            </thead>
            <tbody>
              {report.deaths
                .filter((d) => d.slot === player.slot)
                .map((d) => (
                  <tr key={d.time}>
                    <td className="left">{clock(d.time)}</td>
                    <td className="left">{names.get(d.killer) ?? "?"}</td>
                    <td>
                      {t("{a} v {b}", { a: d.allies + 1, b: d.enemies })}
                    </td>
                    <td>{d.nearest_ally_m !== null ? withUnit(fmt(d.nearest_ally_m, 0), " m") : t("none alive")}</td>
                    <td>{d.depth_m >= 0 ? t("{n} m enemy side", { n: fmt(d.depth_m, 0) }) : t("{n} m own side", { n: fmt(-d.depth_m, 0) })}</td>
                    <td className="left">
                      {d.in_fight ? (
                        t("team fight")
                      ) : d.caught ? (
                        <b className="timing-bad">{t("caught alone")}</b>
                      ) : d.in_lane && d.alone && d.enemies >= 2 ? (
                        t("outnumbered in lane")
                      ) : d.in_lane ? (
                        t("in lane")
                      ) : d.alone ? (
                        t("alone")
                      ) : (
                        t("skirmish")
                      )}
                    </td>
                    <td className="left wide">{d.cost.length > 0 ? <b className="timing-bad">{listed(d.cost)}</b> : "–"}</td>
                  </tr>
                ))}
            </tbody>
          </table>
        </div>
      )}

      <ReplayPanel key={`replay-${report.match_id}-${player.slot}`} matchId={report.match_id} slot={player.slot} hero={player.hero_name} />

      {report.mid_boss.length > 0 && (
        <div className="group">
          <h3>{t("Mid boss")}</h3>
          {report.mid_boss.map((b) => {
            const side = b.sides[player.team];
            const away = side.absent.find((a) => a.slot === player.slot);
            const there = side.present.includes(player.slot);
            const mine = b.team_claimed === player.team;
            return (
              <div key={b.time} className={"insight " + (away?.missed ? "bad" : there ? "good" : "")}>
                <strong>
                  {clock(b.time)} ·{" "}
                  {mine
                    ? b.stolen
                      ? t("rejuvenator stolen for the team")
                      : t("rejuvenator taken")
                    : b.stolen
                      ? t("rejuvenator stolen by the enemy")
                      : t("rejuvenator lost")}
                  {b.even ? ` · ${t("match even")}` : ""}
                </strong>
                <span>
                  {there
                    ? t(side.deaths.includes(player.slot) ? "{hero} was at the pit and died there ({own} against {other})." : "{hero} was at the pit ({own} against {other}).", {
                        hero: player.hero_name,
                        own: side.present.length,
                        other: b.sides[1 - player.team].present.length,
                      })
                    : away
                      ? `${t("At the pit it was {own} teammates against {other}. {hero} was {doing}, {n} m away.", {
                          hero: player.hero_name,
                          doing: away.doing,
                          n: fmt(away.distance, 0),
                          own: side.present.length,
                          other: b.sides[1 - player.team].present.length,
                        })}${away.missed ? ` ${t("Both teams were there, so everyone was needed.")}` : ""}`
                      : t("{hero} was dead.", { hero: player.hero_name })}
                </span>
              </div>
            );
          })}
        </div>
      )}

      {missed.length > 0 && (
        <div className="group">
          <h3>{t("Team fights without {hero}", { hero: player.hero_name })}</h3>
          <div className="muted">
            {t(
              "Fights most of the enemy team was in, where the team was short of players and {hero} was alive but not there. Being at an objective as it falls is a trade and doesn't count, except in a late-game fight while the match is still even. Late in the game, just hitting troopers or an objective that doesn't fall always counts.",
              { hero: player.hero_name },
            )}
          </div>
          {missed.map((m) => (
            <div key={m.start} className="insight bad">
              <strong>
                {clock(m.start)} · {t("{own} against {other}", { own: m.own, other: m.enemy })}
                {m.late ? ` · ${t("late game")}` : ""}
                {m.even
                  ? ` · ${t("match even (walkers {w1} v {w2}, souls {s1}k v {s2}k)", {
                      w1: m.walkers[0],
                      w2: m.walkers[1],
                      s1: fmt((m.teamSouls[0] ?? 0) / 1000, 0),
                      s2: fmt((m.teamSouls[1] ?? 0) / 1000, 0),
                    })}`
                  : ""}
              </strong>
              <span>
                {t("{hero} was {doing}, {n} m away. The team lost {lost} and killed {killed}.", { hero: player.hero_name, doing: m.doing, n: fmt(m.distance, 0), lost: m.lost, killed: m.killed })}
              </span>
            </div>
          ))}
        </div>
      )}

      <div className="group">
        <h3>{t("Kills and deaths")}</h3>
        <FightStrip
          duration={report.duration_s}
          kills={player.kills_at.map((k) => ({ time: k.time, label: names.get(k.other) ?? "?" }))}
          deaths={player.deaths_at.map((d) => ({ time: d.time, label: names.get(d.other) ?? "?" }))}
          revives={player.revives_at}
        />
        {player.revives_at.length > 0 && (
          <div className="muted">
            {t("Orange marks: {hero} went down but a revive brought them back ({times}). The game doesn't record these as deaths, the ranking does.", {
              hero: player.hero_name,
              times: player.revives_at.map(clock).join(COMMA),
            })}
          </div>
        )}
      </div>

      <div className="match-columns">
        <div className="group">
          <h3>{t("Where the souls came from")}</h3>
          <Bars rows={player.souls.map((s, i) => ({ key: s.name, name: s.name, amount: s.amount, color: PART_COLORS[i % PART_COLORS.length] }))} />
        </div>
        <div className="group">
          <h3>{t("Where the damage went")}</h3>
          <Bars
            rows={[
              { key: "hero", name: t("Enemy heroes"), amount: player.hero_damage, color: PART_COLORS[0] },
              { key: "objective", name: t("Objectives"), amount: player.objective_damage, color: PART_COLORS[1] },
              { key: "creep", name: t("Lane troopers"), amount: player.creep_damage, color: PART_COLORS[5] },
              { key: "neutral", name: t("Neutral camps"), amount: player.neutral_damage, color: PART_COLORS[6] },
            ]}
          />
        </div>
      </div>

      <div className="group">
        <h3>{t("Souls by source over time")}</h3>
        <LineChart times={times} series={soulSeries} height={220} />
      </div>

      <div className="group">
        <h3>{t("Map play")}</h3>
        <div className="tiles small">
          {player.macro_stats.map((s) => (
            <div key={s.name}>
              <span>{s.name}</span>
              <b>{fmt(s.amount, 0)}</b>
            </div>
          ))}
        </div>
      </div>

      <div className="group">
        <h3>{t("Purchases")}</h3>
        {player.unknown_items > 0 && (
          <div className="muted">{tn(player.unknown_items, "{n} item they bought isn't in the calculator's data. Press Update data.", "{n} items they bought aren't in the calculator's data. Press Update data.")}</div>
        )}
        <div className="match-items">
          {player.purchases.map((p, i) => (
            <div
              key={i}
              className={"match-item " + p.category + (p.sold_at !== null ? " sold" : "")}
              title={p.sold_at !== null ? t("Sold or upgraded at {time}", { time: clock(p.sold_at) }) : t("{n} souls", { n: fmt(p.cost) })}
            >
              <img src={p.icon} alt="" loading="lazy" />
              <span>{p.name}</span>
              <small>{clock(p.time)}</small>
            </div>
          ))}
        </div>
      </div>

      <div className="group">
        <h3>{t("Ability order")}</h3>
        <div className="match-items">
          {player.abilities.map((a, i) => (
            <div key={i} className="match-item spirit" title={a.tier === 0 ? t("Unlocked") : t("Upgrade {n}", { n: a.tier })}>
              <img src={a.icon} alt="" loading="lazy" />
              <span>
                {a.name} {a.tier === 0 ? "" : `T${a.tier}`}
              </span>
              <small>{clock(a.time)}</small>
            </div>
          ))}
        </div>
      </div>

      <div className="match-columns">
        <div className="group">
          <h3>{t("Damage to enemy heroes by source")}</h3>
          <Bars rows={player.damage_sources.map((s) => ({ key: s.name, name: s.name, amount: s.amount }))} />
        </div>
        <div className="group">
          <h3>{t("Healing by source")}</h3>
          <Bars rows={player.heal_sources.map((s) => ({ key: s.name, name: s.name, amount: s.amount, color: "var(--vitality)" }))} />
        </div>
      </div>

      <div className="group">
        <h3>{t("Calculator vs game")}</h3>
        <div className="muted">
          {t("What the game recorded at each point next to what the calculator gets for the build owned at that moment, permanent pickups included. When they differ, something temporary was usually going on: a buff, a conditional item, stolen stats.")}
        </div>
        <table className="match-table compare">
          <thead>
            <tr>
              <th>{t("Time")}</th>
              <th>{t("Level")}</th>
              <th>{t("Souls")}</th>
              <th>{t("Health (game)")}</th>
              <th>{t("Health (calc)")}</th>
              <th>{t("Spirit (game)")}</th>
              <th>{t("Spirit (calc)")}</th>
              <th>{t("Weapon % (game)")}</th>
              <th>{t("Weapon % (calc)")}</th>
              <th />
            </tr>
          </thead>
          <tbody>
            {player.timeline.map((s) => (
              <tr key={s.time}>
                <td>{clock(s.time)}</td>
                <td>{s.level}</td>
                <td>{fmt(s.net_worth)}</td>
                <td>{fmt(s.game_health, 0)}</td>
                <td className={gap(s.game_health, s.calc_health)}>{s.calc_health === null ? "–" : fmt(s.calc_health, 0)}</td>
                <td>{fmt(s.game_spirit, 0)}</td>
                <td className={gap(s.game_spirit, s.calc_spirit)}>{s.calc_spirit === null ? "–" : fmt(s.calc_spirit, 0)}</td>
                <td>{fmt(s.game_weapon, 0)}</td>
                <td className={gap(s.game_weapon, s.calc_weapon)}>{s.calc_weapon === null ? "–" : fmt(s.calc_weapon, 0)}</td>
                <td>
                  <button className="ghost small" title={t("Open the build as it was at this moment")} onClick={() => onOpenBuild(s.build)}>
                    {t("Open")}
                  </button>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </div>
  );
}

function Report({
  report,
  onOpenBuild,
  onOpenMaster,
}: {
  report: MatchReport;
  onOpenBuild: (build: Build, target?: Build["target"]) => void;
  onOpenMaster: Props["onOpenMaster"];
}) {
  const [section, setSection] = useState<"overview" | "lanes" | "graphs" | "player" | "habits" | "compare" | "duels" | "map" | "replay">("overview");
  const sections = useShown<HTMLDivElement>(section);
  const [selected, setSelected] = useState<number | null>(null);
  const [watchFrom, setWatchFrom] = useState<number | null>(null);
  const [metricKey, setMetricKey] = useState("souls");
  // The player's own slot in the match, from the account in Settings: where the Habits section starts.
  const [account] = useSetting(SETTINGS.account);
  const own = accountFrom(account);
  const me = report.players.find((p) => own !== null && String(p.account_id) === own);
  const mine = me?.slot ?? report.ranking[0]?.slot ?? report.players[0].slot;

  const colors = useMemo(() => {
    const map = new Map<number, string>();
    for (const team of [0, 1]) {
      report.players.filter((p) => p.team === team).forEach((p, i) => map.set(p.slot, PLAYER_COLORS[team][i % 6]));
    }
    return map;
  }, [report]);
  const names = useMemo(() => new Map(report.players.map((p) => [p.slot, p.hero_name])), [report]);
  const bySlot = useMemo(() => new Map(report.players.map((p) => [p.slot, p])), [report]);

  // Soul sources can be charted too, one metric per source.
  const metrics = useMemo(() => {
    const sources = new Set<string>();
    for (const p of report.players) for (const s of p.souls) sources.add(s.name);
    return [
      ...METRICS,
      ...[...sources].map((name) => ({
        key: "souls:" + name,
        label: t("Souls from {source}", { source: inside(name) }),
        value: (s: MatchSample) => s.souls.find((x) => x.name === name)?.amount ?? 0,
      })),
    ];
  }, [report]);
  const metric = metrics.find((m) => m.key === metricKey) ?? metrics[0];

  const times = [0, ...(report.players[0]?.timeline.map((s) => s.time) ?? [])];
  const playerSeries: Series[] = report.players.map((p) => ({
    key: p.slot,
    name: p.hero_name,
    color: colors.get(p.slot) ?? "#888",
    values: [0, ...p.timeline.map(metric.value)],
    bold: p.slot === selected,
  }));
  const teamTotal = (team: number) =>
    times.map((_, i) => report.players.filter((p) => p.team === team).reduce((a, p) => a + (playerSeries.find((s) => s.key === p.slot)?.values[i] ?? 0), 0));
  const totals = [teamTotal(0), teamTotal(1)];
  const markers: Marker[] = [
    ...report.objectives
      .filter((o) => o.destroyed_at !== null)
      .map((o) => ({
        time: o.destroyed_at as number,
        // The marker takes the color of the team that destroyed it.
        color: TEAM_COLOR[1 - o.team],
        label: `${TEAM_NAME[1 - o.team]} ${o.lane ? t("destroyed {team}'s {name} in the {lane} lane", { team: TEAM_NAME[o.team], name: o.name, lane: o.lane }) : t("destroyed {team}'s {name}", { team: TEAM_NAME[o.team], name: o.name })}`,
      })),
    ...report.mid_boss.map((b) => ({ time: b.time, color: "#e0e0e0", label: b.stolen ? t("Mid boss killed by {a}, {b} stole the rejuvenator", { a: TEAM_NAME[b.team_killed], b: TEAM_NAME[b.team_claimed] }) : t("Mid boss killed, {team} took the rejuvenator", { team: TEAM_NAME[b.team_claimed] }) })),
  ];

  const pick = (slot: string | number) => setSelected(Number(slot));
  const open = (slot: number) => {
    setSelected(slot);
    setSection("player");
  };
  const player = selected !== null ? bySlot.get(selected) ?? null : null;
  const partLabels = report.ranking[0]?.parts.map((p) => p.label) ?? [];

  return (
    <>
      <div className="match-title">
        <b>{t("Match {id}", { id: report.match_id })}</b>
        <span>
          {clock(report.duration_s)} · {dateTime(report.start_time)}
        </span>
        <span className="match-winner" style={{ ["--team" as string]: TEAM_COLOR[report.winning_team] }}>
          {t("{team} won", { team: TEAM_NAME[report.winning_team] })}
        </span>
        <MatchPicture report={report} slot={selected ?? mine} />
      </div>
      <MatchNotes matchId={report.match_id} />
      <div className="match-nav">
      <div className="side-tabs match-sections" ref={sections}>
        <button className={section === "overview" ? "on" : ""} onClick={() => setSection("overview")}>
          {t("Overview")}
        </button>
        <button className={section === "lanes" ? "on" : ""} onClick={() => setSection("lanes")}>
          {t("Lanes")}
        </button>
        <button className={section === "graphs" ? "on" : ""} onClick={() => setSection("graphs")}>
          {t("Graphs")}
        </button>
        <button className={section === "player" ? "on" : ""} onClick={() => setSection("player")}>
          {player ? t("Player: {hero}", { hero: player.hero_name }) : t("Player")}
        </button>
        <button className={section === "habits" ? "on" : ""} onClick={() => setSection("habits")} title={t("Where the time went, where on the map, the lane minute by minute and the match next to the player's average")}>
          {t("Habits")}
        </button>
        <button className={section === "compare" ? "on" : ""} onClick={() => setSection("compare")}>
          {t("Compare two players")}
        </button>
        <button className={section === "duels" ? "on" : ""} onClick={() => setSection("duels")}>
          {t("Duels")}
        </button>
        <button className={section === "map" ? "on" : ""} onClick={() => setSection("map")}>
          {t("Map")}
        </button>
        <button className={section === "replay" ? "on" : ""} onClick={() => (setWatchFrom(null), setSection("replay"))} title={t("Watch the match again on the minimap")}>
          {t("Replay")}
        </button>
      </div>
      <JumpBar watch={`${report.match_id}-${section}-${selected}`} />
      </div>

      {section === "overview" && (
        <>
          <Lessons report={report} slot={selected ?? mine} onOpen={(slot, to) => (setSelected(slot), setSection(to as typeof section))} />
          {report.story.length > 0 && (
            <div className="group">
              <h3>{t("The match in short")}</h3>
              <div className="muted">
                {t("Put together from the numbers below: the lanes at 9:00, how the soul lead moved, the fight or mid boss that swung it the most toward the winner within three minutes, the winners' best player, and where the losing team's numbers fell short.")}
              </div>
              <div className="story">
                {report.story.map((line) => (
                  <div key={line.title} className={"insight " + line.tone}>
                    <strong>{line.title}</strong>
                    <span>{line.text}</span>
                  </div>
                ))}
              </div>
            </div>
          )}

          <WinChance
            report={report}
            team={(bySlot.get(selected ?? mine) ?? report.players[0]).team}
            own={me !== undefined && me.team === (bySlot.get(selected ?? mine) ?? me).team}
            onWatch={(time) => (setWatchFrom(time), setSection("replay"))}
          />

          <div className="group">
            <h3>{t("Player ranking")}</h3>
            <div className="muted">
              {t("Everyone gets a score out of 100 from how close they came to the best value in the match. What counts most depends on the role: soaking up damage for a frontliner, healing teammates and setting up their damage for a support, kills without dying for an assassin, damage, objectives and souls for a marksman, damage and softened targets for a caster. Hover a role to see why they got it, or a colored part to see what it measures and the most it can give. Click a player for their details.")}
            </div>
            <div className="rank-legend">
              {partLabels.map((label, i) => (
                <span key={label}>
                  <i style={{ background: PART_COLORS[i % PART_COLORS.length] }} />
                  {label}
                </span>
              ))}
            </div>
            {report.ranking.map((r, i) => {
              const p = bySlot.get(r.slot);
              if (!p) return null;
              return (
                <div key={r.slot} className={`rank-row place-${Math.min(i + 1, 4)}` + (r.slot === selected ? " on" : "")} onClick={() => open(r.slot)}>
                  <span className="rank-place">{i === 0 ? "MVP" : i + 1}</span>
                  <img src={p.hero_icon} alt="" loading="lazy" />
                  <span className="rank-name">
                    <strong style={{ color: TEAM_COLOR[p.team] }}>
                      {p.hero_name}{" "}
                      <small className="role-tag" title={t("Scored as {role} ({why})", { role: inside(p.role), why: p.role_why })}>
                        {p.role}
                      </small>
                    </strong>
                    {p.player_name && <small className="player-name">{p.player_name}</small>}
                    <RankChip player={p} />
                    <small>
                      {p.kills}/{deathsText(p)}/{p.assists} · {t("{n} souls", { n: fmt(p.net_worth) })}
                      {p.game_mvp_rank !== null ? ` · ${t("game MVP #{n}", { n: p.game_mvp_rank })}` : ""}
                    </small>
                    <Titles player={p} />
                  </span>
                  <span className="rank-bar">
                    {r.parts.map((part, j) => (
                      <i
                        key={part.label}
                        style={{ width: `${part.points}%`, background: PART_COLORS[j % PART_COLORS.length] }}
                        title={`${part.label}${COLON}${fmt(part.value, 0)} → ${t("{a} of {b} points", { a: fmt(part.points, 1), b: fmt(part.max_points, 1) })}`}
                      />
                    ))}
                  </span>
                  <b className="rank-score">{fmt(r.score, 1)}</b>
                </div>
              );
            })}
          </div>

          {[0, 1].map((team) => (
            <table key={team} className="match-table">
              <thead>
                <tr>
                  <th className="left name" style={{ color: TEAM_COLOR[team] }}>
                    {TEAM_NAME[team]} {report.winning_team === team ? `· ${t("Victory")}` : ""}
                  </th>
                  <th>{t("K / D / A")}</th>
                  <th>{t("Souls")}</th>
                  <th>{t("Level")}</th>
                  <th>{t("Hero damage")}</th>
                  <th>{t("Objective damage")}</th>
                  <th>{t("Taken")}</th>
                  <th>{t("Healing")}</th>
                  <th>{t("Last hits")}</th>
                </tr>
              </thead>
              <tbody>
                {report.players
                  .filter((p) => p.team === team)
                  .map((p) => (
                    <tr key={p.slot} className={p.slot === selected ? "on" : ""} onClick={() => open(p.slot)}>
                      <td className="left">
                        <img src={p.hero_icon} alt="" loading="lazy" />
                        <span className="hero-cell">
                          {p.hero_name}
                          {p.player_name && <small className="player-name">{p.player_name}</small>}
                        </span>
                      </td>
                      <td>
                        {p.kills} / {deathsText(p)} / {p.assists}
                      </td>
                      <td>{fmt(p.net_worth)}</td>
                      <td>{p.level}</td>
                      <td>{fmt(p.hero_damage, 0)}</td>
                      <td>{fmt(p.objective_damage, 0)}</td>
                      <td>{fmt(p.damage_taken, 0)}</td>
                      <td>{fmt(p.healing, 0)}</td>
                      <td>{p.last_hits}</td>
                    </tr>
                  ))}
              </tbody>
            </table>
          ))}

          {report.players.some((p) => p.titles.length > 0) && (
            <div className="group">
              <h3>{t("Titles")}</h3>
              <div className="muted">
                {t("Whoever is alone at the top of something in the match gets a title for it. A tie gives none. The red ones are for things you'd rather not lead in. Under each of the top three are the three parts that earned them the most points.")}
              </div>
              <div className="title-grid">
                {report.ranking.flatMap((r) => {
                  const p = bySlot.get(r.slot);
                  return (p?.titles ?? []).map((title) => (
                    <div key={title.name} className={"title-card " + title.tone} onClick={() => p && open(p.slot)}>
                      <b>{title.name}</b>
                      <span>
                        <img src={p?.hero_icon} alt="" loading="lazy" />
                        <strong style={{ color: TEAM_COLOR[p?.team ?? 0] }}>{p?.hero_name}</strong>
                      </span>
                      <small>
                        {title.what}
                        {/* The number never stands alone on its line. */}
                        {"\u00a0·\u00a0"}
                        {title.value}
                      </small>
                    </div>
                  ));
                })}
              </div>
              {report.ranking.slice(0, 3).map((r, i) => {
                const p = bySlot.get(r.slot);
                if (!p) return null;
                return (
                  <div key={r.slot} className="insight good">
                    <strong>
                      #{i + 1} {p.hero_name + bracketed(inside(p.role) + CLAUSE + t("{n} points", { n: fmt(r.score, 1) }))}
                    </strong>
                    <span>
                      {t("Scored most from {best}. Lost most in {worst}.", {
                        best: listed(p.strengths.map((x) => x.name + bracketed(fmt(x.amount, 1)))),
                        worst: listed(p.gaps.map((x) => x.name + bracketed(`−${fmt(x.amount, 1)}`))),
                      })}
                    </span>
                  </div>
                );
              })}
            </div>
          )}

          {report.lanes.length > 0 && (
            <div className="group">
              <h3>{t("Lanes")}</h3>
              <div className="muted">
                {t("The laning phase up to 9:00, lane by lane. Players are placed by where they actually stood in the first minutes, not by the lane the game gave them, so lane swaps show up right. Kills and damage only count between lane opponents. A lane is won with a soul lead of 5% or more.")}
              </div>
              <div className="lanes">
                {report.lanes.map((lane) => (
                  <div key={lane.lane} className="lane-card">
                    <div className="lane-head">
                      <b>{lane.name}</b>
                      <span style={lane.winner !== null ? { color: TEAM_COLOR[lane.winner] } : undefined}>
                        {lane.winner !== null ? t("{team} won", { team: TEAM_NAME[lane.winner] }) : t("even")}
                      </span>
                    </div>
                    {lane.sides.map((side, team) => (
                      <div key={team} className={"lane-side" + (lane.winner === team ? " won" : "")} style={{ borderColor: TEAM_COLOR[team] }}>
                        <span className="fight-team">
                          {side.players.map((slot) => {
                            const p = bySlot.get(slot);
                            return p ? <img key={slot} src={p.hero_icon} alt={p.hero_name} title={p.hero_name} loading="lazy" onClick={() => open(slot)} /> : null;
                          })}
                        </span>
                        <span title={t("Souls at 9:00")}>
                          <b>{thousands(side.souls)}</b>
                        </span>
                        <span title={t("Last hits / denies at 9:00")}>
                          {side.last_hits} / {side.denies}
                        </span>
                        <span title={t("Kills on the lane opponents")}>{t("{n} K", { n: side.kills })}</span>
                        <span title={t("Hero damage dealt to the lane opponents")}>{t("{n} dmg", { n: fmt(side.damage, 0) })}</span>
                        <span title={t("When this side's guardian fell")} className={side.guardian_lost_at !== null ? "" : "muted"}>
                          {side.guardian_lost_at !== null ? t("guardian {time}", { time: clock(side.guardian_lost_at) }) : t("guardian held")}
                        </span>
                      </div>
                    ))}
                  </div>
                ))}
              </div>
            </div>
          )}

          <div className="group">
            <h3>{t("Macro habits")}</h3>
            <div className="muted">
              {t("In ranking order. Lane lead and unspent souls count toward the score too. Lane lead is how many souls they were ahead of the average lane opponent when the laning phase ended. The bar shows where their time went: fighting heroes, troopers and objectives, neutral camps, out of combat, dead (hover for the times).")}
            </div>
            <table className="match-table compare macro">
              <thead>
                <tr>
                  <th className="left">{t("Player")}</th>
                  <th title={t("How many souls they were ahead of the average lane opponent when the laning phase ended")}>{t("Lane lead")}</th>
                  <th title={t("Of the troopers they could have last hit, how many they did")}>{t("Last hits")}</th>
                  <th title={t("Souls they sat on, averaged over the match")}>{t("Unspent")}</th>
                  <th title={t("Time spent waiting to respawn")}>{t("Dead")}</th>
                  <th title={t("Souls lost on death")}>{t("Lost on death")}</th>
                  <th title={t("How many of the team fights they were alive for they joined")}>{t("Fights")}</th>
                  <th title={t("Enemy objectives they were at when they fell")}>{t("Objectives")}</th>
                  <th title={t("Items the match called for that came 10 minutes or more late, or never. Hover to see which")}>{t("Late items")}</th>
                  <th title={t("Deaths outside a team fight with no teammate within 40 m, against two or more enemies or deep on the enemy's side")}>{t("Caught")}</th>
                  <th title={t("Deaths outside a team fight that were followed by a team fight or a mid boss while they were still dead")}>{t("Left short")}</th>
                  <th title={t("Roughly how much extra damage teammates dealt thanks to this player's resist reductions")}>{t("Enabled")}</th>
                  <th className="left wide">{t("Time spent")}</th>
                </tr>
              </thead>
              <tbody>
                {report.ranking.map((r) => {
                  const p = bySlot.get(r.slot);
                  if (!p) return null;
                  return (
                    <tr key={p.slot} className={p.slot === selected ? "on" : ""} onClick={() => open(p.slot)}>
                      <td className="left">
                        <img src={p.hero_icon} alt="" loading="lazy" />
                        <span style={{ color: TEAM_COLOR[p.team] }}>{p.hero_name}</span>
                      </td>
                      <td className={p.lane_souls_diff < 0 ? "off" : "match"}>{signed(p.lane_souls_diff)}</td>
                      <td>{percent(fmt(p.last_hit_pct, 0))}</td>
                      <td>{fmt(p.avg_unspent_souls, 0)}</td>
                      <td>{clock(p.dead_seconds)}</td>
                      <td>{fmt(p.souls_lost_on_death, 0)}</td>
                      <td>
                        {p.fights_joined}/{p.fights_possible}
                      </td>
                      <td title={p.objectives_taken.map((o) => `${clock(o.time)} ${o.name}`).join("\n")}>{p.objectives_taken.length}</td>
                      <td title={p.build_timing.filter((row) => row.tone === "bad").map((row) => row.need + COLON + row.text).join("\n")}>
                        {p.build_timing.filter((row) => row.tone === "bad").length || "–"}
                      </td>
                      <td>{p.caught_deaths || "–"}</td>
                      <td>{p.costly_deaths ? <b className="warn">{p.costly_deaths}</b> : "–"}</td>
                      <td>{p.enabled_total > 0 ? `+${fmt(p.enabled_total, 0)}` : "–"}</td>
                      <td className="left wide">
                        <TimeSplit player={p} duration={report.duration_s} />
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>

          <div className="group">
            <h3>{t("Team fights")}</h3>
            <div className="muted">
              {t('Found from where the players were: at least five of them, two or more per side, fighting in the same place. Dimmed heroes were alive but somewhere else (hover to see what they were doing). A red outline marks someone the team needed, and greyed-out ones were dead. The kill count takes the color of the team that lost fewer players. In fights marked "late game" (from 25:00, or once a base objective has fallen), everyone alive who stayed away is marked, unless they were at an enemy objective as it fell. If the fight is also marked "even" (the teams within one walker of each other, or within 5% in souls before builds are full), not even that is an excuse, because losing it would cost more than the objective.')}
            </div>
            <table className="match-table compare fights">
              <thead>
                <tr>
                  <th className="left narrow">{t("Time")}</th>
                  <th className="left narrow">{t("Length")}</th>
                  <th className="left name" style={{ color: TEAM_COLOR[0] }}>
                    {TEAM_NAME[0]}
                  </th>
                  <th className="narrow">{t("Players")}</th>
                  <th className="narrow">{t("Kills")}</th>
                  <th title={t("Souls of the players on each side as the fight started, in thousands")}>{t("Souls there")}</th>
                  <th className="left">{t("First to die")}</th>
                  <th className="left name" style={{ color: TEAM_COLOR[1] }}>
                    {TEAM_NAME[1]}
                  </th>
                  <th className="left">{t("Objectives")}</th>
                  <th className="left" title={t("For a fight one team won by two or more players: what it took during the fight and the 90 seconds after, and which survivors went to neutral camps instead")}>
                    {t("After the win")}
                  </th>
                </tr>
              </thead>
              <tbody>
                {report.fights.map((f) => (
                  <tr key={f.start}>
                    <td className="left narrow">
                      {clock(f.start)}
                      {f.late && <small className="late-tag">{t("late game")}</small>}
                      {f.even && (
                        <small
                          className="late-tag even"
                          title={t("The match was even: walkers {w1} v {w2}, souls {s1}k v {s2}k", {
                            w1: f.walkers[0],
                            w2: f.walkers[1],
                            s1: fmt((f.team_souls[0] ?? 0) / 1000, 0),
                            s2: fmt((f.team_souls[1] ?? 0) / 1000, 0),
                          })}
                        >
                          {t("even")}
                        </small>
                      )}
                    </td>
                    <td className="left narrow">{t("{n}s", { n: f.end - f.start })}</td>
                    <td className="left">
                      <FightTeam side={f.sides[0]} players={bySlot} />
                    </td>
                    <td className="narrow">
                      {t("{a} v {b}", { a: f.sides[0].present.length, b: f.sides[1].present.length })}
                    </td>
                    <td className="narrow">
                      <b style={f.winner !== null ? { color: TEAM_COLOR[f.winner] } : undefined}>
                        {f.sides[1].deaths.length} : {f.sides[0].deaths.length}
                      </b>
                    </td>
                    <td>
                      {t("{a}k v {b}k", { a: fmt((f.souls[0] ?? 0) / 1000, 0), b: fmt((f.souls[1] ?? 0) / 1000, 0) })}
                    </td>
                    <td className="left">
                      {f.kills[0] ? (
                        <span style={{ color: TEAM_COLOR[bySlot.get(f.kills[0].victim)?.team ?? 0] }}>
                          {names.get(f.kills[0].victim)} <small>{clock(f.kills[0].time)}</small>
                        </span>
                      ) : (
                        "–"
                      )}
                    </td>
                    <td className="left">
                      <FightTeam side={f.sides[1]} players={bySlot} />
                    </td>
                    <td className="left">
                      {[0, 1]
                        .flatMap((team) => counted(f.objectives.filter((o) => o[0] === team).map((o) => o[1])).map((name) => ({ team, name })))
                        .map(({ team, name }, i) => (
                          <span key={i} style={{ color: TEAM_COLOR[team] }}>
                            {i > 0 && ", "}
                            {name}
                          </span>
                        ))}
                    </td>
                    <td className="left">
                      {f.follow && f.winner !== null ? (
                        f.follow.taken.length > 0 || f.follow.boss ? (
                          <span style={{ color: TEAM_COLOR[f.winner] }}>{[...counted(f.follow.taken), ...(f.follow.boss ? [t("Mid boss")] : [])].join(COMMA)}</span>
                        ) : (
                          <span className="fight-team">
                            <b className="warn">{t("nothing")}</b>
                            {f.follow.farming.map((slot) => {
                              const p = bySlot.get(slot);
                              return p ? <img key={slot} src={p.hero_icon} alt={p.hero_name} title={t("{hero} went to neutral camps", { hero: p.hero_name })} loading="lazy" /> : null;
                            })}
                          </span>
                        )
                      ) : (
                        ""
                      )}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
            {report.fights.length === 0 && <div className="muted">{t("No team fights found, or the match has no position data.")}</div>}
          </div>

          {report.mid_boss.length > 0 && (
            <div className="group">
              <h3>{t("Mid boss and rejuvenator")}</h3>
              <div className="muted">
                {t("Who was at the pit in the boss's last 30 seconds, going by where the players were. Dimmed heroes were alive but somewhere else (hover to see what they were doing). A red outline marks someone who was needed because both teams showed up, a dashed one someone who died fighting over it. Greyed-out heroes were dead. Below each kill is what the team with the rejuvenator made of it while it lasted.")}
              </div>
              {report.mid_boss.map((b) => {
                const own = b.team_claimed;
                const other = 1 - own;
                const paid = b.taken.length > 0;
                return (
                  <div key={b.time} className={"insight " + (paid ? "good" : b.lost.length > 0 ? "bad" : "")}>
                    <strong>
                      {clock(b.time)} ·{" "}
                      {b.stolen ? (
                        <>
                          <span style={{ color: TEAM_COLOR[b.team_killed] }}>{TEAM_NAME[b.team_killed]}</span> {t("killed the boss,")}
                          {SPACE}
                          <span style={{ color: TEAM_COLOR[own] }}>{TEAM_NAME[own]}</span> {t("stole the rejuvenator")}
                        </>
                      ) : (
                        <>
                          <span style={{ color: TEAM_COLOR[own] }}>{TEAM_NAME[own]}</span> {t("killed the boss and took the rejuvenator")}
                        </>
                      )}
                      {b.late && <small className="late-tag">{t("late game")}</small>}
                      {b.even && <small className="late-tag even">{t("even")}</small>}
                      {b.sides.some((side) => side.present.length === 0) && <small className="late-tag quiet">{t("uncontested")}</small>}
                    </strong>
                    <span>
                      {t("When it fell, walkers stood {w1} v {w2} and souls {s1}k v {s2}k.", {
                        w1: b.walkers[0],
                        w2: b.walkers[1],
                        s1: fmt((b.team_souls[0] ?? 0) / 1000, 0),
                        s2: fmt((b.team_souls[1] ?? 0) / 1000, 0),
                      })}
                    </span>
                    {[0, 1].map((team) => (
                      <span key={team} className="pit-side">
                        <b style={{ color: TEAM_COLOR[team] }}>{TEAM_NAME[team]}</b>
                        <FightTeam side={b.sides[team]} players={bySlot} />
                        <small>
                          {t("{n} at the pit", { n: b.sides[team].present.length })}
                          {b.sides[team].deaths.length > 0 ? CLAUSE + t("{n} died there", { n: b.sides[team].deaths.length }) : ""}
                          {b.sides[team].absent.length > 0 ? CLAUSE + t("{n} elsewhere", { n: b.sides[team].absent.length }) : ""}
                          {b.sides[team].dead.length > 0 ? CLAUSE + t("{n} already dead", { n: b.sides[team].dead.length }) : ""}
                        </small>
                      </span>
                    ))}
                    <span>
                      {paid
                        ? t("While it lasted (to {time}), {team} took {list}.", { time: clock(b.time + b.window_s), team: TEAM_NAME[own], list: inOrder(b.taken) })
                        : t("While it lasted (to {time}), {team} took no objective.", { time: clock(b.time + b.window_s), team: TEAM_NAME[own] })}
                      {SPACE}
                      {b.lost.length > 0 && t("It lost {list}.", { list: inOrder(b.lost) })}
                      {SPACE}
                      {t("Kills {a} to {b}, soul lead {lead}.", {
                        a: b.kills[own],
                        b: b.kills[other],
                        lead: signed(b.lead_change),
                      })}
                    </span>
                  </div>
                );
              })}
            </div>
          )}

          {report.deaths.some((d) => d.cost.length > 0) && (
            <div className="group">
              <h3>{t("Deaths that left the team short")}</h3>
              <div className="muted">
                {t("Deaths outside a team fight that were followed by a team fight or a mid boss while the player was still waiting to respawn. Caught means no teammate within 40 m, against two or more enemies or more than 50 m past the middle of the map on the enemy's side.")}
              </div>
              {report.deaths
                .filter((d) => d.cost.length > 0)
                .map((d) => {
                  const p = bySlot.get(d.slot);
                  return (
                    <div key={d.time + "-" + d.slot} className={"insight " + (d.caught ? "bad" : "")}>
                      <strong>
                        {clock(d.time)} · <span style={{ color: TEAM_COLOR[p?.team ?? 0] }}>{names.get(d.slot)}</span> {t("died to {hero}", { hero: names.get(d.killer) ?? "?" })}
                        {d.caught && <small className="late-tag">{t("caught")}</small>}
                      </strong>
                      <span>
                        {d.enemies === 0
                          ? d.allies > 0
                            ? t("{m} of them, with no enemy close by.", { m: d.allies + 1 })
                            : t("Alone, with no enemy close by either.")
                          : d.allies > 0
                            ? tn(d.enemies, "{m} of them against one enemy.", "{m} of them against {n} enemies.", { m: d.allies + 1 })
                            : tn(d.enemies, "Alone against one enemy.", "Alone against {n} enemies.")}
                        {SPACE}
                        {d.nearest_ally_m !== null ? t("The nearest teammate was {n} m away.", { n: fmt(d.nearest_ally_m, 0) }) : t("No teammate was alive.")}
                        {SPACE}
                        {d.depth_m >= 0 ? t("It happened {n} m past the middle, on the enemy's side.", { n: fmt(d.depth_m, 0) }) : t("It happened {n} m from the middle, on their own side.", { n: fmt(-d.depth_m, 0) })}
                      </span>
                      <span>
                        {t("{team} went into {what} without {hero}.", { team: TEAM_NAME[p?.team ?? 0], what: listed(d.cost), hero: names.get(d.slot) ?? "?" })}
                      </span>
                    </div>
                  );
                })}
            </div>
          )}

          <div className="group">
            <h3>{t("Objectives")}</h3>
            <div className="muted">
              {t("The heroes shown were at the objective in its last 20 seconds, so they're the ones who took it. A player who gets credit for this isn't blamed for a team fight going on at the same time.")}
            </div>
            <table className="match-table compare">
              <tbody>
                {[
                  ...report.objectives
                    .filter((o) => o.destroyed_at !== null)
                    .map((o) => ({
                      time: o.destroyed_at as number,
                      team: 1 - o.team,
                      text: o.lane
                        ? t("destroyed {team}'s {name} in the {lane} lane", { team: TEAM_NAME[o.team], name: o.name, lane: o.lane })
                        : t("destroyed {team}'s {name}", { team: TEAM_NAME[o.team], name: o.name }),
                      takers: o.takers,
                      players: o.player_damage + o.trooper_damage > 0 ? (o.player_damage / (o.player_damage + o.trooper_damage)) * 100 : null,
                    })),
                  ...report.mid_boss.map((b) => ({
                    time: b.time,
                    team: b.team_claimed,
                    text: b.stolen ? t("stole the rejuvenator ({team} killed the mid boss)", { team: TEAM_NAME[b.team_killed] }) : t("took the rejuvenator from the mid boss"),
                    takers: [] as number[],
                    players: null as number | null,
                  })),
                ]
                  .sort((a, b) => a.time - b.time)
                  .map((e, i) => (
                    <tr key={i}>
                      <td className="left narrow">{clock(e.time)}</td>
                      <td className="left">
                        <b style={{ color: TEAM_COLOR[e.team] }}>{TEAM_NAME[e.team]}</b> {e.text}
                      </td>
                      <td className="left">
                        <span className="fight-team">
                          {e.takers.map((slot) => {
                            const p = bySlot.get(slot);
                            return p ? <img key={slot} src={p.hero_icon} alt={p.hero_name} title={t("{hero} was there when it fell", { hero: p.hero_name })} loading="lazy" /> : null;
                          })}
                        </span>
                        {e.takers.length === 0 && e.players !== null && <span className="muted">{t("no player nearby, troopers finished it")}</span>}
                      </td>
                      <td title={t("How much of all the damage it took over the match came from players. The rest was troopers")}>
                        {e.players !== null ? t("{n}% of the damage by players", { n: fmt(e.players, 0) }) : ""}
                      </td>
                    </tr>
                  ))}
              </tbody>
            </table>
          </div>
        </>
      )}

      {section === "graphs" && (
        <>
          <label className="field inline">
            {t("Show")}
            <select value={metric.key} onChange={(e) => setMetricKey(e.target.value)}>
              {metrics.map((m) => (
                <option key={m.key} value={m.key}>
                  {m.label}
                </option>
              ))}
            </select>
          </label>
          <div className="group">
            <h3>{t("{metric}: every player over time", { metric: metric.label })}</h3>
            <div className="muted">{t("Dashed lines are fallen objectives and the mid boss. Click a name to highlight that player.")}</div>
            <LineChart times={times} series={playerSeries} markers={markers} height={320} onPick={pick} />
          </div>
          <div className="group">
            <h3>
              {t("{metric}: {a} lead over {b}", { metric: metric.label, a: TEAM_NAME[0], b: TEAM_NAME[1] })}
            </h3>
            <LineChart
              times={times}
              markers={markers}
              height={200}
              series={[{ key: "lead", name: t("{a} minus {b}", { a: TEAM_NAME[0], b: TEAM_NAME[1] }), color: "#e0e0e0", values: totals[0].map((v, i) => v - totals[1][i]) }]}
            />
          </div>
          <div className="match-columns">
            <div className="group">
              <h3>{t("{metric}: team totals", { metric: metric.label })}</h3>
              <LineChart
                times={times}
                height={220}
                series={[0, 1].map((team) => ({ key: team, name: TEAM_NAME[team], color: TEAM_COLOR[team], values: totals[team] }))}
              />
            </div>
            <div className="group">
              <h3>{t("{metric}: end of match", { metric: metric.label })}</h3>
              <Bars
                onPick={pick}
                rows={report.players.map((p) => ({
                  key: p.slot,
                  name: p.hero_name,
                  amount: playerSeries.find((s) => s.key === p.slot)?.values.slice(-1)[0] ?? 0,
                  color: colors.get(p.slot),
                  bold: p.slot === selected,
                }))}
              />
            </div>
          </div>
        </>
      )}

      {section === "lanes" && <MatchLanes report={report} onOpen={open} />}
      {section === "duels" && <MatchDuels report={report} />}
      {section === "map" && <MatchMap report={report} />}
      {section === "replay" && <MatchReplay report={report} focus={selected} start={watchFrom} />}
      {section === "habits" && <MatchHabits report={report} slot={selected ?? mine} onPick={setSelected} />}

      {section === "compare" && (
        <MatchCompare
          report={report}
          metrics={metrics}
          first={selected ?? report.ranking[0]?.slot ?? report.players[0].slot}
          second={report.ranking.find((r) => r.slot !== (selected ?? report.ranking[0]?.slot))?.slot ?? report.players[0].slot}
        />
      )}

      {section === "player" &&
        (player ? (
          <>
            <div className="player-picker">
              {report.players.map((p) => (
                <button key={p.slot} className={p.slot === selected ? "on" : ""} onClick={() => setSelected(p.slot)} title={p.hero_name}>
                  <img src={p.hero_icon} alt={p.hero_name} style={{ borderColor: TEAM_COLOR[p.team] }} />
                </button>
              ))}
            </div>
            <PlayerDetail report={report} player={player} color={colors.get(player.slot) ?? "inherit"} names={names} onOpenBuild={onOpenBuild} onOpenMaster={onOpenMaster} />
          </>
        ) : (
          <p className="muted">{t("Pick a player in the overview.")}</p>
        ))}
    </>
  );
}

export default function MatchView({ heroes, onOpenBuild, onOpenMaster, open }: Props) {
  const [matchId, setMatchId] = useState("");
  // Starts on the player's own account from Settings; another player's typed here is looked at without
  // changing it.
  const [mine] = useSetting(SETTINGS.account);
  const [accountId, setAccountId] = useState(() => readSetting(SETTINGS.account));
  useEffect(() => setAccountId(mine), [mine]);
  const [report, setReport] = useState<MatchReport | null>(null);
  const [history, setHistory] = useState<HistoryEntry[]>([]);
  const [notes] = useMatchNotes();
  const [tagFilter, setTagFilter] = useState("");
  const tags = allTags(notes);
  const shownHistory = tagFilter ? history.filter((h) => notes[h.match_id]?.tags.includes(tagFilter)) : history;
  const [local, setLocal] = useState<LocalScan | null>(null);
  const [status, setStatus] = useState("");
  // The last thing that failed, with what tries it again.
  const [failure, setFailure] = useState<{ error: unknown; retry: () => void } | null>(null);
  const [busy, setBusy] = useState(false);

  const loadMatch = async (id: string) => {
    const value = Number(id.trim());
    if (!Number.isInteger(value) || value <= 0) {
      setStatus(t("Type a match ID (digits only)."));
      return;
    }
    setBusy(true);
    setFailure(null);
    setStatus(t("Loading match…"));
    try {
      setReport(await api.fetchMatch(value));
      setMatchId(String(value));
      setStatus("");
    } catch (e) {
      setStatus("");
      setFailure({ error: e, retry: () => loadMatch(id) });
    } finally {
      setBusy(false);
    }
  };

  // A match handed over from elsewhere (the card after a match): opened once per hand-over.
  useEffect(() => {
    if (open) loadMatch(String(open.id));
  }, [open?.key]);

  const loadHistory = async () => {
    const id = accountId.trim();
    if (!/^\d+$/.test(id)) {
      setStatus(t("Type a Steam account ID (digits only)."));
      return;
    }
    setBusy(true);
    setFailure(null);
    setStatus(t("Loading match history…"));
    try {
      setHistory(await api.matchHistory(id));
      setStatus("");
    } catch (e) {
      setStatus("");
      setFailure({ error: e, retry: loadHistory });
    } finally {
      setBusy(false);
    }
  };

  const findLocal = async () => {
    setBusy(true);
    setFailure(null);
    setStatus(t("Looking through Steam's cache…"));
    try {
      setLocal(await api.findLocalMatches());
      setStatus("");
    } catch (e) {
      setStatus("");
      setFailure({ error: e, retry: findLocal });
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="match-view">
      <div className="match-bar">
        <label>
          {t("Match ID")}
          <input value={matchId} onChange={(e) => setMatchId(e.target.value)} onKeyDown={(e) => e.key === "Enter" && loadMatch(matchId)} />
        </label>
        <button disabled={busy} onClick={() => loadMatch(matchId)}>
          {t("Load match")}
        </button>
        <label title={t("Your SteamID. The long 7656… number and the short account ID both work. Lists your recent matches.")}>
          {t("Steam account ID")}
          <input value={accountId} onChange={(e) => setAccountId(e.target.value)} onKeyDown={(e) => e.key === "Enter" && loadHistory()} />
        </label>
        {mine.trim() && accountId.trim() !== mine.trim() && (
          <button className="ghost small" onClick={() => setAccountId(mine)} title={t("Back to your own account, from Settings")}>
            {t("My account")}
          </button>
        )}
        <button disabled={busy} onClick={loadHistory}>
          {t("Recent matches")}
        </button>
        {!WEB && (
          <button
            disabled={busy}
            onClick={findLocal}
            title={t("Looks in Steam's cache on this computer for matches you've opened in the game. Nothing is sent anywhere.")}
          >
            {t("Find matches on this PC")}
          </button>
        )}
        {status && <span className="status">{status}</span>}
      </div>
      {failure && <ErrorNote error={failure.error} onRetry={failure.retry} />}

      <div className="match-body">
        {local && (
          <div className="match-history">
            <h3>{t("Matches on this PC")}</h3>
            <p className="muted">{t("To see a match here, open its scoreboard once in the game. If its details are on this computer, it opens without asking the statistics service.")}</p>
            {local.matches.map((m) => (
              <button
                key={m.match_id}
                className={"history-row" + (report?.match_id === m.match_id ? " on" : "")}
                onClick={() => loadMatch(String(m.match_id))}
              >
                <span>
                  <strong>{t("Match {id}", { id: m.match_id })}</strong>
                  <small>{m.has_details ? t("details on this PC") : m.has_replay ? t("replay downloaded") : t("details opened")}</small>
                </span>
                <small>{m.seen_at > 0 ? date(m.seen_at) : ""}</small>
              </button>
            ))}
            {local.matches.length === 0 && (
              <p className="muted">
                {local.found
                  ? t(
                      "None of the {n} files in {folder} is a Deadlock match. The game puts one there when you open a match's details or download its replay. Do that once and search again.",
                      { n: fmt(local.files), folder: local.folder },
                    )
                  : t("Steam's cache folder wasn't found (looked in {folder}).", { folder: local.folder })}
              </p>
            )}
            {local.matches.length > 0 && <p className="muted">{t("From {folder}", { folder: local.folder })}</p>}
          </div>
        )}
        {history.length > 0 && (
          <div className="match-history">
            <h3>{t("Recent matches")}</h3>
            {tags.length > 0 && (
              <div className="history-filter">
                <select value={tagFilter} onChange={(e) => setTagFilter(e.target.value)}>
                  <option value="">{t("Every match")}</option>
                  {tags.map((x) => (
                    <option key={x} value={x}>
                      {x}
                    </option>
                  ))}
                </select>
                {tagFilter && (
                  <small className="muted">
                    {tn(shownHistory.length, "{n} match, {w} won", "{n} matches, {w} won", { w: shownHistory.filter((h) => h.won).length })}
                    {shownHistory.length > 0 && bracketed(percent(Math.round((shownHistory.filter((h) => h.won).length / shownHistory.length) * 100)))}
                  </small>
                )}
              </div>
            )}
            <div className="history-rows">
              {shownHistory.map((h) => (
                <button
                  key={h.match_id}
                  className={"history-row" + (h.won ? " won" : " lost") + (report?.match_id === h.match_id ? " on" : "")}
                  onClick={() => loadMatch(String(h.match_id))}
                >
                  <img src={h.hero_icon} alt="" loading="lazy" />
                  <span>
                    <strong>{h.hero_name}</strong>
                    <small>
                      {h.kills}/{h.deaths}/{h.assists} · {h.brawl ? "Street Brawl" : t("{n} souls", { n: fmt(h.net_worth) })} · {clock(h.duration_s)}
                    </small>
                  </span>
                  <small>
                    {h.won ? t("Win") : t("Loss")}
                    <br />
                    {date(h.start_time)}
                  </small>
                  {notes[h.match_id] && (
                    <span className="history-tags" title={notes[h.match_id].note}>
                      {notes[h.match_id].tags.map((x) => (
                        <i key={x}>{x}</i>
                      ))}
                      {notes[h.match_id].note && <i>✎</i>}
                    </span>
                  )}
                </button>
              ))}
            </div>
          </div>
        )}

        <div className="match-main" onClick={toggleDetails}>
          {report?.brawl ? (
            <BrawlMatch key={report.match_id} report={report} heroes={heroes} />
          ) : report ? (
            // A new match starts from the overview with nobody selected.
            <Report key={report.match_id} report={report} onOpenBuild={onOpenBuild} onOpenMaster={onOpenMaster} />
          ) : (
            <div className="empty-state">
              <span className="eyebrow">{t("Match analysis")}</span>
              <h2 className="screen-title">
                {t("Open a match.")}
                <small>{t("See what decided it.")}</small>
              </h2>
              <p className="muted">
                {t("Type a match ID to see the player ranking, how the match went, what everyone bought, where souls and damage came from, and how the calculator compares with the game. You'll find the match ID in the game's match history and in the watch tab.")}
              </p>
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
