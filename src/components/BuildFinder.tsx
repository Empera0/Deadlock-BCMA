import { useEffect, useMemo, useState } from "react";
import { api, Build, fmt, GameBuild, GameBuildGroup, GameBuilds as Found, GameBuildStudy, Hero, Item, signed } from "../api";
import { COMMA, date, percent, t } from "../i18n";
import { SETTINGS, useSetting } from "../settings";
import { isLink, readLink } from "../share";
import { edgeClass, Steps } from "./BrawlGuide";
import ErrorNote from "./ErrorNote";
import Overlay from "./Overlay";
import RankRange from "./RankRange";

/** How long the search stays as it is before it is looked up, ms. */
const TYPED_MS = 500;
/** An item that fewer players of the build buy than this is shown faint, percent. */
const RARE = 15;

/** The game's own headings of a build; translated where shown. */
const HEADINGS: Record<string, string> = { lane: "Laning", early: "Early game", mid: "Mid game", late: "Late game" };

type Sort = "matches" | "edge";

const nameOf = (b: GameBuild) => b.written || t("Build {n}", { n: b.id });

/** A command's answer for what is asked now, its error, and a way to ask again. */
function useAnswer<T>(ask: () => Promise<T>, of: unknown[]): { answer: T | null; error: string; busy: boolean; retry: () => void } {
  const [state, setState] = useState<{ answer: T | null; error: string; busy: boolean }>({ answer: null, error: "", busy: true });
  const [attempt, setAttempt] = useState(0);
  useEffect(() => {
    let stale = false;
    setState((s) => ({ ...s, error: "", busy: true }));
    ask()
      .then((answer) => !stale && setState({ answer, error: "", busy: false }))
      .catch((e) => !stale && setState({ answer: null, error: String(e), busy: false }));
    return () => {
      stale = true;
    };
  }, [...of, attempt]);
  return { ...state, retry: () => setAttempt((a) => a + 1) };
}

/** A build's items under its author's headings, each with how many of its players buy it, when, and how it does. */
function Group({ group, items, study }: { group: GameBuildGroup; items: Map<string, Item>; study: GameBuildStudy | null }) {
  const heading = HEADINGS[group.heading] ? t(HEADINGS[group.heading]) : group.written;
  return (
    <section>
      <h4>
        {heading}
        {group.optional && <small>{t("optional")}</small>}
      </h4>
      {group.written_note && <p className="muted">{group.written_note}</p>}
      <div className="gb-items">
        {group.items.map((l, i) => {
          const item = items.get(l.item);
          if (!item) return null;
          const used = study?.used.find((u) => u.item === l.item);
          const edge = study?.edges[l.item];
          const few = study !== null && study.used.length > 0 && (used?.bought ?? 0) < RARE;
          return (
            <div key={i} className={few ? "few" : ""} title={l.written_note || item.name}>
              <img className={item.category} src={item.icon} alt="" loading="lazy" />
              <span>
                {item.name}
                <small>
                  {used ? t("{p} buy it, minute {m}", { p: percent(fmt(used.bought, 0)), m: fmt(used.minute, 0) }) : study && study.used.length > 0 ? t("hardly anyone buys it") : t("{n} souls", { n: fmt(item.cost) })}
                </small>
                {l.written_note && <small className="gb-note">{l.written_note}</small>}
              </span>
              {edge !== undefined && <b className={edgeClass(edge)}>{signed(edge, 1)}</b>}
            </div>
          );
        })}
      </div>
    </section>
  );
}

