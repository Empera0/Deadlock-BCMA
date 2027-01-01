import { ReactNode, useState } from "react";
import { fmt, Item, OwnItem, OwnItemSide, OwnItemsReport, signed } from "../api";
import { percent, t } from "../i18n";

/** A win rate says something from this many matches with the item. */
const ENOUGH_WITH = 10;
/** The rows shown before the rest is asked for. */
const ROWS = 20;

/** The player's number with the others' under it. */
function Both({ mine, theirs, title }: { mine: string | null; theirs: string; title?: string }) {
  return (
    <td title={title}>
      <b>{mine ?? "–"}</b>
      <small>{t("them {n}", { n: theirs })}</small>
    </td>
  );
}

/** What the player buys on a hero beside what others buy on it: what to keep buying, what to change, what to try,
 *  and every item's numbers. `who` names the others as a label, `inText` inside a sentence. */
export default function OwnItemsView({ report, catalog, who, inText }: { report: OwnItemsReport; catalog: Map<string, Item>; who: string; inText: string }) {
  const [all, setAll] = useState(false);
  const own = report.items;
  const hero = report.played.find((p) => p.hero_id === own?.hero_id);
  if (!own) return <p className="mg-empty">{t("You haven't played in the last {d} days, so there's nothing to look at yet.", { d: report.days })}</p>;
  if (!hero || own.items.length === 0)
    return (
      <p className="mg-empty">
        {t("You played this hero in {n} {n|match|matches} over the last {d} days. It takes at least {m} to see what works for you.", { n: own.mine.matches, d: report.days, m: report.enough })}
      </p>
    );
  const name = (item: string) => catalog.get(item)?.name ?? item;
  const of = (item: string) => own.items.find((i) => i.item === item);
  const share = (n: number) => percent(fmt(n, 0));
  const row = (item: string, title: string, text: ReactNode) => (
    <div key={item} className="mg-fit">
      <img className="mg-fit-item" src={catalog.get(item)?.icon} alt="" loading="lazy" />
      <div>
        <b>{title}</b>
        <small>{text}</small>
      </div>
    </div>
  );
  const won = (s: OwnItemSide) => (s.matches >= ENOUGH_WITH ? share(s.win_rate) : null);
  const shown = all ? own.items : own.items.slice(0, ROWS);
  return (
    <>
      <p className="mg-only">
        <img src={hero.icon} alt="" />
        <span>
          {t("{hero}, last {d} days: {n} matches, {w} won", { hero: hero.name, d: report.days, n: fmt(own.mine.matches), w: share((own.mine.wins / own.mine.matches) * 100) })}
        </span>
      </p>
      <p className="muted">
        {t("Here's what you buy, and what {who} buy on the same hero. One player's numbers jump around with luck, so everyone's results count more here than yours.", { who: inText })}
      </p>
      <div className="mg-fits">
        <section>
          <h3>{t("Keep buying")}</h3>
          {own.works.length === 0 && <p className="mg-empty">{t("Nothing you buy often stands out yet.")}</p>}
          {own.works.map((item) => {
            const i = of(item);
            return i && row(item, name(item), t("You buy it in {p} of your matches and win {w} of them. {who}: {o}.", { p: share(i.mine.bought), w: share(i.mine.win_rate), who, o: share(i.others.win_rate) }));
          })}
        </section>
        <section>
          <h3>{t("Swap these")}</h3>
          {own.swaps.length === 0 && <p className="mg-empty">{t("Nothing you buy often does badly on {hero}.", { hero: hero.name })}</p>}
          {own.swaps.map((s) =>
            row(
              s.other,
              t("{a} instead of {b}", { a: name(s.other), b: name(s.item) }),
              t("On {hero}, {b} does {m} points worse than others at the same cost and {a} {n} points better.", { hero: hero.name, a: name(s.other), b: name(s.item), m: fmt(Math.abs(s.edge), 1), n: fmt(s.other_edge, 1) }),
            ),
          )}
        </section>
        <section>
          <h3>{t("Worth a try")}</h3>
          {own.tries.length === 0 && <p className="mg-empty">{t("You already buy what works for others.")}</p>}
          {own.tries.map((item) => {
            const i = of(item);
            return i && row(item, name(item), t("{who} buy it in {p} of their matches and win {w} of them. You buy it in {m}.", { who, p: share(i.others.bought), w: share(i.others.win_rate), m: share(i.mine.bought) }));
          })}
        </section>
      </div>
      <h3 className="mg-subtitle">{t("Every item")}</h3>
      <p className="muted">
        {t("The last column says how many points more often {hero} wins with an item than with others at the same cost. Your own matches are counted in.", { hero: hero.name })}
      </p>
      <table className="mg-table own-items">
        <thead>
          <tr>
            <th>{t("Item")}</th>
            <th>{t("Bought in")}</th>
            <th>{t("Win rate")}</th>
            <th>{t("Minute")}</th>
            <th>{t("Same cost")}</th>
          </tr>
        </thead>
        <tbody>
          {shown.map((i: OwnItem) => (
            <tr key={i.item}>
              <td>
                <span className="mg-item">
                  <img src={catalog.get(i.item)?.icon} alt="" loading="lazy" />
                  {name(i.item)}
                </span>
              </td>
              <Both mine={share(i.mine.bought)} theirs={share(i.others.bought)} title={t("{n} of {m}", { n: i.mine.matches, m: own.mine.matches })} />
              <Both mine={won(i.mine)} theirs={share(i.others.win_rate)} title={won(i.mine) ? undefined : t("Too few of your matches to say")} />
              <Both mine={i.mine.matches > 0 ? fmt(i.mine.minute, 0) : null} theirs={fmt(i.others.minute, 0)} />
              <td className={i.edge >= 1 ? "good" : i.edge <= -1 ? "bad" : ""}>
                <b>{signed(i.edge, 1)}</b>
              </td>
            </tr>
          ))}
        </tbody>
      </table>
      {own.items.length > ROWS && (
        <button className="ghost small" onClick={() => setAll(!all)}>
          {all ? t("Show fewer") : t("Show all {n}", { n: own.items.length })}
        </button>
      )}
    </>
  );
}
