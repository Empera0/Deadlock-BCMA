import { useEffect, useMemo, useState } from "react";
import { WEB } from "#platform";
import { findLiveMatch } from "../live";
import { SETTINGS, useSetting } from "../settings";
import RankRange from "./RankRange";
import LobbyScout from "./LobbyScout";
import { api, LiveMatch, DraftFocus, DraftPick, DraftReason, DraftReport, fmt, Hero, MatchPreset, signed } from "../api";
import ErrorNote from "./ErrorNote";
import { named } from "../engineText";
import { percent, t } from "../i18n";

const TEAM_SIZE = 6;
/** Heroes a side takes: your team without you, the enemy team, the bans. */
const LIMIT: Record<Side, number> = { allies: TEAM_SIZE - 1, enemies: TEAM_SIZE, banned: 12 };
/** With an account, "my heroes" are the ones played at least this often. */
const MY_HERO_MATCHES = 3;
const SHOWN = 12;

type Side = "allies" | "enemies" | "banned";
/** The draft sides; translated where shown. */
const SIDES: [Side, string][] = [
  ["allies", "Your team"],
  ["enemies", "Enemy team"],
  ["banned", "Bans"],
];

/** A fit smaller than this (in win rate points) is shown plain. */
const FIT_PP = 0.5;

/** How every other hero has done beside the placed allies and against the placed enemies, the best fit first. */
function FitTable({ fits, byId, placed, onAdd }: { fits: DraftFocus[]; byId: Map<number, Hero>; placed: Set<number>; onAdd: (id: number) => void }) {
  const rows = useMemo(() => {
    const ids = new Set(fits.flatMap((f) => f.fits.map((x) => x.hero_id)));
    const allies = new Set(fits.filter((f) => f.ally).map((f) => f.hero_id));
    // The heroes still free, and the allies with each other; enemies and bans have no row.
    return [...ids]
      .filter((id) => byId.has(id) && (!placed.has(id) || allies.has(id)))
      .map((id) => {
        const cells = fits.map((f) => (f.hero_id === id ? null : (f.fits.find((x) => x.hero_id === id) ?? null)));
        return { id, ally: allies.has(id), cells, total: cells.reduce((sum, c) => sum + (c?.points ?? 0), 0) };
      })
      .sort((a, b) => Number(b.ally) - Number(a.ally) || b.total - a.total);
  }, [fits, byId, placed]);
  return (
    <div className="draft-fit-wrap">
      <table className="draft-fit">
        <thead>
          <tr>
            <th />
            {fits.map((f) => (
              <th key={f.hero_id} className={f.ally ? "ally" : "enemy"} title={f.ally ? t("Win rate together, on the same team") : t("Win rate against this enemy")}>
                <img src={byId.get(f.hero_id)?.icon} alt="" />
                <small>{f.ally ? t("with") : t("against")}</small>
              </th>
            ))}
            <th title={t("Win rate points above what the heroes' own win rates would suggest, added up")}>{t("Fit")}</th>
          </tr>
        </thead>
        <tbody>
          {rows.map((r) => {
            const h = byId.get(r.id)!;
            const used = placed.has(r.id);
            return (
              <tr key={r.id} className={r.ally ? "ally" : ""}>
                <td>
                  <button className="ghost small" disabled={used} onClick={() => onAdd(r.id)} title={used ? h.name : t("Add {name} to the side you're adding to", { name: h.name })}>
                    <img src={h.icon} alt="" />
                    {h.name}
                  </button>
                </td>
                {r.cells.map((c, i) => (
                  <td
                    key={fits[i].hero_id}
                    className={c && c.points >= FIT_PP ? "good" : c && c.points <= -FIT_PP ? "bad" : "muted"}
                    title={c?.rate != null ? t("{n} matches · {p} pts beyond expected", { n: fmt(c.matches), p: signed(c.points, 1) }) : undefined}
                  >
                    {c === null ? "" : c.rate === null ? "–" : percent(fmt(c.rate, 0))}
                  </td>
                ))}
                <td className={r.total >= FIT_PP ? "good" : r.total <= -FIT_PP ? "bad" : "muted"}>
                  <b>{signed(r.total, 1)}</b>
                </td>
              </tr>
            );
          })}
        </tbody>
      </table>
    </div>
  );
}

/** Reasons colored for the player's team: what helps an enemy hero is bad news. */
function Reasons({ reasons, enemy = false }: { reasons: DraftReason[]; enemy?: boolean }) {
  if (!reasons.length) return null;
  return (
    <ul className="draft-reasons">
      {reasons.map((r) => (
        <li key={r.label} className={r.points >= 0 !== enemy ? "good" : "bad"} title={t("{n} matches", { n: fmt(r.matches) })}>
          {r.label} <b>{signed(r.points, 2)}</b>
        </li>
      ))}
    </ul>
  );
}

