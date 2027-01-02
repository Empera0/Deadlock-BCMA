import { useEffect, useMemo, useRef, useState } from "react";
import { api, Category, CATEGORY_LABEL, EffectsReport, fmt, Hero, inShop, Item, ItemTier, ItemWorth, Mode } from "../api";
import { named } from "../engineText";
import { date, t } from "../i18n";
import { AMOUNT, healthOf, ItemRow, Measure, measures, Topic, TOPICS } from "../itemNumbers";
import { useNarrow, useShown } from "../phone";
import { SETTINGS, useSetting } from "../settings";
import { costName } from "./BrawlGuide";
import ErrorNote from "./ErrorNote";
import ItemCompare, { Bar, Legend, nameOf } from "./ItemCompare";
import Overlay from "./Overlay";
import RankRange from "./RankRange";

/** Items put side by side at most. */
const SIDE_BY_SIDE = 4;

/** What the numbers of each topic are and where they come from; translated where shown. */
const ABOUT: Record<Topic, string> = {
  wins: "Expensive items are bought by players who are already ahead, so their win rate looks good whatever they do. \"Helps win\" leaves that out: it puts each purchase next to what else its buyer could have bought at that moment. +1 means one more win in 100 matches.",
  healing: "What the game wrote down for each item, averaged over everyone who had it.",
  damage: "The filled part of a bar is the damage the game puts down to the item itself. The outlined part is what its stats add to the gun, the abilities and melee. The game doesn't write that down, so the app plays its buyers' fights with and without the item. Take it as a rough number.",
  protection: "The game writes down how much damage a player blocked, not which item did it. So players with an item are put next to players of the same hero without it. Take these as rough numbers.",
  control: "Seconds enemies are held in a match, added up: two enemies stunned for one second make two. The game doesn't name the item, so players with it are put next to players of the same hero without it. Take these as rough numbers.",
};
/** In Street Brawl, and when the service can't tell what a purchase does to the chance to win. */
const ABOUT_EDGE = "\"Helps win\" is how far an item's win rate is above or below the others at its cost. S and A win clearly more, C and D clearly less.";
const HELPS = "Wins it adds in 100 matches, next to what else its buyer could have bought at that moment";
const HELPS_EDGE = "How far its win rate is above or below the others at its cost, in points";

/** What to open on, when another part of the app asks for it: an item or a topic. */
export interface AskedItems {
  item?: string;
  topic?: Topic;
}

interface Props {
  shown: boolean;
  heroes: Hero[];
  catalog: Map<string, Item>;
  asked: AskedItems | null;
  hero: number | null;
  onHero: (id: number | null) => void;
}

interface Loaded {
  /** What was asked for. */
  key: string;
  tiers: ItemTier[];
  does: EffectsReport;
  /** Undefined while it is on its way; null when nobody can tell. */
  worth?: ItemWorth[] | null;
}

/** A day written like 2027-01-02, as the language writes it. */
const day = (d: string) => date(Date.parse(d) / 1000 + 43_200);

/** Every item of a mode: how often it is bought, whether it wins matches, and how much it heals, hurts, blocks and holds
 *  enemies, in one match and in all of them. Up to four items go side by side. */
