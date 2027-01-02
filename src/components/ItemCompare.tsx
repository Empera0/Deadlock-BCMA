import { Fragment, useEffect, useState } from "react";
import { api, CATEGORY_LABEL, fmt, Hero, ItemEffects, Mode } from "../api";
import { percent, t, withUnit } from "../i18n";
import { AMOUNT, bestOf, ItemRow, Measure, Part, Topic, TOPICS } from "../itemNumbers";
import { costName } from "./BrawlGuide";

/** Heroes listed for an item, and others at its cost put beside it with one click. */
const HEROES = 8;
const RIVALS = 3;

/** A bar of what an amount is made of, as long as it is next to the biggest one. */
export function Bar({ parts, max }: { parts: Part[]; max: number }) {
  const there = parts.filter(([, , n]) => n > 0);
  return (
    <span className="it-bar" title={there.map(([, label, n]) => `${t(label)}: ${fmt(n, 0)}`).join("\n")}>
      {there.map(([key, , n]) => (
        <i key={key} className={key} style={{ width: `${(100 * n) / max}%` }} />
      ))}
    </span>
  );
}

/** What the colors of a bar stand for. */
export function Legend({ parts }: { parts: Part[] }) {
  return (
    <div className="it-legend">
      {parts.map(([key, label]) => (
        <span key={key}>
          <i className={key} />
          {t(label)}
        </span>
      ))}
    </div>
  );
}

/** A measure's name, marked when its numbers are worked out. */
export const nameOf = (m: Measure) => t(m.label) + (m.about ? " ≈" : "");

interface Props {
  /** The items looked at. */
  rows: ItemRow[];
  /** Every item of the mode. */
  all: ItemRow[];
  topic: Topic;
  list: Measure[];
  mode: Mode;
  heroes: Hero[];
  hero: number | null;
  tierOf: (r: ItemRow) => string;
  onRemove: (item: string) => void;
  onChoose: (items: string[]) => void;
  onHero: (id: number | null) => void;
}

/** One item's numbers from every side, or a few items next to each other with the best of each number marked. */
export default function ItemCompare(p: Props) {
  // What the table is about comes first.
  const topics = [...TOPICS].sort((a, b) => Number(b[0] === p.topic) - Number(a[0] === p.topic));
  if (p.rows.length === 0)
    return (
      <div className="it-empty">
        <b>{t("Click an item")}</b>
        <p className="muted">{t("You get all its numbers, and what it does on each hero. Click a second one and they stand side by side, up to four of them.")}</p>
      </div>
    );
  return p.rows.length === 1 ? <One {...p} r={p.rows[0]} topics={topics} /> : <Several {...p} topics={topics} />;
}

type Inner = Props & { topics: [Topic, string][] };

function One({ r, all, topic, topics, list, mode, heroes, hero, tierOf, onRemove, onChoose, onHero }: Inner & { r: ItemRow }) {
  const main = list.find((m) => m.topic === topic && m.lead) ?? list[0];
  const value = (x: ItemRow) => main.value(x) ?? -Infinity;
  // The strongest others at its cost in what the table is about.
  const rivals = all
    .filter((x) => x !== r && x.tier.cost === r.tier.cost && value(x) > -Infinity)
    .sort((a, b) => value(b) - value(a))
    .slice(0, RIVALS);
  return (
    <div className="it-card">
      <div className={"it-head " + r.tier.category}>
        <img src={r.tier.icon} alt="" />
        <span>
          <b>{r.tier.name}</b>
          <small className="muted">
            {t(CATEGORY_LABEL[r.tier.category])} · {costName(r.tier.cost)}
          </small>
        </span>
        {tierOf(r) && <span className={"tier-badge " + tierOf(r)}>{tierOf(r)}</span>}
        <button className="ghost small" title={t("Remove")} aria-label={t("Remove")} onClick={() => onRemove(r.tier.item)}>
          ×
        </button>
      </div>
      {rivals.length > 0 && (
        <button className="it-rivals" onClick={() => onChoose([r.tier.item, ...rivals.map((x) => x.tier.item)])}>
          {t("Compare with the best at its cost")}
          <span>
            {rivals.map((x) => (
              <img key={x.tier.item} src={x.tier.icon} alt="" title={x.tier.name} />
            ))}
          </span>
        </button>
      )}
      {topics.map(([name, label]) => {
        const of = list.filter((m) => m.topic === name && m.value(r) !== null);
        if (of.length === 0) return null;
        const parts = (of.find((m) => m.parts)?.parts?.(r) ?? []).filter(([, , n]) => n > 0);
        return (
          <section key={name}>
            <h4 className="eyebrow">{t(label)}</h4>
            {of.some((m) => m.lead) && (
              <div className="it-lead">
                {of
                  .filter((m) => m.lead)
                  .map((m) => (
                    <div key={m.key} title={m.how?.(r) ?? t(m.help)}>
                      <b>{m.text(m.value(r)!)}</b>
                      <small className="muted">{nameOf(m)}</small>
                    </div>
                  ))}
              </div>
            )}
            {parts.length > 1 && (
              <>
                <Bar parts={parts} max={parts.reduce((n, [, , x]) => n + x, 0)} />
                <Legend parts={parts} />
              </>
            )}
            <dl>
              {of
                .filter((m) => !m.lead)
                .map((m) => (
                  <div key={m.key} title={t(m.help)}>
                    <dt>{nameOf(m)}</dt>
                    <dd title={m.how?.(r)}>{m.text(m.value(r)!)}</dd>
                  </div>
                ))}
            </dl>
          </section>
        );
      })}
      {!r.does && <p className="muted">{t("Too few players were measured with it to say what it does in a match.")}</p>}
      <OnHeroes mode={mode} item={r.tier.item} topic={topic} heroes={heroes} hero={hero} onHero={onHero} />
    </div>
  );
}

