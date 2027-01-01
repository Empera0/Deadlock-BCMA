import { useEffect, useMemo, useState } from "react";
import { api, fmt, Hero, HeroTier, Mode } from "../api";
import HeroPage from "./HeroPage";
import ItemTiers from "./ItemTiers";
import MyHeroes from "./MyHeroes";
import MetaShift from "./MetaShift";
import { named } from "../engineText";
import { percent, t } from "../i18n";
import { SETTINGS, useSetting } from "../settings";
import ErrorNote from "./ErrorNote";
import RankRange from "./RankRange";

type Key = "ranked_rate" | "pick_rate" | "ban_share" | "kda" | "net_worth" | "damage" | "matches";
/** The columns a list can be sorted by; translated where shown. */
const COLUMNS: [Key, string, string][] = [
  ["ranked_rate", "Win rate", "Its win rate. For the ranking, a hero with few matches is moved toward 50%, so a lucky run can't put it on top"],
  ["pick_rate", "Picked", "How many of the matches it's in"],
  ["ban_share", "Banned", "Its share of all bans"],
  ["kda", "K / D / A", "Its players' kills, deaths and assists per match"],
  ["net_worth", "Souls", "Its players' souls per match"],
  ["matches", "Matches", "Matches it was played in"],
];
/** Nobody is banned in Street Brawl, and everyone has the same souls. */
const BRAWL_COLUMNS: [Key, string, string][] = [
  ...COLUMNS.filter(([key]) => key !== "ban_share" && key !== "net_worth" && key !== "matches"),
  ["damage", "Hero damage", "The damage its players do to heroes per match"],
  ["matches", "Matches", "Matches it was played in"],
];
/** Hero types; translated where shown. */
const TYPES = ["brawler", "marksman", "mystic", "assassin", "healer"];

const kda = (h: HeroTier) => (h.kills + h.assists) / Math.max(h.deaths, 1);

