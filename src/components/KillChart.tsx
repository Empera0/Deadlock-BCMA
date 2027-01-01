import { useEffect, useState } from "react";
import { api, Build, Combo, fmt, KillCell, KillChart as Chart, KillRow, Target } from "../api";
import { named } from "../engineText";
import { COMMA, t } from "../i18n";
import Overlay from "./Overlay";

/** How long the build or the combo has to stay as it is before every hero is worked out again, ms. */
const SETTLED_MS = 250;

/** Dead first, the quickest kill on top; then whoever is closest to dying. */
const order = (c: KillCell) => (c.kill_time !== null ? c.kill_time - 1e6 : c.left / c.health);

function useChart(build: Build, combo: Combo, closers: boolean): Chart | null {
  const [chart, setChart] = useState<Chart | null>(null);
  useEffect(() => {
    let stale = false;
    const timer = setTimeout(() => {
      api
        .comboKills(build, combo, closers)
        .then((c) => !stale && setChart(c))
        .catch(() => !stale && setChart(null));
    }, SETTLED_MS);
    return () => {
      stale = true;
      clearTimeout(timer);
    };
  }, [build, combo, closers]);
  return chart;
}

function Cell({ row, cell, minute, onPick }: { row: KillRow; cell: KillCell; minute: number; onPick: () => void }) {
  const closer = cell.closer;
  return (
    <td>
      <button
        className={"kill-cell" + (cell.kill_time !== null ? " dead" : "")}
        onClick={onPick}
        title={t("{hero} at minute {m}: {h} health, {b}% bullet resist, {s}% spirit resist. Click to make it the target.", {
          hero: row.name,
          m: minute,
          h: fmt(cell.health, 0),
          b: fmt(cell.bullet_resist, 0),
          s: fmt(cell.spirit_resist, 0),
        })}
      >
        {cell.kill_time !== null ? (
          <b>{t("dies in {n}s", { n: fmt(cell.kill_time, 1) })}</b>
        ) : (
          <>
            <span>{t("{n} health left", { n: fmt(cell.left, 0) })}</span>
            {closer && <img className={closer.category} src={closer.icon} alt={closer.name} title={t("{item} ({cost} souls) finishes it", { item: closer.name, cost: fmt(closer.paid) })} />}
          </>
        )}
        <i style={{ width: `${Math.min(100, (cell.left / cell.health) * 100)}%` }} />
      </button>
    </td>
  );
}

/** Every hero at each minute, over the page. */
function Table({ build, combo, onTarget, onClose }: { build: Build; combo: Combo; onTarget: (target: Target) => void; onClose: () => void }) {
  const chart = useChart(build, combo, true);
  const [by, setBy] = useState(1);
  const [query, setQuery] = useState("");
  const rows = (chart?.heroes ?? []).filter((h) => named(h.name, query)).sort((a, b) => order(a.cells[by]) - order(b.cells[by]));
  return (
    <Overlay onClose={onClose}>
      <div className="kill-chart">
        <div className="kill-head">
          <strong>{t("Who it kills")}</strong>
          <input placeholder={t("Find a hero…")} value={query} onChange={(e) => setQuery(e.target.value)} />
          <button className="ghost small" onClick={onClose}>
            {t("Close")}
          </button>
        </div>
        {!chart && <p className="muted">{t("Working…")}</p>}
        {chart && (
          <>
            <p className="muted">
              {t("Your build as far as your souls usually go by that minute, against every hero as it usually is by then, measured in {n} high-rank matches. Their shields, heals and active items aren't counted.", {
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
                      <b>{t("{a} of {b}", { a: s.kills, b: chart.heroes.length })}</b>
                      <small>{t("{n} souls, {m} items", { n: fmt(s.souls), m: s.items.length })}</small>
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
                      {s.closers.map((c) => (
                        <span key={c.item} title={t("{item} ({cost} souls): {n} more die", { item: c.name, cost: fmt(c.paid), n: c.kills })}>
                          <img className={c.category} src={c.icon} alt="" />
                          {c.name}
                          <small>{fmt(c.paid)}</small>
                          <b>+{c.kills}</b>
                        </span>
                      ))}
                      {s.closers.length === 0 && "–"}
                    </td>
                  ))}
                </tr>
                {rows.map((h) => (
                  <tr key={h.hero}>
                    <td>
                      <img src={h.icon} alt="" loading="lazy" />
                      {h.name}
                    </td>
                    {h.cells.map((c, i) => (
                      <Cell
                        key={i}
                        row={h}
                        cell={c}
                        minute={chart.stages[i].minute}
                        onPick={() => {
                          onTarget({ health: c.health, bullet_resist: c.bullet_resist, spirit_resist: c.spirit_resist });
                          onClose();
                        }}
                      />
                    ))}
                  </tr>
                ))}
              </tbody>
            </table>
          </>
        )}
      </div>
    </Overlay>
  );
}

/** How many heroes the combo kills at minutes 10, 20 and 30, and all of them on a click. */
export default function KillChart(props: { build: Build; combo: Combo; onTarget: (target: Target) => void }) {
  const chart = useChart(props.build, props.combo, false);
  const [open, setOpen] = useState(false);
  return (
    <div className="group">
      <h3>{t("Who it kills")}</h3>
      <div className="tiles kill-tiles">
        {(chart?.stages ?? []).map((s) => (
          <div key={s.minute}>
            <span>{t("Minute {n}", { n: s.minute })}</span>
            <b>{t("{a} of {b}", { a: s.kills, b: chart?.heroes.length ?? 0 })}</b>
          </div>
        ))}
      </div>
      <button onClick={() => setOpen(true)}>{t("See every hero")}</button>
      {open && <Table {...props} onClose={() => setOpen(false)} />}
    </div>
  );
}