/** The heroes an item does the most on, or those that have it the most. A click looks at all items on that hero. */
function OnHeroes({ mode, item, topic, heroes, hero, onHero }: { mode: Mode; item: string; topic: Topic; heroes: Hero[]; hero: number | null; onHero: (id: number | null) => void }) {
  const [rows, setRows] = useState<ItemEffects[]>([]);
  useEffect(() => {
    let stale = false;
    setRows([]);
    api
      .itemHeroes(mode, item)
      .then((r) => !stale && setRows(r))
      .catch(() => {});
    return () => {
      stale = true;
    };
  }, [mode, item]);
  const amount = topic === "wins" ? null : AMOUNT[topic];
  const by = amount && rows.some((r) => amount(r) > 0) ? amount : null;
  const size = by ?? ((r: ItemEffects) => r.share);
  const top = [...rows].sort((a, b) => size(b) - size(a)).slice(0, HEROES);
  const byId = new Map(heroes.map((h) => [h.id, h]));
  if (top.length === 0) return null;
  const kind = { wins: "", healing: "self", damage: "own", protection: "any", control: "held" }[topic];
  return (
    <section>
      <h4 className="eyebrow">{by ? t("Who gets the most out of it") : mode === "street_brawl" ? t("Who picks it the most") : t("Who buys it the most")}</h4>
      {top.map((r) => {
        const h = byId.get(r.hero_id ?? 0);
        if (!h) return null;
        return (
          <button
            key={h.id}
            className={"it-hero" + (hero === h.id ? " on" : "")}
            title={t("{p} of {hero} players have it in a match. Click to see every item on {hero}.", { p: percent(fmt(r.share, 0)), hero: h.name })}
            onClick={() => onHero(hero === h.id ? null : h.id)}
          >
            <img src={h.icon} alt="" />
            <span>{h.name}</span>
            <span className="it-bar">
              <i className={by ? kind : "share"} style={{ width: `${(100 * size(r)) / size(top[0])}%` }} />
            </span>
            <b>{!by ? percent(fmt(r.share, 0)) : topic === "control" ? withUnit(fmt(by(r), 1), "s") : fmt(by(r), 0)}</b>
          </button>
        );
      })}
    </section>
  );
}

function Several({ rows, topics, list, tierOf, onRemove, onChoose }: Inner) {
  return (
    <div className={"it-several" + (rows.length > 2 ? " many" : "")} style={{ ["--items" as string]: rows.length }}>
      <div className="it-several-head">
        <b>{t("Side by side")}</b>
        <button className="ghost small" onClick={() => onChoose([])}>
          {t("Clear")}
        </button>
      </div>
      <table>
        <thead>
          <tr>
            <th />
            {rows.map((r) => (
              <th key={r.tier.item} className={r.tier.category}>
                <button className="ghost small" title={t("Remove")} aria-label={t("Remove")} onClick={() => onRemove(r.tier.item)}>
                  ×
                </button>
                <img src={r.tier.icon} alt="" />
                <span>{r.tier.name}</span>
                <small className="muted">{costName(r.tier.cost)}</small>
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {topics.map(([name, label]) => {
            const of = list.filter((m) => m.topic === name && rows.some((r) => m.value(r) !== null));
            if (of.length === 0) return null;
            return (
              <Fragment key={name}>
                <tr className="it-group">
                  <th colSpan={rows.length + 1}>{t(label)}</th>
                </tr>
                {name === "wins" && (
                  <tr>
                    <th>{t("Tier")}</th>
                    {rows.map((r) => (
                      <td key={r.tier.item}>{tierOf(r) ? <span className={"tier-badge " + tierOf(r)}>{tierOf(r)}</span> : "–"}</td>
                    ))}
                  </tr>
                )}
                {of.map((m) => {
                  const best = bestOf(m, rows);
                  const max = Math.max(...rows.map((r) => m.value(r) ?? 0));
                  return (
                    <tr key={m.key}>
                      <th title={t(m.help)}>{nameOf(m)}</th>
                      {rows.map((r, i) => {
                        const v = m.value(r);
                        return (
                          <td key={r.tier.item} className={v === null ? "muted" : best.has(i) ? "best" : ""} title={m.how?.(r)}>
                            {v === null ? "–" : m.text(v)}
                            {m.parts && v !== null && <Bar parts={m.parts(r)} max={max} />}
                          </td>
                        );
                      })}
                    </tr>
                  );
                })}
              </Fragment>
            );
          })}
        </tbody>
      </table>
    </div>
  );
}
