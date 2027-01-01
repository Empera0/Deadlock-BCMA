import { useEffect, useState } from "react";
import { api, fmt, MetaReport, MetaShiftRow, Mode, signed } from "../api";
import { date, percent, SPACE, t } from "../i18n";
import ErrorNote from "./ErrorNote";

/** Rows shown per list before "show all". */
const SHOWN = 12;


function Rows({ rows, kind }: { rows: MetaShiftRow[]; kind: "heroes" | "items" }) {
  const [all, setAll] = useState(false);
  const [clearOnly, setClearOnly] = useState(true);
  const list = rows.filter((r) => !clearOnly || r.clear);
  const shown = all ? list : list.slice(0, SHOWN);
  return (
    <>
      <label className="field inline">
        <input type="checkbox" checked={clearOnly} onChange={(e) => setClearOnly(e.target.checked)} />
        {t("Only clear changes")}
      </label>
      {list.length === 0 && <p className="muted">{t("No clear change. With this many matches, every difference here could just be luck.")}</p>}
      {list.length > 0 && (
        <table className="match-table meta-table">
          <thead>
            <tr>
              <th className="left">{kind === "heroes" ? t("Hero") : t("Item")}</th>
              <th>{t("Win rate before")}</th>
              <th>{t("After")}</th>
              <th>{t("Change")}</th>
              <th>{t("Picked before")}</th>
              <th>{t("After")}</th>
              <th>{t("Matches after")}</th>
            </tr>
          </thead>
          <tbody>
            {shown.map((r) => (
              <tr key={r.key}>
                <td className="left">
                  <img src={r.icon} alt="" loading="lazy" className="meta-icon" />
                  {r.name}
                  {kind === "items" && <small className="muted"> {fmt(r.cost)}</small>}
                  {!r.clear && <small className="muted" title={t("With this many matches, this could just be luck.")}> ~</small>}
                </td>
                <td>{percent(fmt(r.win_before, 1))}</td>
                <td>{percent(fmt(r.win_after, 1))}</td>
                <td className={r.clear ? (r.win_change > 0 ? "good" : "bad") : "muted"}>
                  <b>{signed(r.win_change, 1)}</b>
                </td>
                <td>{percent(fmt(r.pick_before, 1))}</td>
                <td className="muted">
                  {percent(fmt(r.pick_after, 1))} ({signed(r.pick_change, 1)})
                </td>
                <td>{fmt(r.matches_after)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
      {list.length > SHOWN && (
        <button className="ghost small" onClick={() => setAll(!all)}>
          {all ? t("Show fewer") : t("Show all {n}", { n: list.length })}
        </button>
      )}
    </>
  );
}

/** What a patch did: every hero's and item's win and pick rate in the days before it beside the days after it. */
export default function MetaShift({ mode, badge, maxBadge }: { mode: Mode; badge: number; maxBadge: number | null }) {
  const [patch, setPatch] = useState<number | null>(null);
  const [report, setReport] = useState<MetaReport | null>(null);
  const [error, setError] = useState<unknown>(null);
  const [busy, setBusy] = useState(false);
  const [attempt, setAttempt] = useState(0);
  const [view, setView] = useState<"heroes" | "items">("heroes");

  useEffect(() => setReport(null), [mode]);
  useEffect(() => {
    let stale = false;
    setBusy(true);
    setError(null);
    api
      .metaShift(mode, patch, badge, maxBadge)
      .then((r) => !stale && setReport(r))
      .catch((e) => !stale && setError(e))
      .finally(() => !stale && setBusy(false));
    return () => {
      stale = true;
    };
  }, [mode, patch, badge, maxBadge, attempt]);

  const days = report ? { before: report.days_before, after: report.days_after, day: date(report.patch.day) } : undefined;
  return (
    <div className="meta-shift">
      <div className="draft-bar">
        <label className="field inline">
          {t("Patch")}
          <select value={report?.patch.day ?? ""} onChange={(e) => setPatch(Number(e.target.value))}>
            {(report?.patches ?? []).map((p) => (
              <option key={p.day} value={p.day}>
                {p.title}
              </option>
            ))}
          </select>
        </label>
        <div className="segmented">
          <button className={view === "heroes" ? "on" : ""} onClick={() => setView("heroes")}>
            {t("Heroes")}
          </button>
          <button className={view === "items" ? "on" : ""} onClick={() => setView("items")}>
            {t("Items")}
          </button>
        </div>
        {busy && <span className="muted">{t("Working…")}</span>}
      </div>
      <ErrorNote error={error} onRetry={() => setAttempt((a) => a + 1)} />
      {report && (
        <>
          <p className="muted">
            {mode === "street_brawl"
              ? t("Street Brawl matches of the {before} days before the patch of {day} next to the {after} days after it.", days)
              : t("The {before} days before the patch of {day} next to the {after} days after it, in the ranks you chose.", days)}
            {SPACE}
            {t(
              "The patch day itself is left out. A change counts as clear when it's bigger than luck would make it with that many matches. The rest are marked ~. The patch isn't the only thing that moves a win rate: when a lot of new players pick up a hero, its win rate can drop without the hero getting weaker.",
            )}
          </p>
          {report.days_after < 3 && <p className="bad">{t("Only {n} days of matches since the patch so far. The numbers will move as more come in.", { n: report.days_after })}</p>}
          <Rows key={view + report.patch.day} rows={view === "heroes" ? report.shift.heroes : report.shift.items} kind={view} />
        </>
      )}
    </div>
  );
}
