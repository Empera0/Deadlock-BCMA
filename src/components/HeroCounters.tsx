import { useEffect, useState } from "react";
import { api, CounterItem, fmt, Hero, Mode, signed } from "../api";
import { t } from "../i18n";
import { costName } from "./BrawlGuide";
import ErrorNote from "./ErrorNote";

/** Items shown at each cost. */
const SHOWN = 6;
/** How much more often an item is bought is said from this many times as often. */
const OFTEN = 1.15;
/** From this many points more, an item is a strong answer. */
const STRONG = 0.5;

/** What to buy against a hero: at each cost the items that win more there than others that cost the same. */
export default function HeroCounters({ mode, hero, badge, maxBadge }: { mode: Mode; hero: Hero; badge: number; maxBadge: number | null }) {
  const [items, setItems] = useState<CounterItem[] | null>(null);
  const [error, setError] = useState<unknown>(null);
  const [attempt, setAttempt] = useState(0);

  useEffect(() => {
    let stale = false;
    setItems(null);
    setError(null);
    api
      .heroCounters(mode, hero.id, badge, maxBadge)
      .then((found) => !stale && setItems(found))
      .catch((e) => !stale && setError(e));
    return () => {
      stale = true;
    };
  }, [mode, hero.id, badge, maxBadge, attempt]);

  const costs = [...new Set(items?.map((i) => i.cost))].sort((a, b) => a - b);
  return (
    <div className="group">
      <h3>{t("What to buy against {hero}", { hero: hero.name })}</h3>
      <ErrorNote error={error} onRetry={() => setAttempt((a) => a + 1)} />
      {!items && !error && <p className="muted">{t("Working…")}</p>}
      {items?.length === 0 && <p className="muted">{t("No item stands out against {hero}. Buy what you usually buy.", { hero: hero.name })}</p>}
      {items && items.length > 0 && (
        <>
          <p className="muted">
            {t("These win more often against {hero} than other items at the same cost. The number on the right says by how many points. A number like 2× after the name says how much more often people buy it against {hero}.", { hero: hero.name })}
          </p>
          <div className="counters">
            {costs.map((cost) => (
              <div key={cost}>
                <h4>{costName(cost)}</h4>
                {items
                  .filter((i) => i.cost === cost)
                  .slice(0, SHOWN)
                  .map((i) => (
                    <div key={i.item} className="brawl-pick">
                      <img className={i.category} src={i.icon} alt="" loading="lazy" />
                      <span title={i.name}>
                        {i.name}
                        {i.bought >= OFTEN && <small className="muted"> {fmt(i.bought, 1)}×</small>}
                      </span>
                      <b className={i.win_pp >= STRONG ? "good" : "muted"}>{signed(i.win_pp, 1)}</b>
                    </div>
                  ))}
              </div>
            ))}
          </div>
        </>
      )}
    </div>
  );
}
