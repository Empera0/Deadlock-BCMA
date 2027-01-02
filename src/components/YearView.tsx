import { fmt, GROWTH_STATS, GrowthStat, SessionGroup, signed, YearReport } from "../api";
import { LOCALE, SPACE, date, percent, t, tn } from "../i18n";
import { rankName } from "./MyHeroes";
import { groupNote, Groups } from "./SessionView";

const rate = (pct: number) => percent(fmt(pct, 0));
/** A growth stat as it is written. */
const stat = (key: GrowthStat, value: number) => (key === "win_rate" ? rate(value) : fmt(value, GROWTH_STATS.find(([k]) => k === key)?.[2] ?? 1));
const statName = (key: GrowthStat) => (key === "win_rate" ? t("Win rate") : t(GROWTH_STATS.find(([k]) => k === key)?.[1] ?? key));

interface Fact {
  label: string;
  value: string;
  note: string;
  tone?: string;
}

/** Numbers side by side, each under what it is. */
function Facts({ facts }: { facts: Fact[] }) {
  return (
    <dl className="year-facts">
      {facts.map((f) => (
        <div key={f.label}>
          <dt>{f.label}</dt>
          <dd className={f.tone}>{f.value}</dd>
          <dd className="year-note">{f.note}</dd>
        </div>
      ))}
    </dl>
  );
}

/** What differs by more than luck, in sentences: what went better than the rest of the year and what went worse. */
function StandsOut({ y }: { y: YearReport }) {
  const groups = [
    ...y.by_hero,
    ...y.by_length,
    // Of two that share the matches between them, the smaller one says it.
    ...y.by_kind.map(([a, b]) => (a.matches <= b.matches ? a : b)),
    ...y.by_place,
    ...y.by_streak,
    ...y.by_hour,
  ].map((g) => ({ g, text: groupNote(g, y.win_pct) }));
  const found = [...y.heroes.map((g) => ({ g, text: groupNote(g, y.win_pct, g.label) })), ...groups]
    .filter(({ g }) => g.clear)
    .sort((a, b) => Math.abs(b.g.diff) - Math.abs(a.g.diff))
    .map(({ g, text }) => ({ good: g.diff > 0, text }));
  const changed = (y.halves?.changes ?? [])
    .filter((c) => c.clear)
    .map((c) => ({ good: c.better, text: t("{stat}: {a} before {date}, {b} after.", { stat: statName(c.stat), a: stat(c.stat, c.before), b: stat(c.stat, c.after), date: date(y.halves!.at) }) }));
  const all = [...found, ...changed];
  if (all.length === 0) return <p className="mg-empty">{t("Nothing stands out. Every gap further down could just be luck.")}</p>;
  return (
    <div className="mg-fits year-out">
      {[true, false].map((good) => (
        <section key={String(good)}>
          <h3>{good ? t("Went better") : t("Went worse")}</h3>
          <ul className={good ? "better" : "worse"}>
            {all
              .filter((x) => x.good === good)
              .map((x) => (
                <li key={x.text}>{x.text}</li>
              ))}
          </ul>
          {!all.some((x) => x.good === good) && <p className="muted">{t("Nothing clear.")}</p>}
        </section>
      ))}
    </div>
  );
}

/** The height of the month with the most matches, px. */
const BAR = 130;

/** The matches of each month, won and lost, with the share won above. */
function Months({ y }: { y: YearReport }) {
  const most = Math.max(...y.months.map((m) => m.matches), 1);
  const name = (i: number, form: "short" | "narrow" | "long") => new Date(Date.UTC(y.year, i, 15)).toLocaleDateString(LOCALE, { month: form, timeZone: "UTC" });
  return (
    <div className="year-months">
      {y.months.map((m, i) => (
        <div key={i} title={`${name(i, "long")}: ${tn(m.matches, "{n} match, {w} won", "{n} matches, {w} won", { w: m.wins })}`}>
          <b className={m.matches < 5 ? "muted" : ""}>{m.matches > 0 ? rate((m.wins / m.matches) * 100) : ""}</b>
          <span style={{ height: m.matches > 0 ? Math.max(2, Math.round((m.matches / most) * BAR)) : 0 }}>
            {m.matches > m.wins && <i style={{ flexGrow: m.matches - m.wins }} />}
            {m.wins > 0 && <i className="won" style={{ flexGrow: m.wins }} />}
          </span>
          <em>{m.matches}</em>
          <small>
            <span className="year-short">{name(i, "short")}</span>
            <span className="year-narrow">{name(i, "narrow")}</span>
          </small>
        </div>
      ))}
    </div>
  );
}