export default function ItemsView({ shown, heroes, catalog, asked, hero, onHero }: Props) {
  const [modeSetting, setMode] = useSetting(SETTINGS.tiersMode);
  const mode: Mode = modeSetting === "street_brawl" ? "street_brawl" : "normal";
  const brawl = mode === "street_brawl";
  const [badgeSetting] = useSetting(SETTINGS.itemsBadge);
  const [maxSetting] = useSetting(SETTINGS.itemsMaxBadge);
  const badge = Number(badgeSetting) || 0;
  const maxBadge = maxSetting ? Number(maxSetting) : null;
  const [data, setData] = useState<Loaded | null>(null);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const [attempt, setAttempt] = useState(0);
  const [topic, setTopic] = useState<Topic>("wins");
  const [category, setCategory] = useState<Category | "">("");
  const [query, setQuery] = useState("");
  /** What each topic is sorted by, and whether the smallest comes first. */
  const [sorts, setSorts] = useState<Partial<Record<Topic, [key: string, up: boolean]>>>({});
  const [chosen, setChosen] = useState<string[]>([]);
  const [looking, setLooking] = useState(false);
  const narrow = useNarrow();
  const topics = useShown<HTMLDivElement>(topic);
  // An item asked for is chosen, and its row brought into view once its list is there.
  const [finding, setFinding] = useState(false);
  const table = useRef<HTMLTableElement>(null);
  useEffect(() => {
    if (asked?.topic) setTopic(asked.topic);
    const item = asked?.item && catalog.get(asked.item);
    if (!item) return;
    if (!inShop(item)) setMode("street_brawl");
    setCategory("");
    setQuery("");
    setChosen([item.class_name]);
    setLooking(true);
    setFinding(true);
  }, [asked]);
  // A card, or the first two items side by side, are read from their top.
  const panel = useRef<HTMLDivElement>(null);
  useEffect(() => {
    panel.current?.scrollTo(0, 0);
  }, [chosen.length > 1 || chosen[0]]);

  // Asked for while the screen is looked at, and only when something else is wanted than what it has.
  const key = [mode, brawl ? "" : `${badge}-${maxBadge ?? ""}`, hero ?? ""].join(" ");
  const have = useRef("");
  useEffect(() => {
    if (!shown || have.current === key) return;
    let stale = false;
    setBusy(true);
    setError("");
    // What a purchase does to the chance to win can take the service a while to work out: the rest doesn't wait for it.
    const worth = brawl ? null : api.itemWorth(badge, maxBadge, hero).catch(() => null);
    Promise.all([api.itemTiers(mode, badge, maxBadge, hero), api.itemEffects(mode, hero)])
      .then(([tiers, does]) => {
        if (stale) return;
        have.current = key;
        setData({ key, tiers, does, worth: worth ? undefined : null });
        worth?.then((rows) => setData((d) => (d?.key === key ? { ...d, worth: rows?.length ? rows : null } : d)));
      })
      .catch((e) => !stale && setError(String(e)))
      .finally(() => !stale && setBusy(false));
    return () => {
      stale = true;
    };
  }, [shown, key, attempt]);
  const ready = shown && data?.key === key;
  useEffect(() => {
    if (!finding || !ready) return;
    const row = table.current?.querySelector("tr.on");
    // What Street Brawl doesn't offer is found in 6v6.
    if (!row && brawl) return setMode("normal");
    setFinding(false);
    row?.scrollIntoView({ block: "center" });
  }, [finding, ready]);
  // One mode's items are never shown as the other's.
  const loaded = data?.key.startsWith(mode + " ") ? data : null;

  const rows = useMemo<ItemRow[]>(() => {
    const worth = new Map(loaded?.worth?.map((w) => [w.item, w]));
    const does = new Map(loaded?.does.items.map((e) => [e.item, e]));
    return (loaded?.tiers ?? []).map((tier) => ({ tier, worth: worth.get(tier.item) ?? null, does: does.get(tier.item) ?? null, health: healthOf(catalog.get(tier.item)) }));
  }, [loaded, catalog]);
  const waiting = !!loaded && loaded.worth === undefined;
  /** Nobody works out what a purchase does to the chance to win here: the win rates have to do. */
  const plain = loaded?.worth === null;
  const list = useMemo(() => measures(brawl, plain ? (r) => r.tier.edge : (r) => r.worth?.wins ?? null, plain ? HELPS_EDGE : HELPS), [brawl, plain]);
  const tierOf = (r: ItemRow) => (plain ? r.tier.tier : r.worth?.tier) ?? "";

  const columns = list.filter((m) => m.topic === topic && !m.detail && (m.topic === "wins" || rows.some((r) => m.value(r) !== null)));
  const [sortKey, up] = sorts[topic] ?? [topic === "wins" ? "times" : topic === "control" ? "held" : columns[0]?.key ?? "", false];
  const shownRows = useMemo(() => {
    const by = columns.find((m) => m.key === sortKey);
    const value = (r: ItemRow) => (sortKey === "cost" ? r.tier.cost : by ? by.value(r) : r.does ? AMOUNT.control(r.does) + r.does.slow / 1_000 : null);
    return rows
      .filter((r) => (topic === "wins" || columns.some((m) => m.value(r) !== null)) && (!category || r.tier.category === category) && (!query || named(r.tier.name, query)))
      .sort((a, b) => {
        if (sortKey === "name") return (up ? 1 : -1) * b.tier.name.localeCompare(a.tier.name);
        const [x, y] = [value(a), value(b)];
        return x === null || y === null ? Number(x === null) - Number(y === null) : up ? x - y : y - x;
      });
  }, [rows, columns.map((m) => m.key).join(), sortKey, up, category, query]);
  const bars = columns.find((m) => m.parts);
  const longest = bars ? Math.max(...shownRows.map((r) => bars.value(r) ?? 0), 1) : 1;
  const legend = shownRows.map((r) => bars?.parts?.(r) ?? []).find((parts) => parts.length) ?? [];

  const sortBy = (name: string) => setSorts((s) => ({ ...s, [topic]: [name, sortKey === name ? !up : name === "cost" || name === "buy_minute"] }));
  const choose = (item: string) => setChosen((c) => (c.includes(item) ? c.filter((x) => x !== item) : [...c, item].slice(-SIDE_BY_SIDE)));
  const picked = chosen.flatMap((item) => rows.filter((r) => r.tier.item === item));
  const sorted = (name: string) => (sortKey === name ? { className: "on", "aria-sort": up ? ("ascending" as const) : ("descending" as const) } : {});

  const side = (
    <ItemCompare
      rows={picked}
      all={rows}
      topic={topic}
      list={list}
      mode={mode}
      heroes={heroes}
      hero={hero}
      tierOf={tierOf}
      onRemove={choose}
      onChoose={(items) => setChosen(items.slice(0, SIDE_BY_SIDE))}
      onHero={onHero}
    />
  );
  return (
    <div className="items-view">
      <div className="draft-bar">
        <div className="segmented" title={t("The mode these numbers are about")}>
          <button className={brawl ? "" : "on"} onClick={() => setMode("normal")}>
            6v6
          </button>
          <button className={brawl ? "on" : ""} onClick={() => setMode("street_brawl")}>
            Street Brawl
          </button>
        </div>
        {brawl ? <span className="muted">{t("Street Brawl has no ranks, so every match counts.")}</span> : <RankRange inline fromKey={SETTINGS.itemsBadge} toKey={SETTINGS.itemsMaxBadge} />}
        <select value={hero ?? ""} onChange={(e) => onHero(e.target.value ? Number(e.target.value) : null)}>
          <option value="">{t("Every hero")}</option>
          {[...heroes]
            .sort((a, b) => a.name.localeCompare(b.name))
            .map((h) => (
              <option key={h.id} value={h.id}>
                {h.name}
              </option>
            ))}
        </select>
        {busy && <span className="muted">{t("Working…")}</span>}
      </div>
      <div className="draft-bar">
        <div className="segmented it-topics" ref={topics}>
          {TOPICS.map(([name, label]) => (
            <button key={name} className={topic === name ? "on" : ""} onClick={() => setTopic(name)}>
              {t(label)}
            </button>
          ))}
        </div>
        <div className="segmented">
          <button className={category === "" ? "on" : ""} onClick={() => setCategory("")}>
            {t("All")}
          </button>
          {(Object.keys(CATEGORY_LABEL) as Category[]).map((c) => (
            <button key={c} className={category === c ? "on" : ""} onClick={() => setCategory(c)}>
              {t(CATEGORY_LABEL[c])}
            </button>
          ))}
        </div>
        <input className="draft-search" placeholder={t("Find an item…")} value={query} onChange={(e) => setQuery(e.target.value)} />
      </div>
      <ErrorNote error={error} onRetry={() => setAttempt((a) => a + 1)} />
      {loaded && (
        <>
          <p className="muted it-about">
            {t(topic === "wins" && plain ? ABOUT_EDGE : ABOUT[topic])}{" "}
            {topic !== "wins" &&
              t(brawl ? "Measured in {n} matches, {from} to {to}." : "Measured in {n} matches of every rank, {from} to {to}.", {
                n: fmt(loaded.does.matches),
                from: day(loaded.does.from),
                to: day(loaded.does.to),
              })}
          </p>
          <div className="it-body">
            <div className="it-list">
              {legend.length > 0 && <Legend parts={legend} />}
              <div className="it-scroll">
                <table className="it-table" ref={table}>
                  <thead>
                    <tr>
                      <th className="it-pick" />
                      {topic === "wins" && <th className="left">{t("Tier")}</th>}
                      <th {...sorted("name")}>
                        <button onClick={() => sortBy("name")}>{t("Item")}</button>
                      </th>
                      <th {...sorted("cost")} className={["minor", sortKey === "cost" && "on"].filter(Boolean).join(" ")}>
                        <button onClick={() => sortBy("cost")}>{t("Cost")}</button>
                      </th>
                      {columns.map((m) => {
                        const on = sorted(m.key);
                        return (
                          <th key={m.key} {...on} className={[on.className, place(m)].filter(Boolean).join(" ")} title={t(m.help)}>
                            <button onClick={() => sortBy(m.key)}>{nameOf(m)}</button>
                          </th>
                        );
                      })}
                    </tr>
                  </thead>
                  <tbody>
                    {shownRows.map((r) => {
                      const on = chosen.includes(r.tier.item);
                      return (
                        <tr key={r.tier.item} className={on ? "on" : ""} onClick={() => choose(r.tier.item)}>
                          <td className="it-pick">
                            <button aria-pressed={on} aria-label={t("Compare {item}", { item: r.tier.name })} onClick={(e) => (e.stopPropagation(), choose(r.tier.item))} />
                          </td>
                          {topic === "wins" && <td className="left">{tierOf(r) && <span className={"tier-badge " + tierOf(r)}>{tierOf(r)}</span>}</td>}
                          <td>
                            <span className={"item-cell " + r.tier.category}>
                              <img src={r.tier.icon} alt="" loading="lazy" />
                              <span>
                                {r.tier.name}
                                <small className="muted">{costName(r.tier.cost)}</small>
                              </span>
                            </span>
                          </td>
                          <td className="muted minor">{costName(r.tier.cost)}</td>
                          {columns.map((m) => (
                            <Value key={m.key} m={m} r={r} max={longest} tone={m.key === "helps" ? TONE[tierOf(r)] : undefined} waiting={m.key === "helps" && waiting} />
                          ))}
                        </tr>
                      );
                    })}
                  </tbody>
                </table>
                {shownRows.length === 0 && <p className="muted it-none">{t("No item like that here.")}</p>}
              </div>
            </div>
            {!narrow && <div className="it-side" ref={panel}>{side}</div>}
          </div>
          {narrow && picked.length > 0 && (
            <div className="it-tray">
              {picked.map((r) => (
                <button key={r.tier.item} className={"item-cell " + r.tier.category} title={r.tier.name} onClick={() => choose(r.tier.item)}>
                  <img src={r.tier.icon} alt={r.tier.name} />
                </button>
              ))}
              <button className="primary" onClick={() => setLooking(true)}>
                {picked.length === 1 ? t("Look closer") : t("Compare {n} items", { n: picked.length })}
              </button>
            </div>
          )}
          {narrow && looking && picked.length > 0 && (
            <Overlay onClose={() => setLooking(false)}>
              <div className="it-sheet" ref={panel}>
                <button className="it-close" onClick={() => setLooking(false)}>
                  {t("Close")}
                </button>
                {side}
              </div>
            </Overlay>
          )}
        </>
      )}
    </div>
  );
}

/** How a column takes its place: the one with the bars gets the most, others give way when there is none. */
const place = (m: Measure) => (m.parts ? "wide" : m.spare ? "spare" : m.minor ? "minor" : "");

/** The color of what an item does to the chance to win, by its tier. */
const TONE: Record<string, string> = { S: "good", A: "good", C: "bad", D: "bad" };

/** A number of the table, with its bar when it is made of parts. */
function Value({ m, r, max, tone, waiting }: { m: Measure; r: ItemRow; max: number; tone?: string; waiting: boolean }) {
  const v = m.value(r);
  const classes = [place(m), tone].filter(Boolean).join(" ");
  if (v === null) return <td className={classes + " muted"}>{waiting ? "…" : "–"}</td>;
  return (
    <td className={classes} title={m.how?.(r)}>
      {m.parts ? (
        <span className="it-amount">
          <Bar parts={m.parts(r)} max={max} />
          <span>{m.text(v)}</span>
        </span>
      ) : (
        m.text(v)
      )}
    </td>
  );
}
