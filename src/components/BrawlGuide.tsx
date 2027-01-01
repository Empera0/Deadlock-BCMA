import { useEffect, useState } from "react";
import { api, BrawlGuide as Guide, BrawlPoints, fmt, Hero, ItemTier, PointStep, signed } from "../api";
import { named } from "../engineText";
import { percent, t } from "../i18n";
import ErrorNote from "./ErrorNote";

/** The strongest items are only in Street Brawl. They have no price, and the data gives them this one. */
const LEGENDARY = 9_999;
export const costName = (cost: number) => (cost === LEGENDARY ? t("Legendary") : fmt(cost));

/** How far from its cost's average an item is called good or bad, in win rate points. */
const CLEAR = 1;
export const edgeClass = (edge: number) => (edge >= CLEAR ? "good" : edge <= -CLEAR ? "bad" : "muted");

/** An item, and the points it wins more or less than others at its cost. */
function Pick({ item, withCost }: { item: ItemTier; withCost?: boolean }) {
  return (
    <div className="brawl-pick" title={`${item.name}: ${t("{p} won in {n} matches", { p: percent(fmt(item.win_rate, 1)), n: fmt(item.matches) })}`}>
      <img className={item.category} src={item.icon} alt="" loading="lazy" />
      <span>
        {item.name}
        {withCost && <small className="muted"> {costName(item.cost)}</small>}
      </span>
      <b className={edgeClass(item.edge)}>{signed(item.edge, 1)}</b>
    </div>
  );
}

/** Every item by its cost, the best on the hero first; typing what is offered leaves only those, the best on top. */
function Picks({ items, hero }: { items: ItemTier[]; hero: Hero }) {
  const [typed, setTyped] = useState("");
  const offered = typed
    .split(",")
    .map((name) => name.trim())
    .filter(Boolean);
  const found = items.filter((i) => offered.some((name) => named(i.name, name))).sort((a, b) => b.edge - a.edge);
  const costs = [...new Set(items.map((i) => i.cost))].sort((a, b) => a - b);
  return (
    <div className="group">
      <h3>{t("What to pick")}</h3>
      <p className="muted">
        {t("Type the items you're offered and take the one on top. The number says how many points more often {hero} wins with an item than with others at the same cost.", { hero: hero.name })}
      </p>
      <input className="draft-search brawl-search" placeholder={t("What are you offered? Put commas between the names…")} value={typed} onChange={(e) => setTyped(e.target.value)} />
      {offered.length > 0 ? (
        <div className="brawl-offered">
          {found.length === 0 && <p className="muted">{t("No items found.")}</p>}
          {found.map((i) => (
            <Pick key={i.item} item={i} withCost />
          ))}
        </div>
      ) : (
        <div className="brawl-picks">
          {costs.map((cost) => (
            <div key={cost}>
              <h4>{costName(cost)}</h4>
              {items
                .filter((i) => i.cost === cost)
                .map((i) => (
                  <Pick key={i.item} item={i} />
                ))}
            </div>
          ))}
        </div>
      )}
    </div>
  );
}

/** Ability upgrades in the order they are taken. */
export function Steps({ steps, hero }: { steps: PointStep[]; hero: Hero }) {
  return (
    <div className="order-steps">
      {steps.map(([slot, tier], i) => {
        const ability = hero.abilities?.[slot];
        return (
          <span key={i} className="order-step" title={`${ability?.name ?? ""} ${tier}`}>
            <img src={ability?.icon} alt={ability?.name ?? ""} />
            <b>{tier}</b>
          </span>
        );
      })}
    </div>
  );
}

/** Where the points go before each round, and the ways to spend the first ones. */
function Points({ points, hero }: { points: BrawlPoints; hero: Hero }) {
  return (
    <div className="group">
      <h3>{t("Where your points go")}</h3>
      <p className="muted">{t("Every ability is open from the start, and everyone gets the same points before a round. In this order {hero} wins the most.", { hero: hero.name })}</p>
      <div className="brawl-rounds">
        {points.rounds.map((steps, i) => (
          <div key={i}>
            <small className="muted">{t("Round {n}", { n: i + 1 })}</small>
            <Steps steps={steps} hero={hero} />
          </div>
        ))}
      </div>
      <h4>{t("Ways to start")}</h4>
      <p className="muted">{t("How players spend the first points, and how many points more or less often they win than {hero} does on average.", { hero: hero.name })}</p>
      {points.openings.map((o, i) => (
        <div key={i} className="brawl-opening">
          <Steps steps={o.steps} hero={hero} />
          <b className={edgeClass(o.edge)}>{signed(o.edge, 1)}</b>
          <small className="muted">
            {t("{n} matches, {w}% won", { n: fmt(o.matches), w: fmt(o.win_rate, 1) })}
            {o.usual && ` · ${t("what most players do")}`}
          </small>
        </div>
      ))}
    </div>
  );
}

/** What to take on a hero in Street Brawl. */
export function useBrawlGuide(heroId: number | null): { guide: Guide | null; error: unknown; retry: () => void } {
  const [state, setState] = useState<{ hero: number | null; guide: Guide | null; error: unknown }>({ hero: null, guide: null, error: null });
  const [attempt, setAttempt] = useState(0);
  useEffect(() => {
    if (heroId === null) return;
    let stale = false;
    setState({ hero: heroId, guide: null, error: null });
    api
      .brawlGuide(heroId)
      .then((guide) => !stale && setState({ hero: heroId, guide, error: null }))
      .catch((error) => !stale && setState({ hero: heroId, guide: null, error }));
    return () => {
      stale = true;
    };
  }, [heroId, attempt]);
  const own = state.hero === heroId;
  return { guide: own ? state.guide : null, error: own ? state.error : null, retry: () => setAttempt((a) => a + 1) };
}

/** A hero's page for Street Brawl: what to pick out of the items on offer, and where the ability points go. */
export default function BrawlGuide({ hero }: { hero: Hero }) {
  const { guide, error, retry } = useBrawlGuide(hero.id);
  return (
    <>
      <ErrorNote error={error} onRetry={retry} />
      {!guide && !error && <p className="muted">{t("Working…")}</p>}
      {guide?.points && <Points points={guide.points} hero={hero} />}
      {guide && <Picks items={guide.items} hero={hero} />}
    </>
  );
}
