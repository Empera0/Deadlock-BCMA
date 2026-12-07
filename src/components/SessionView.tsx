import { fmt, SessionGroup, SessionReport } from "../api";
import { percent, t } from "../i18n";

function Groups({ title, groups, overall }: { title: string; groups: SessionGroup[]; overall: number }) {
  // Win rates sit between about 25% and 85%: the bars span that, so the differences show.
  const at = (pct: number) => Math.max(0, Math.min(100, ((pct - 25) / 60) * 100));
  return (
    <section className="group session-groups">
      <h3>{title}</h3>
      {groups.map((g) => (
        <div key={g.label} className={"session-row" + (g.clear ? (g.diff < 0 ? " bad" : " good") : "")}>
          <span>{t(g.label)}</span>
          <span className="session-bar" title={t("{n} matches, {w} won", { n: g.matches, w: g.wins })}>
            <i style={{ width: `${g.matches > 0 ? at(g.win_pct) : 0}%` }} />
            <em style={{ left: `${at(overall)}%` }} />
          </span>
          <b>{g.matches > 0 ? percent(fmt(g.win_pct, 0)) : "–"}</b>
          <small className="muted">
            {t("{n} matches", { n: g.matches })} · {t("{d} deaths", { d: fmt(g.deaths, 1) })}
          </small>
        </div>
      ))}
    </section>
  );
}

/** How the player does over a sitting: by the match's place in the session, after wins and losses, by the hour. */
export default function SessionView({ report }: { report: SessionReport }) {
  const notes = [...report.by_place, ...report.by_streak, ...report.by_hour]
    .filter((g) => g.clear)
    .sort((a, b) => a.diff - b.diff)
    .map((g) =>
      t(g.diff < 0 ? "{group}: {p} won in {n} matches, {d} points below your {o}." : "{group}: {p} won in {n} matches, {d} points above your {o}.", {
        group: t(g.label),
        p: percent(fmt(g.win_pct, 0)),
        n: g.matches,
        d: fmt(Math.abs(g.diff), 0),
        o: percent(fmt(report.win_pct, 0)),
      }),
    );
  return (
    <div className="session-view">
      <div className="group">
        <h3>{t("Your sessions")}</h3>
        <p>
          {t("{m} normal matches of the last half year in {s} sessions (a new session starts after an hour without a match), {p} a session on average. You won {w} of them.", {
            m: report.matches,
            s: report.sessions,
            p: fmt(report.per_session, 1),
            w: percent(fmt(report.win_pct, 0)),
          })}
        </p>
        {notes.length > 0 ? (
          <ul className="session-notes">
            {notes.map((n) => (
              <li key={n}>{n}</li>
            ))}
          </ul>
        ) : (
          <p className="muted">{t("No clear difference: every group's win rate is within what chance makes with that many matches. The bars show where each one stands.")}</p>
        )}
        <p className="muted">{t("The line on each bar is your overall win rate. Green and red rows differ from it by more than chance would make with their matches.")}</p>
      </div>
      <div className="session-grid">
        <Groups title={t("By the match's place in the session")} groups={report.by_place} overall={report.win_pct} />
        <Groups title={t("After wins and losses in the same session")} groups={report.by_streak} overall={report.win_pct} />
        <Groups title={t("By the time of day")} groups={report.by_hour} overall={report.win_pct} />
      </div>
    </div>
  );
}