function Heroes({ y }: { y: YearReport }) {
  const balance = (g: SessionGroup) => signed(g.wins * 2 - g.matches, 0);
  return (
    <table className="mg-table year-heroes">
      <thead>
        <tr>
          <th>{t("Hero")}</th>
          <th>{t("Matches")}</th>
          <th>{t("Win rate")}</th>
          <th title={t("How many more matches you won than lost on the hero")}>{t("Wins minus losses")}</th>
          {GROWTH_STATS.slice(0, 3).map(([key, label]) => (
            <th key={key}>{t(label)}</th>
          ))}
        </tr>
      </thead>
      <tbody>
        {y.heroes.map((h) => (
          <tr key={h.hero_id}>
            <td>
              <span className="tier-hero">
                <img src={h.icon} alt="" loading="lazy" />
                <span>{h.label}</span>
              </span>
            </td>
            <td>{fmt(h.matches)}</td>
            <td className={h.clear ? (h.diff > 0 ? "good" : "bad") : ""}>
              <b>{rate(h.win_pct)}</b>
            </td>
            <td>{balance(h)}</td>
            {GROWTH_STATS.slice(0, 3).map(([key, , digits]) => (
              <td key={key}>{fmt(h[key as "souls_min" | "deaths_10" | "kda"], digits)}</td>
            ))}
          </tr>
        ))}
        {y.other_heroes > 0 && (
          <tr>
            <td className="muted">{tn(y.other_heroes, "{n} hero with under 5 matches", "{n} heroes with under 5 matches")}</td>
            <td>{fmt(y.others.matches)}</td>
            <td className={y.others.clear ? (y.others.diff > 0 ? "good" : "bad") : ""}>
              <b>{rate(y.others.win_pct)}</b>
            </td>
            <td>{balance(y.others)}</td>
            <td colSpan={3} />
          </tr>
        )}
      </tbody>
    </table>
  );
}

/** A player's year: what stands out, the months, what changed between its halves, the heroes, and what the wins went with. */
export default function YearView({ report: y }: { report: YearReport }) {
  const facts: Fact[] = [
    { label: t("Matches"), value: fmt(y.matches), note: `${date(y.first)} – ${date(y.last)}` },
    { label: t("Hours played"), value: fmt(y.hours, 0), note: t("{n} minutes a match", { n: fmt((y.hours * 60) / y.matches, 0) }) },
    { label: t("Win rate"), value: rate(y.win_pct), note: y.before ? t("{year}: {p} over {n} matches", { year: y.year - 1, p: rate(y.before[1]), n: fmt(y.before[0]) }) : "" },
  ];
  if (y.ranks)
    facts.push({
      label: t("Rank"),
      value: y.ranks.first === y.ranks.last ? rankName(y.ranks.last) : `${rankName(y.ranks.first)} → ${rankName(y.ranks.last)}`,
      note: t("Highest: {rank}", { rank: rankName(y.ranks.best) }),
    });
  const overall = { overall: y.win_pct };
  return (
    <div className="session-view year-view">
      <Facts facts={facts} />
      <h3 className="mg-subtitle">{t("What stands out")}</h3>
      <StandsOut y={y} />
      <h3 className="mg-subtitle">
        {t("Month by month")}
        <span className="year-key">
          <i className="won" />
          {t("Won")}
          <i />
          {t("Lost")}
        </span>
      </h3>
      <Months y={y} />
      {y.halves && (
        <>
          <h3 className="mg-subtitle">{t("The two halves of your year")}</h3>
          <p className="muted">
            {t("Your matches before {date} against the ones from that day on, as many in each. Only heroes you played at least 3 times in both count ({h} {h|hero|heroes}, {n} matches), so switching heroes doesn't change these numbers. Patches still do.", {
              date: date(y.halves.at),
              h: y.halves.heroes,
              n: fmt(y.halves.matches),
            })}
          </p>
          <Facts
            facts={y.halves.changes.map((c) => ({
              label: statName(c.stat),
              value: `${stat(c.stat, c.before)} → ${stat(c.stat, c.after)}`,
              note: c.clear ? (c.better ? t("Better than before") : t("Worse than before")) : t("No clear change"),
              tone: c.clear ? (c.better ? "good" : "bad") : "",
            }))}
          />
        </>
      )}
      <h3 className="mg-subtitle">{t("Every hero")}</h3>
      <Heroes y={y} />
      <h3 className="mg-subtitle">{t("When you win")}</h3>
      <p className="muted">{t("The line on each bar is your overall win rate. Green and red rows are further from it than luck alone would put them.")}</p>
      <div className="session-grid">
        <Groups title={t("By how often you play the hero")} groups={y.by_hero} {...overall} />
        <Groups title={t("By how long the match took")} groups={y.by_length} {...overall} />
        <Groups title={y.by_kind.length > 2 ? t("By mode, side and day") : t("By side and day")} groups={y.by_kind.flat()} {...overall} />
        <Groups title={t("By which match of the session it was")} groups={y.by_place} {...overall} />
        <Groups title={t("After wins and losses in the same session")} groups={y.by_streak} {...overall} />
        <Groups title={t("By the time of day")} groups={y.by_hour} {...overall} />
      </div>
      <p className="muted">
        {t("These are the normal matches the statistics service knows, without the ones you left.")}
        {y.brawl > 0 && SPACE + tn(y.brawl, "Your {n} Street Brawl match isn't here.", "Your {n} Street Brawl matches aren't here.")}
      </p>
    </div>
  );
}