/** A hero worth picking. A click anywhere on the row adds it, unless there is nothing to add it to. */
function PickRow({ pick, rank, used, onAdd, onPlan }: { pick: DraftPick; rank: number; used: boolean; onAdd?: () => void; onPlan: () => void }) {
  return (
    <div className={"draft-pick" + (used ? " used" : onAdd ? " adds" : "")} onClick={onAdd}>
      <span className="draft-rank">{rank}</span>
      <img src={pick.icon} alt="" />
      <div className="draft-pick-main">
        <div className="draft-pick-head">
          {/* The keyboard's way to the same click: it goes up to the row. */}
          <button className="draft-pick-name" disabled={used || !onAdd} title={t("Add {name} to the side you're adding to", { name: pick.name })}>
            {pick.name}
          </button>
          <span className="muted">{t(pick.hero_type)}</span>
          <b className={pick.edge >= 0 ? "good" : "bad"} title={t("How many win rate points the pick adds to your team's chances")}>
            {t("{n} pts", { n: signed(pick.edge, 2) })}
          </b>
          {pick.team_rate !== null && <span className="muted">{t("team {n}%", { n: fmt(pick.team_rate, 1) })}</span>}
        </div>
        <div className="draft-parts muted">
          {t("Strength {a} · matchups {b} · lane {c}", { a: signed(pick.strength, 2), b: signed(pick.counter, 2), c: signed(pick.lane, 2) })}
          {pick.mine && ` · ${t("your record {n} ({pct}% in {m})", { n: signed(pick.comfort, 2), pct: fmt(pick.mine[1], 0), m: pick.mine[0] })}`}
        </div>
        <Reasons reasons={pick.reasons} />
      </div>
      <button className="ghost small" onClick={(e) => (e.stopPropagation(), onPlan())} title={t("Open the master builder for this hero with both teams and the lane")}>
        {t("Plan build")}
      </button>
    </div>
  );
}

