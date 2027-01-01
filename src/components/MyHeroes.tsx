import { useEffect, useState } from "react";
import { api, fmt, Mastery, Mode, MyHeroes as Report, Versus, signed } from "../api";
import { gameName } from "../engineText";
import { SPACE, percent, t } from "../i18n";
import { SETTINGS, TIERS, useSetting } from "../settings";
import ErrorNote from "./ErrorNote";

type Key = "kills" | "deaths" | "assists" | "souls" | "damage" | "last_hits";
/** The values compared, and which way is better; translated where shown. */
const COLUMNS: [Key, string, "higher" | "lower", number][] = [
  ["kills", "Kills", "higher", 1],
  ["deaths", "Deaths", "lower", 1],
  ["assists", "Assists", "higher", 1],
  ["souls", "Souls", "higher", 0],
  ["damage", "Hero damage", "higher", 0],
  ["last_hits", "Last hits", "higher", 0],
];
/** Everyone gets the same souls in Street Brawl, so farming says nothing there. */
const BRAWL_COLUMNS = COLUMNS.filter(([key]) => key !== "souls" && key !== "last_hits");

/** A rank badge's name: the tier's name and its subrank. */
export function rankName(badge: number): string {
  const tier = TIERS[Math.floor(badge / 10) - 1];
  return tier ? `${gameName(tier)} ${badge % 10}` : "";
}

/** The ranks an average comes from, by name: one tier, or a span of badges. */
export function rankSpan(min: number, max: number | null): string {
  return max !== null && Math.floor(min / 10) === Math.floor(max / 10)
    ? gameName(TIERS[Math.floor(min / 10) - 1] ?? "")
    : `${rankName(min) || t("the lowest")} – ${max ? rankName(max) : t("the highest")}`;
}

/** The player's value, and how far it is from the average, colored by which way is better. */
function Cell({ v, better, digits, unit = (n: string) => n }: { v: Versus; better: "higher" | "lower"; digits: number; unit?: (n: string) => string }) {
  const diff = v.mine - v.average;
  // Within 5% of the average: neither.
  const near = Math.abs(diff) <= Math.abs(v.average) * 0.05;
  const good = better === "higher" ? diff > 0 : diff < 0;
  return (
    <td title={t("Average: {n}", { n: unit(fmt(v.average, digits)) })}>
      <b>{unit(fmt(v.mine, digits))}</b>
      <small className={near ? "muted" : good ? "good" : "bad"}>
        {unit(signed(diff, digits))}
      </small>
    </td>
  );
}

/** The heroes the player plays in a mode, each beside the average player of the player's rank on it. */
export default function MyHeroes({ mode, badge, maxBadge, onOpen }: { mode: Mode; badge: number; maxBadge: number | null; onOpen: (heroId: number) => void }) {
  const [account] = useSetting(SETTINGS.account);
  const [report, setReport] = useState<Report | null>(null);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const [attempt, setAttempt] = useState(0);

  useEffect(() => setReport(null), [mode]);
  useEffect(() => {
    if (!account.trim()) return;
    let stale = false;
    setBusy(true);
    setError("");
    api
      .myHeroes(mode, account.trim(), badge, maxBadge)
      .then((r) => !stale && setReport(r))
      .catch((e) => !stale && setError(String(e)))
      .finally(() => !stale && setBusy(false));
    return () => {
      stale = true;
    };
  }, [mode, account, badge, maxBadge, attempt]);

  if (!account.trim()) return <p className="muted">{t("Set your Steam account ID in Settings to see your heroes here.")}</p>;
  const range = (r: Report) => rankSpan(r.min_badge, r.max_badge);
  return (
    <>
      {busy && <p className="muted">{t("Working…")}</p>}
      <ErrorNote error={error} onRetry={() => setAttempt((a) => a + 1)} />
      {report && (
        <>
          <p className="muted">
            {mode === "street_brawl"
              ? t("Each hero is next to the average Street Brawl player on it over the last 30 days. Your numbers come from all your Street Brawl matches on the hero.")
              : report.badge >= 10
              ? t("Your rank is {rank}. Each hero is next to the average {tier} player on it over the last 30 days. Your numbers come from all your matches on the hero.", { rank: rankName(report.badge), tier: range(report) })
              : t("You have no rank yet, so each hero is next to the average player of the ranks chosen above ({tier}) over the last 30 days. Your numbers come from all your matches on the hero.", { tier: range(report) })}
            {SPACE}
            {t("Green is better than the average, red is worse. The small number is the difference per match.")}
          </p>
          {report.heroes.length === 0 && <p className="muted">{t("No matches found for this account.")}</p>}
          {report.heroes.length > 0 && <MasteryTable mode={mode} heroes={report.heroes} onOpen={onOpen} />}
        </>
      )}
    </>
  );
}

/** The player's heroes, each beside the average player of the rank on it. */
export function MasteryTable({ mode = "normal", heroes, onOpen }: { mode?: Mode; heroes: Mastery[]; onOpen?: (heroId: number) => void }) {
  const columns = mode === "street_brawl" ? BRAWL_COLUMNS : COLUMNS;
  return (
    <table className="hero-tiers my-heroes">
      <thead>
        <tr>
          <th>{t("Hero")}</th>
          <th>{t("Matches")}</th>
          <th>{t("Win rate")}</th>
          {columns.map(([key, label]) => (
            <th key={key}>{t(label)}</th>
          ))}
          <th>{t("Accuracy")}</th>
        </tr>
      </thead>
      <tbody>
        {heroes.map((h: Mastery) => (
          <tr key={h.hero_id}>
            <td>
              {onOpen ? (
                <button className="ghost small tier-hero" onClick={() => onOpen(h.hero_id)} title={t("Open the page of {hero}", { hero: h.name })}>
                  <img src={h.icon} alt="" loading="lazy" />
                  <span>{h.name}</span>
                </button>
              ) : (
                <span className="tier-hero">
                  <img src={h.icon} alt="" loading="lazy" />
                  <span>{h.name}</span>
                </span>
              )}
            </td>
            <td>{fmt(h.matches)}</td>
            <Cell v={h.win_rate} better="higher" digits={0} unit={percent} />
            {columns.map(([key, , better, digits]) => (
              <Cell key={key} v={h[key]} better={better} digits={digits} />
            ))}
            {h.accuracy ? <Cell v={h.accuracy} better="higher" digits={0} unit={percent} /> : <td className="muted">–</td>}
          </tr>
        ))}
      </tbody>
    </table>
  );
}
