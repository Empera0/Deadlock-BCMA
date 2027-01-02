import { useState } from "react";
import { BrawlPick, fmt, Hero, MatchPlayer, MatchReport, signed } from "../api";
import { bracketed, dateTime, t } from "../i18n";
import { accountFrom, SETTINGS, useSetting } from "../settings";
import { edgeClass, Steps, useBrawlGuide } from "./BrawlGuide";
import ErrorNote from "./ErrorNote";
import { clock } from "./MatchCharts";
import MatchNotes from "./MatchNotes";
import MatchShare from "./MatchShare";

const TEAM_NAME = ["Hidden King", "Archmother"].map((x) => t(x));
const TEAM_COLOR = ["#f2b84b", "#4fc3f7"];

/** The rounds a team won. */
export const roundsWon = (report: MatchReport, team: number) => (report.brawl?.rounds ?? []).filter((r) => r.winning_team === team).length;

/** What a player took before each round, with how each item does on the hero. */
function Taken({ report, player, hero }: { report: MatchReport; player: MatchPlayer; hero: Hero }) {
  const { guide, error, retry } = useBrawlGuide(hero.id);
  const taken = report.brawl?.taken.find(([slot]) => slot === player.slot)?.[1] ?? [];
  const edge = (pick: BrawlPick) => guide?.items.find((i) => i.item === pick.item)?.edge;
  const picked = taken
    .flatMap((x) => x.picks)
    .filter((p) => !p.given)
    .map((p) => ({ name: p.name, edge: edge(p) }))
    .filter((p): p is { name: string; edge: number } => p.edge !== undefined)
    .sort((a, b) => b.edge - a.edge);
  const average = picked.reduce((sum, p) => sum + p.edge, 0) / Math.max(picked.length, 1);
  const [best, worst] = [picked[0], picked[picked.length - 1]];
  return (
    <div className="group">
      <h3>{t("What {hero} took", { hero: player.hero_name })}</h3>
      <ErrorNote error={error} onRetry={retry} />
      {picked.length > 1 && (
        <p>
          {average >= 0
            ? t("With items like these, {hero} wins {n} points more often than with others at the same cost.", { hero: player.hero_name, n: fmt(average, 1) })
            : t("With items like these, {hero} wins {n} points less often than with others at the same cost.", { hero: player.hero_name, n: fmt(-average, 1) })}{" "}
          <span className="muted">{t("The best pick was {best} ({a}), the weakest {worst} ({b}).", { best: best.name, a: signed(best.edge, 1), worst: worst.name, b: signed(worst.edge, 1) })}</span>
        </p>
      )}
      <div className="brawl-taken">
        {taken.map((x, i) => (
          <div key={i}>
            <h4>{t("Round {n}", { n: i + 1 })}</h4>
            {x.picks.map((p, j) => {
              const points = edge(p);
              return (
                <div key={j} className={"brawl-pick" + (p.given ? " given" : "")} title={p.given ? t("Given by the game for an item that was used up in an upgrade") : undefined}>
                  <img className={p.category} src={p.icon} alt="" loading="lazy" />
                  <span>
                    {p.name}
                    {p.enhanced && <small className="brawl-enhanced">{t("enhanced")}</small>}
                  </span>
                  {points !== undefined && <b className={p.given ? "muted" : edgeClass(points)}>{signed(points, 1)}</b>}
                </div>
              );
            })}
            {x.picks.length === 0 && <p className="muted">{t("Nothing picked")}</p>}
            <Steps steps={x.points} hero={hero} />
          </div>
        ))}
      </div>
    </div>
  );
}

/** A Street Brawl match: the rounds, both teams, and what each player took before every round. The 6v6 analysis is about
 *  lanes, farming and the shop, and none of them are there. */
export default function BrawlMatch({ report, at, heroes }: { report: MatchReport; /** The player a link opens the match on. */ at?: number; heroes: Hero[] }) {
  const [account] = useSetting(SETTINGS.account);
  const own = accountFrom(account);
  const [selected, setSelected] = useState<number | null>(at ?? null);
  const found = report.players.find((p) => (selected !== null ? p.slot === selected : own !== null && String(p.account_id) === own));
  const player = found ?? report.players[0];
  const hero = heroes.find((h) => h.class_name === player.hero);
  return (
    <>
      <div className="match-title">
        <b>{t("Match {id}", { id: report.match_id })}</b>
        <span>
          Street Brawl · {clock(report.duration_s)} · {dateTime(report.start_time)}
        </span>
        <span className="match-winner" style={{ ["--team" as string]: TEAM_COLOR[report.winning_team] }}>
          {t("{team} won", { team: TEAM_NAME[report.winning_team] })}
          {bracketed(`${roundsWon(report, report.winning_team)}–${roundsWon(report, 1 - report.winning_team)}`)}
        </span>
        <MatchShare report={report} slot={found?.slot} />
      </div>
      <MatchNotes matchId={report.match_id} />
      <div className="brawl-strip">
        {report.brawl?.rounds.map((r, i) => (
          <div key={i} style={{ ["--team" as string]: TEAM_COLOR[r.winning_team] }}>
            <small>
              {t("Round {n}", { n: i + 1 })} · {clock(r.duration_s)}
            </small>
            <b>{TEAM_NAME[r.winning_team]}</b>
          </div>
        ))}
      </div>
      {[0, 1].map((team) => (
        <table key={team} className="match-table">
          <thead>
            <tr>
              <th className="left name" style={{ color: TEAM_COLOR[team] }}>
                {TEAM_NAME[team]} {report.winning_team === team ? `· ${t("Victory")}` : ""}
              </th>
              <th>{t("K / D / A")}</th>
              <th>{t("Hero damage")}</th>
              <th>{t("Taken")}</th>
              <th>{t("Healing")}</th>
            </tr>
          </thead>
          <tbody>
            {report.players
              .filter((p) => p.team === team)
              .map((p) => (
                <tr key={p.slot} className={p.slot === player.slot ? "on" : ""} onClick={() => setSelected(p.slot)}>
                  <td className="left">
                    <img src={p.hero_icon} alt="" loading="lazy" />
                    <span className="hero-cell">
                      {p.hero_name}
                      {p.player_name && <small className="player-name">{p.player_name}</small>}
                    </span>
                  </td>
                  <td>
                    {p.kills} / {p.deaths} / {p.assists}
                  </td>
                  <td>{fmt(p.hero_damage, 0)}</td>
                  <td>{fmt(p.damage_taken, 0)}</td>
                  <td>{fmt(p.healing, 0)}</td>
                </tr>
              ))}
          </tbody>
        </table>
      ))}
      <p className="muted">{t("Click a player to see what they took.")}</p>
      {hero && <Taken report={report} player={player} hero={hero} />}
    </>
  );
}