/** Every hero at the chosen ranks: how often it wins, is picked and banned, and what its players average. */
export default function TiersView({ heroes, onBuild }: { heroes: Hero[]; onBuild: (heroClass: string) => void }) {
  const [view, setView] = useState<"heroes" | "items" | "mine" | "meta">("heroes");
  const [open, setOpen] = useState<number | null>(null);
  const [itemHero, setItemHero] = useState<number | null>(null);
  const [modeSetting, setMode] = useSetting(SETTINGS.tiersMode);
  const mode: Mode = modeSetting === "street_brawl" ? "street_brawl" : "normal";
  const brawl = mode === "street_brawl";
  const columns = brawl ? BRAWL_COLUMNS : COLUMNS;
  const [badgeSetting] = useSetting(SETTINGS.draftBadge);
  const [maxSetting] = useSetting(SETTINGS.draftMaxBadge);
  const badge = Number(badgeSetting) || 0;
  const maxBadge = maxSetting ? Number(maxSetting) : null;
  const [rows, setRows] = useState<HeroTier[] | null>(null);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const [attempt, setAttempt] = useState(0);
  const [sortKey, setSort] = useState<Key>("ranked_rate");
  const sort = columns.some(([key]) => key === sortKey) ? sortKey : "ranked_rate";
  const [type, setType] = useState("");
  const [query, setQuery] = useState("");

  // One mode's heroes are never shown as the other's.
  useEffect(() => setRows(null), [mode]);
  useEffect(() => {
    let stale = false;
    setBusy(true);
    setError("");
    api
      .heroTiers(mode, badge, maxBadge)
      .then((r) => !stale && setRows(r))
      .catch((e) => !stale && setError(String(e)))
      .finally(() => !stale && setBusy(false));
    return () => {
      stale = true;
    };
  }, [mode, badge, maxBadge, attempt]);

  const shown = useMemo(() => {
    const value = (h: HeroTier) => (sort === "kda" ? kda(h) : h[sort]);
    return (rows ?? [])
      .filter((h) => (!type || h.hero_type === type) && (!query || named(h.name, query)))
      .sort((a, b) => value(b) - value(a));
  }, [rows, sort, type, query]);
  const total = rows ? Math.round(rows.reduce((n, h) => n + h.matches, 0) / (brawl ? 8 : 12)) : 0;

  const opened = open !== null ? heroes.find((h) => h.id === open) : undefined;
  const tabs = (
    <div className="draft-bar tiers-top">
      <div className="segmented">
        <button className={view === "heroes" && open === null ? "on" : ""} onClick={() => (setView("heroes"), setOpen(null))}>
          {t("Heroes")}
        </button>
        <button className={view === "items" ? "on" : ""} onClick={() => (setView("items"), setOpen(null))}>
          {t("Items")}
        </button>
        <button className={view === "mine" && open === null ? "on" : ""} onClick={() => (setView("mine"), setOpen(null))}>
          {t("My heroes")}
        </button>
        <button className={view === "meta" ? "on" : ""} onClick={() => (setView("meta"), setOpen(null))} title={t("What the patch changed in win and pick rates")}>
          {t("Patch effect")}
        </button>
      </div>
      <div className="segmented" title={t("The mode these lists are about")}>
        <button className={brawl ? "" : "on"} onClick={() => setMode("normal")}>
          6v6
        </button>
        <button className={brawl ? "on" : ""} onClick={() => setMode("street_brawl")}>
          Street Brawl
        </button>
      </div>
      {brawl ? <span className="muted">{t("Street Brawl has no ranks, so every match counts.")}</span> : <RankRange inline />}
    </div>
  );
  if (opened)
    return (
      <div className="tiers-view">
        {tabs}
        <HeroPage
          mode={mode}
          hero={opened}
          heroes={heroes}
          badge={badge}
          maxBadge={maxBadge}
          onBack={() => setOpen(null)}
          onBuild={() => onBuild(opened.class_name)}
          onItems={() => (setItemHero(opened.id), setView("items"), setOpen(null))}
        />
      </div>
    );
  if (view === "mine")
    return (
      <div className="tiers-view">
        {tabs}
        <MyHeroes mode={mode} badge={badge} maxBadge={maxBadge} onOpen={setOpen} />
      </div>
    );
  if (view === "meta")
    return (
      <div className="tiers-view">
        {tabs}
        <MetaShift mode={mode} badge={badge} maxBadge={maxBadge} />
      </div>
    );
  if (view === "items")
    return (
      <div className="tiers-view">
        {tabs}
        <ItemTiers mode={mode} heroes={heroes} badge={badge} maxBadge={maxBadge} hero={itemHero} onHero={setItemHero} />
      </div>
    );
  return (
    <div className="tiers-view">
      {tabs}
      <div className="draft-bar">
        <select value={type} onChange={(e) => setType(e.target.value)}>
          <option value="">{t("Every type")}</option>
          {TYPES.map((x) => (
            <option key={x} value={x}>
              {t(x)}
            </option>
          ))}
        </select>
        <input className="draft-search" placeholder={t("Find a hero…")} value={query} onChange={(e) => setQuery(e.target.value)} />
        {busy && <span className="muted">{t("Working…")}</span>}
      </div>
      <ErrorNote error={error} onRetry={() => setAttempt((a) => a + 1)} />
      {rows && (
        <>
          <p className="muted">
            {brawl
              ? t(
                  "From about {n} Street Brawl matches over the last 30 days. Tiers compare each hero with the average one: S and A win clearly more, C and D clearly less. Click a hero to see what to pick on it.",
                  { n: fmt(total) },
                )
              : t(
                  "From about {n} matches in the ranks you chose over the last 30 days. Tiers compare each hero with the average one: S and A win clearly more, C and D clearly less. Click a column to sort by it, or a hero to open its page.",
                  { n: fmt(total) },
                )}
          </p>
          <table className="hero-tiers">
            <thead>
              <tr>
                <th>{t("Tier")}</th>
                <th>{t("Hero")}</th>
                {columns.map(([key, label, help]) => (
                  <th key={key} className={sort === key ? "on" : ""} title={t(help)} onClick={() => setSort(key)}>
                    {t(label)}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {shown.map((h) => (
                <tr key={h.hero_id}>
                  <td>
                    <span className={"tier-badge " + h.tier}>{h.tier}</span>
                  </td>
                  <td>
                    <button className="ghost small tier-hero" onClick={() => setOpen(h.hero_id)} title={t("Open the page of {hero}", { hero: h.name })}>
                      <img src={h.icon} alt="" loading="lazy" />
                      <span>{h.name}</span>
                      <small className="muted">{t(h.hero_type)}</small>
                    </button>
                  </td>
                  <td title={t("Ranked by {n}", { n: percent(fmt(h.ranked_rate, 1)) })}>{percent(fmt(h.win_rate, 1))}</td>
                  <td>{percent(fmt(h.pick_rate, 1))}</td>
                  {!brawl && <td>{percent(fmt(h.ban_share, 1))}</td>}
                  <td>
                    {fmt(h.kills, 1)} / {fmt(h.deaths, 1)} / {fmt(h.assists, 1)}
                  </td>
                  <td>{fmt(brawl ? h.damage : h.net_worth, 0)}</td>
                  <td>{fmt(h.matches)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </>
      )}
    </div>
  );
}
