import { Fragment, useState } from "react";
import { api, Build, fmt, Item, Saver, ThreatCell, ThreatRow } from "../api";
import { named } from "../engineText";
import { COMMA, percent, t } from "../i18n";
import { useSettled } from "../settled";
import Overlay from "./Overlay";

/** The quickest kill on top; then whoever leaves the least. */
const order = (c: ThreatCell) => (c.kill_time !== null ? c.kill_time - 1e6 : c.left);

/** What the item does against one hero. */
const stops = (s: Saver) =>
  s.owned ? t("{item} stops it if you use it right away", { item: s.name }) : t("{item} ({cost} souls) stops it", { item: s.name, cost: fmt(s.paid) });

function Cell({ cell, health, open, onOpen }: { cell: ThreatCell; health: number; open: boolean; onOpen: () => void }) {
  const { saver } = cell;
  return (
    <td>
      <button className={"kill-cell" + (cell.in_time ? " deadly" : "") + (open ? " open" : "")} onClick={onOpen} title={t("Click to see what hits you")} aria-expanded={open}>
        {cell.in_time ? (
          <b>{t("kills you in {n}s", { n: fmt(cell.kill_time ?? 0, 1) })}</b>
        ) : cell.kill_time !== null ? (
          <span>{t("needs {n}s", { n: fmt(cell.kill_time, 1) })}</span>
        ) : (
          <span>{t("you keep {n} health", { n: fmt(cell.left, 0) })}</span>
        )}
        {saver && <img className={saver.category} src={saver.icon} alt={saver.name} title={stops(saver)} />}
        <i style={{ width: `${Math.min(100, (cell.left / health) * 100)}%` }} />
      </button>
    </td>
  );
}

/** What a hero has at a minute, what of it hits and what stops it. */
function Detail({ row, cell, minute, items }: { row: ThreatRow; cell: ThreatCell; minute: number; items: Item[] }) {
  const has = cell.items.map((c) => items.find((i) => i.class_name === c)).filter((i) => i !== undefined);
  return (
    <div className="threat-detail">
      <p>
        {t("{hero} at minute {m} usually has {n} souls and these items. {p} of its damage is gun damage.", {
          hero: row.name,
          m: minute,
          n: fmt(cell.souls),
          p: percent(fmt(cell.gun_share * 100, 0)),
        })}
      </p>
      <div className="threat-items">
        {has.map((i) => (
          <img key={i.class_name} className={i.category} src={i.icon} alt={i.name} title={i.name} />
        ))}
      </div>
      <p>
        <small>{t("What hits you")}</small>
        {cell.hits.map((h, i) => (
          <Fragment key={h.name}>
            {i > 0 && COMMA}
            {h.name} <b>{fmt(h.amount, 0)}</b>
          </Fragment>
        ))}
      </p>
      {cell.saver && <p className="heal">{stops(cell.saver)}</p>}
    </div>
  );
}

/** Every hero at each minute, over the page. */
function Table({ build, items, onClose }: { build: Build; items: Item[]; onClose: () => void }) {
  const chart = useSettled(() => api.buildThreats(build, true), [build]);
  const [by, setBy] = useState(1);
  const [query, setQuery] = useState("");
  const [open, setOpen] = useState<[string, number] | null>(null);
  const rows = (chart?.heroes ?? []).filter((h) => named(h.name, query)).sort((a, b) => order(a.cells[by]) - order(b.cells[by]));
  return (
    <Overlay onClose={onClose}>
      <div className="kill-chart">
        <div className="kill-head">
          <strong>{t("Who kills you")}</strong>
          <input placeholder={t("Find a hero…")} value={query} onChange={(e) => setQuery(e.target.value)} />
          <button className="ghost small" onClick={onClose}>
            {t("Close")}
          </button>
        </div>
        {!chart && <p className="muted">{t("Working…")}</p>}
        {chart && (
          <>
            <p className="muted">
              {t("Every hero goes all in on you, alone, with the build it usually has by that minute. It counts when you're dead within {s} seconds if everything hits. Your own abilities, healing and damage aren't in it. Measured in {n} high-rank matches.", {
                s: fmt(chart.seconds, 0),
                n: fmt(chart.matches),
              })}
            </p>
            <table>
              <thead>
                <tr>
                  <th>{t("Hero")}</th>
                  {chart.stages.map((s, i) => (
                    <th key={s.minute} className={by === i ? "on" : ""} onClick={() => setBy(i)} title={s.items.join(COMMA)}>
                      {t("Minute {n}", { n: s.minute })}
                      <b>{t("{a} of {b}", { a: s.killers, b: chart.heroes.length })}</b>
                      <small>{t("{n} souls, {h} health", { n: fmt(s.souls), h: fmt(s.health, 0) })}</small>
                    </th>
                  ))}
                </tr>
              </thead>
              <tbody>
                <tr className="kill-closers">
                  <td>
                    {t("With one more item")}
                    <small>{t("If it has to be used, it's used first.")}</small>
                  </td>
                  {chart.stages.map((s) => (
                    <td key={s.minute}>
                      {s.savers.map((x) => (
                        <span key={x.item} title={t("{item}: {n} fewer heroes kill you", { item: x.name, n: x.saves })}>
                          <img className={x.category} src={x.icon} alt="" />
                          {x.name}
                          <small>{x.owned ? t("you have it") : fmt(x.paid)}</small>
                          <b>−{x.saves}</b>
                        </span>
                      ))}
                      {s.savers.length === 0 && "–"}
                    </td>
                  ))}
                </tr>
                {rows.map((h) => (
                  <Fragment key={h.hero}>
                    <tr>
                      <td>
                        <img src={h.icon} alt="" loading="lazy" />
                        {h.name}
                      </td>
                      {h.cells.map((c, i) => {
                        const shown = open?.[0] === h.hero && open[1] === i;
                        return <Cell key={i} cell={c} health={chart.stages[i].health} open={shown} onOpen={() => setOpen(shown ? null : [h.hero, i])} />;
                      })}
                    </tr>
                    {open?.[0] === h.hero && (
                      <tr>
                        <td colSpan={chart.stages.length + 1}>
                          <Detail row={h} cell={h.cells[open[1]]} minute={chart.stages[open[1]].minute} items={items} />
                        </td>
                      </tr>
                    )}
                  </Fragment>
                ))}
              </tbody>
            </table>
          </>
        )}
      </div>
    </Overlay>
  );
}

/** How many heroes kill the build at minutes 10, 20 and 30, and all of them on a click. */
export default function ThreatChart({ build, items }: { build: Build; items: Item[] }) {
  const chart = useSettled(() => api.buildThreats(build, false), [build]);
  const [open, setOpen] = useState(false);
  return (
    <div className="group">
      <h3>{t("Who kills you")}</h3>
      <div className="tiles kill-tiles">
        {(chart?.stages ?? []).map((s) => (
          <div key={s.minute}>
            <span>{t("Minute {n}", { n: s.minute })}</span>
            <b>{t("{a} of {b}", { a: s.killers, b: chart?.heroes.length ?? 0 })}</b>
          </div>
        ))}
      </div>
      <button onClick={() => setOpen(true)}>{t("See every hero")}</button>
      {open && <Table build={build} items={items} onClose={() => setOpen(false)} />}
    </div>
  );
}