/** One build closely: how it does, what to change in it, what its players buy, and its ability order. */
function Detail({ build, hero, items, badge, maxBadge, onBack, onOpen }: { build: GameBuild; hero: Hero; items: Map<string, Item>; badge: number; maxBadge: number | null; onBack: () => void; onOpen: (opened: Build) => void }) {
  const { answer: study, error, retry } = useAnswer(() => api.gameBuildStudy(build.hero_id, build.id, badge, maxBadge), [build.id, badge, maxBadge]);
  const name = (item: string) => items.get(item)?.name ?? item;
  const known = (study?.used.length ?? 0) > 0;
  const { record } = build;
  return (
    <>
      <div className="gb-title">
        <button className="ghost" onClick={onBack}>
          ‹ {t("All builds")}
        </button>
        <strong>{nameOf(build)}</strong>
        <button className="primary" disabled={!study} onClick={() => study && onOpen(study.build)}>
          {t("Open this build")}
        </button>
      </div>
      <div className="gb-body">
        <ErrorNote error={error} onRetry={retry} />
        {build.written_note && <p className="gb-about">{build.written_note}</p>}
        <div className="tiles">
          <div>
            <span>{t("Matches")}</span>
            <b>{record ? fmt(record.matches) : t("too few")}</b>
          </div>
          <div>
            <span>{t("Win rate")}</span>
            <b>{record ? percent(fmt(record.win_rate, 1)) : "–"}</b>
          </div>
          <div title={t("Points above or below {hero}'s other in-game builds. A build with few matches is kept close to zero.", { hero: hero.name })}>
            <span>{t("Vs other builds")}</span>
            <b className={record ? edgeClass(record.edge) : ""}>{record ? signed(record.edge, 1) : "–"}</b>
          </div>
        </div>
        {!study && !error && <p className="muted">{t("Working…")}</p>}
        {study && (
          <>
            <h3>{t("What to change")}</h3>
            {study.swaps.map((s) => (
              <div key={s.item} className="gb-swap">
                <img className={items.get(s.other)?.category} src={items.get(s.other)?.icon} alt="" />
                <span>
                  <b>{t("{a} instead of {b}", { a: name(s.other), b: name(s.item) })}</b>
                  <small>
                    {t("On {hero}, {b} does {m} points worse than others at the same cost and {a} {n} points better.", { hero: hero.name, a: name(s.other), b: name(s.item), m: fmt(Math.abs(s.edge), 1), n: fmt(s.other_edge, 1) })}
                    {s.listed && " " + t("The build has it as an option.")}
                  </small>
                </span>
              </div>
            ))}
            {study.swaps.length === 0 && <p className="muted">{t("Nothing stands out. Its items do as well on {hero} as others at the same cost.", { hero: hero.name })}</p>}
          </>
        )}
        <h3>{t("Items of the build")}</h3>
        {study && (
          <p className="muted">
            {known
              ? t("How many of the build's players buy each item, and when. The number on the right says how many points more often {hero} wins with it than with others at the same cost.", { hero: hero.name })
              : t("Too few matches at these ranks to say what its players really buy.")}
          </p>
        )}
        {build.groups.map((g, i) => (
          <Group key={i} group={g} items={items} study={study} />
        ))}
        {build.gone > 0 && <p className="muted">{t("{n} of its items {n|is|are} no longer in the game.", { n: build.gone })}</p>}
        {build.order.length > 0 && (
          <>
            <h3>{t("Ability order")}</h3>
            <Steps steps={build.order} hero={hero} />
          </>
        )}
        {study && (
          <p className="muted">
            {known
              ? t("It opens with the items its players still have at the end, in the order they buy them.")
              : t("It opens with what its author always buys, as far as the slots allow.")}
            {study.sold.length > 0 && " " + t("Left out, because they're sold on the way: {items}.", { items: study.sold.map(name).join(COMMA) })}
          </p>
        )}
      </div>
    </>
  );
}

/** Opens a build from elsewhere: from a pasted link, or one that a player shared inside the game. Those are listed by
 *  hero, the most played ones or the ones with a text in their name, each with how it does at the chosen ranks. */