/** Which hero to pick into the enemies, what to ban, and how the draft stands. */
export default function DraftView({ heroes, onPlan }: { heroes: Hero[]; onPlan: (preset: MatchPreset) => void }) {
  const [teams, setTeams] = useState<Record<Side, number[]>>({ allies: [], enemies: [], banned: [] });
  const [lane, setLane] = useState<number[]>([]);
  const [side, setSide] = useState<Side>("enemies");
  const [badgeSetting] = useSetting(SETTINGS.draftBadge);
  const badge = Number(badgeSetting) || 0;
  const [maxSetting] = useSetting(SETTINGS.draftMaxBadge);
  const maxBadge = maxSetting ? Number(maxSetting) : null;
  const [account] = useSetting(SETTINGS.account);
  const [onlyMine, setOnlyMine] = useState(false);
  const [liveNote, setLiveNote] = useState("");
  const [live, setLive] = useState<LiveMatch | null>(null);
  const [query, setQuery] = useState("");
  const [report, setReport] = useState<DraftReport | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const byId = useMemo(() => new Map(heroes.map((h) => [h.id, h])), [heroes]);
  const placed = new Set([...teams.allies, ...teams.enemies, ...teams.banned]);

  // The statistics are cached, so the draft is worked out again on every change.
  const [attempt, setAttempt] = useState(0);
  useEffect(() => {
    let stale = false;
    const timer = setTimeout(() => {
      setBusy(true);
      setError("");
      api
        .draftPicks(teams.allies, teams.enemies, lane, teams.banned, badge, maxBadge, account.trim() || null)
        .then((r) => !stale && setReport(r))
        .catch((e) => !stale && setError(String(e)))
        .finally(() => !stale && setBusy(false));
    }, 300);
    return () => {
      stale = true;
      clearTimeout(timer);
    };
  }, [teams, lane, badge, maxBadge, account, attempt]);

  const full = teams[side].length >= LIMIT[side];
  const add = (id: number) => {
    if (placed.has(id) || full) return;
    setTeams({ ...teams, [side]: [...teams[side], id] });
  };
  const remove = (s: Side, id: number) => {
    setTeams({ ...teams, [s]: teams[s].filter((x) => x !== id) });
    setLane(lane.filter((x) => x !== id));
  };
  const toggleLane = (id: number) => setLane(lane.includes(id) ? lane.filter((x) => x !== id) : [...lane, id]);
  const plan = (pick: DraftPick) => {
    const cls = (ids: number[]) => ids.map((id) => byId.get(id)?.class_name).filter((c): c is string => !!c);
    onPlan({
      key: `draft-${pick.hero}-${Date.now()}`,
      match_id: 0,
      player_name: t("Draft"),
      hero: pick.hero,
      allies: cls(teams.allies),
      enemies: cls(teams.enemies),
      lane: cls(lane),
      net_worth: 0,
      won: false,
      bought: [],
    });
  };

  const shown = useMemo(() => {
    const picks = report?.picks ?? [];
    const mine = onlyMine ? picks.filter((p) => (p.mine?.[0] ?? 0) >= MY_HERO_MATCHES) : picks;
    return mine.slice(0, SHOWN);
  }, [report, onlyMine]);
  // Every hero can be placed; heroes with too few matches are only left out of the picks.
  const grid = heroes.filter((h) => !query || named(h.name, query));

  const slots = (s: "allies" | "enemies") => {
    const size = s === "allies" ? TEAM_SIZE - 1 : TEAM_SIZE;
    return (
      <div className={"lobby-team " + s + (side === s ? " on" : "")} onClick={() => setSide(s)}>
        <h4>
          <span>{s === "allies" ? t("Your team") : t("Enemy team")}</span>
          <small>{s === "allies" ? t("{n}/{m} besides you", { n: teams.allies.length, m: size }) : `${teams.enemies.length}/${size}`}</small>
          {side === s && <em>{t("adding here")}</em>}
        </h4>
        <div className="lobby-slots">
          {Array.from({ length: size }, (_, i) => {
            const id = teams[s][i];
            const h = id !== undefined ? byId.get(id) : undefined;
            // Not just the number: some heroes have the same one for an id, and would stay on the board when removed.
            if (!h) return <span key={`empty ${i}`} className="lobby-slot empty" />;
            const inLane = lane.includes(h.id);
            return (
              <span key={h.id} className={"lobby-slot " + s + (inLane ? " lane" : "")} title={h.name}>
                <img src={h.icon} alt="" />
                <button className="lobby-x" onClick={(e) => (e.stopPropagation(), remove(s, h.id))} title={t("Remove")}>
                  ×
                </button>
                {s === "enemies" && (
                  <button className="lobby-lane" onClick={(e) => (e.stopPropagation(), toggleLane(h.id))} title={t("Mark as an enemy in your lane")}>
                    {inLane ? t("in lane") : t("lane?")}
                  </button>
                )}
              </span>
            );
          })}
        </div>
      </div>
    );
  };

  return (
    <div className="draft-view lobby">
      <div className="lobby-bar">
        <RankRange inline />
        <span className="pill muted" title={t("Your own record on each hero comes from this account. You can change it in Settings.")}>
          {account.trim() ? t("Your account: {id}", { id: account.trim() }) : t("No account yet. Add it in Settings to count your own record")}
        </span>
        {liveNote && <span className="muted">{liveNote}</span>}
        {busy && <span className="muted">{t("Working…")}</span>}
        <span className="spacer" />
        <button onClick={() => (setTeams({ allies: [], enemies: [], banned: [] }), setLane([]))}>{t("Clear")}</button>
        {!WEB && (
          <button
            title={t("Fills in both teams and your lane from the match you're in right now, using the game's console log (-condebug)")}
            onClick={() => {
              setLiveNote(t("Looking for your match… The teams take about a minute the first time."));
              findLiveMatch()
                .then((live) => {
                  setLive(live);
                  setTeams({ allies: live.allies, enemies: live.enemies, banned: [] });
                  setLane(live.lane);
                  setLiveNote(t("Match {id} loaded: both teams.", { id: live.match_id }));
                })
                .catch((e) => setLiveNote(String(e instanceof Error ? e.message : e)));
            }}
          >
            {t("Load my live match")}
          </button>
        )}
      </div>

      <div className="lobby-board">
        {slots("allies")}
        <div className="lobby-chance">
          <small>{t("Draft as it stands")}</small>
          <b>{report?.team_rate != null ? percent(fmt(report.team_rate, 1)) : "–"}</b>
          <div className="draft-meter">
            <div style={{ width: `${report?.team_rate ?? 50}%` }} />
          </div>
        </div>
        {slots("enemies")}
      </div>

      <div className="lobby-picker">
        <div className="lobby-picker-head">
          <div className="segmented">
            {SIDES.map(([s, label]) => (
              <button key={s} className={side === s ? "on " + s : s} onClick={() => setSide(s)}>
                {t(label)}
                {s === "banned" && teams.banned.length > 0 && ` · ${teams.banned.length}`}
              </button>
            ))}
          </div>
          {teams.banned.length > 0 && (
            <div className="lobby-bans">
              {teams.banned.map((id) => {
                const h = byId.get(id);
                return h ? <img key={id} src={h.icon} alt="" title={`${h.name} · ${t("Remove")}`} onClick={() => remove("banned", id)} /> : null;
              })}
            </div>
          )}
          <input className="draft-search" placeholder={t("Find a hero…")} value={query} onChange={(e) => setQuery(e.target.value)} />
        </div>
        <div className="lobby-heroes">
          {grid.map((h) => (
            <button key={h.id} className={"lobby-hero" + (placed.has(h.id) ? " used" : "")} disabled={placed.has(h.id)} onClick={() => add(h.id)} title={h.name}>
              <img src={h.icon} alt="" loading="lazy" />
            </button>
          ))}
        </div>
      </div>

      {live && <LobbyScout live={live} heroes={heroes} />}
      <ErrorNote error={error} onRetry={() => setAttempt((a) => a + 1)} />
      {report && (
        <>
          {report.notes.map((n) => (
            <div key={n} className="passive">
              {n}
            </div>
          ))}
          <div className="lobby-cols">
            <div className="group">
              <h3>
                {t("Best picks")}
                {account.trim() && (
                  <label className="check">
                    <input type="checkbox" checked={onlyMine} onChange={(e) => setOnlyMine(e.target.checked)} />
                    {t("Only heroes I play ({n}+ matches)", { n: MY_HERO_MATCHES })}
                  </label>
                )}
              </h3>
              {shown.length === 0 && <p className="muted">{t("No hero fits.")}</p>}
              {shown.length > 0 && !full && (
                <p className="muted">
                  {side === "allies"
                    ? t("Click a hero to add it to your team.")
                    : side === "enemies"
                      ? t("Click a hero to add it to the enemy team.")
                      : t("Click a hero to ban it.")}
                </p>
              )}
              {shown.map((p, i) => (
                <PickRow key={p.hero_id} pick={p} rank={i + 1} used={placed.has(p.hero_id)} onAdd={full ? undefined : () => add(p.hero_id)} onPlan={() => plan(p)} />
              ))}
            </div>
            <div className="group">
              <h3>{t("Fit with the heroes you've added")}</h3>
              {report.fits.length === 0 ? (
                <p className="muted">{t("Add heroes to either team, and this table shows how every other hero does next to your allies and against the enemies.")}</p>
              ) : (
                <>
                  <p className="muted">
                    {t("Each column is a hero you've added. For an ally it's the win rate of the two together, for an enemy it's the row hero's win rate against it. Green and red are what the heroes' own win rates don't explain. Click a hero to add it.")}
                  </p>
                  <FitTable fits={report.fits} byId={byId} placed={placed} onAdd={add} />
                </>
              )}
            </div>
          </div>

          <div className="lobby-cols">
            {report.threats.length > 0 && (
              <div className="group">
                <h3>{t("Enemy picks, the most dangerous first")}</h3>
                {report.threats.map((threat) => (
                  <div key={threat.hero_id} className="draft-threat">
                    <img src={threat.icon} alt="" />
                    <strong>{threat.name}</strong>
                    <b className={threat.edge > 0 ? "bad" : "good"}>{t("{n} pts", { n: signed(threat.edge, 2) })}</b>
                    <Reasons reasons={threat.reasons} enemy />
                  </div>
                ))}
              </div>
            )}
            {report.bans.length > 0 && (
              <div className="group">
                <h3>{t("Bans")}</h3>
                {report.bans.map((b) => (
                  <div key={b.hero_id} className="draft-threat">
                    <img src={b.icon} alt="" />
                    <strong>{b.name}</strong>
                    <b className="bad">{t("{n} pts", { n: signed(b.edge, 2) })}</b>
                    <span className="muted">{t("{n}% of bans", { n: fmt(b.ban_share, 1) })}</span>
                    <Reasons reasons={b.reasons} enemy />
                  </div>
                ))}
              </div>
            )}
          </div>

          <p className="muted lobby-note">
            {t("Win rates come from the last 30 days of matches in the ranks you chose. If your account is set, your own record comes from your last 90 days. A pick counts its own win rate and its matchup against every enemy, plus its lane results against the ones in your lane. The weights were fitted on 8,700 Ascendant+ matches: drafts given 45% won 45%, and drafts given 55% won 56%. Pairs of allies didn't predict wins, so picks leave them out and the fit table shows them on their own. A draft moves a match by a few points at most.")}
          </p>
        </>
      )}
    </div>
  );
}