export default function BuildFinder({ hero: current, heroes, items, onOpen, onClose }: { hero: string; heroes: Hero[]; items: Map<string, Item>; onOpen: (build: Partial<Build>, what: string) => void; onClose: () => void }) {
  const [heroClass, setHeroClass] = useState(current);
  const hero = heroes.find((h) => h.class_name === heroClass) ?? heroes[0];
  const [typed, setTyped] = useState("");
  const [search, setSearch] = useState("");
  const [sort, setSort] = useState<Sort>("matches");
  const [picked, setPicked] = useState<GameBuild | null>(null);
  const [badLink, setBadLink] = useState("");
  const [badgeSetting] = useSetting(SETTINGS.draftBadge);
  const [maxSetting] = useSetting(SETTINGS.draftMaxBadge);
  const badge = Number(badgeSetting) || 0;
  const maxBadge = maxSetting ? Number(maxSetting) : null;
  const type = (text: string) => {
    setTyped(text);
    setBadLink("");
    if (!isLink(text)) return;
    try {
      onOpen(readLink(text, heroes, [...items.values()]), t("Opened the build from the link"));
      onClose();
    } catch (e) {
      setBadLink(e instanceof Error ? e.message : String(e));
    }
  };
  const wanted = isLink(typed) ? "" : typed.trim();
  useEffect(() => {
    const timer = setTimeout(() => setSearch(wanted), TYPED_MS);
    return () => clearTimeout(timer);
  }, [wanted]);
  const { answer: found, error, busy, retry } = useAnswer<Found>(() => api.gameBuilds(hero.id, search, badge, maxBadge), [hero.id, search, badge, maxBadge]);
  const shown = useMemo(
    () => [...(found?.builds ?? [])].sort((a, b) => (b.record?.[sort] ?? -Infinity) - (a.record?.[sort] ?? -Infinity) || (b.updated ?? 0) - (a.updated ?? 0)),
    [found, sort],
  );
  const waiting = busy || wanted !== search;
  const heroOf = (b: GameBuild) => heroes.find((h) => h.id === b.hero_id) ?? hero;
  return (
    <Overlay onClose={onClose}>
      <div className="game-builds" role="dialog" aria-label={t("Deadlock builds")}>
        <div className="gb-head">
          <strong>{t("Deadlock builds")}</strong>
          <RankRange inline />
          <button className="ghost small" onClick={onClose}>
            {t("Close")}
          </button>
        </div>
        {picked ? (
          <Detail
            build={found?.builds.find((b) => b.id === picked.id) ?? picked}
            hero={heroOf(picked)}
            items={items}
            badge={badge}
            maxBadge={maxBadge}
            onBack={() => setPicked(null)}
            onOpen={({ hero, purchases, active, imbues, ability_tiers }) => {
              // Its level goes with what it costs.
              onOpen({ hero, purchases, active, imbues, ability_tiers, upto: null, souls: null, copied_ult: null }, t("Opened {name}", { name: nameOf(picked) }));
              onClose();
            }}
          />
        ) : (
          <>
            <div className="gb-bar">
              <select value={hero.class_name} onChange={(e) => setHeroClass(e.target.value)} aria-label={t("Hero")}>
                {[...heroes]
                  .sort((a, b) => a.name.localeCompare(b.name))
                  .map((h) => (
                    <option key={h.class_name} value={h.class_name}>
                      {h.name}
                    </option>
                  ))}
              </select>
              <input placeholder={t("A build's name or number in the game, or a build link…")} value={typed} onChange={(e) => type(e.target.value)} autoFocus />
              <div className="segmented">
                <button className={sort === "matches" ? "on" : ""} onClick={() => setSort("matches")}>
                  {t("Most played")}
                </button>
                <button className={sort === "edge" ? "on" : ""} onClick={() => setSort("edge")}>
                  {t("Wins most")}
                </button>
              </div>
            </div>
            <div className="gb-body">
              {badLink && <p className="error">{badLink}</p>}
              <ErrorNote error={error} onRetry={retry} />
              {waiting && <p className="muted">{t("Working…")}</p>}
              {!waiting && found && shown.length === 0 && (
                <p className="muted">{search ? t("No build of {hero} has that in its name. Only builds published in the game can be found.", { hero: hero.name }) : t("Not enough matches.")}</p>
              )}
              {!waiting && found && shown.length > 0 && (
                <>
                  <p className="muted">
                    {t("In-game builds of {hero} win {p} on average, over {n} matches of the last 30 days. Click one to see what its players really buy and what to change.", {
                      hero: heroOf(shown[0]).name,
                      p: percent(fmt(found.average, 1)),
                      n: fmt(found.matches),
                    })}
                  </p>
                  <table className="hero-tiers">
                    <thead>
                      <tr>
                        <th>{t("Build")}</th>
                        <th>{t("Matches")}</th>
                        <th>{t("Win rate")}</th>
                        <th title={t("Points above or below {hero}'s other in-game builds. A build with few matches is kept close to zero.", { hero: heroOf(shown[0]).name })}>{t("Vs other builds")}</th>
                        <th>{t("Updated")}</th>
                      </tr>
                    </thead>
                    <tbody>
                      {shown.map((b) => (
                        <tr key={b.id} onClick={() => setPicked(b)}>
                          <td title={nameOf(b)}>
                            <button>{nameOf(b)}</button>
                          </td>
                          <td>{b.record ? fmt(b.record.matches) : <small className="muted">{t("too few")}</small>}</td>
                          <td>{b.record ? percent(fmt(b.record.win_rate, 1)) : "–"}</td>
                          <td className={b.record ? edgeClass(b.record.edge) : ""}>{b.record ? signed(b.record.edge, 1) : "–"}</td>
                          <td>{b.updated ? date(b.updated) : "–"}</td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </>
              )}
            </div>
          </>
        )}
      </div>
    </Overlay>
  );
}
