import { useEffect, useState } from "react";
import { Hero, HeroNote, LiveMatch, MatchPreset } from "../api";
import { t } from "../i18n";
import { CONDEBUG_HELP } from "../live";
import { useLive } from "../liveMatch";
import { SETTINGS, useSetting } from "../settings";
import BrawlGuide from "./BrawlGuide";
import ErrorNote from "./ErrorNote";
import { LaneEnemies } from "./LaneNote";
import LobbyScout from "./LobbyScout";
import { clock } from "./MatchCharts";

const PARTIAL = "Not everyone was in yet. Trying again shortly.";

/** Minutes and seconds since a time, ticking. */
function useElapsed(since: number): string {
  const [now, setNow] = useState(Date.now());
  useEffect(() => {
    const timer = window.setInterval(() => setNow(Date.now()), 1000);
    return () => window.clearInterval(timer);
  }, []);
  const s = Math.max(0, Math.floor((now - since) / 1000));
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
}

/** What the player's own last matches on the hero say as this one starts: how they went, the lesson that keeps coming
 *  back and when their items usually come. */
function OwnNote({ note, hero }: { note: HeroNote; hero: Hero }) {
  const l = note.lesson;
  return (
    <div className="group live-own">
      <h3>{t("Your last {n} {hero} matches", { n: note.matches, hero: hero.name })}</h3>
      <div className="live-own-body">
        <img src={hero.icon} alt="" />
        <div>
          <span className="muted">{t("You won {w} of {n}.", { w: note.wins, n: note.matches })}</span>
          {l ? (
            <>
              <strong>{l.title}</strong>
              <span>{t("This cost you points in {n} of those {m} matches. Keep an eye on it this time.", { n: l.count, m: l.of })}</span>
              {l.seen[0] && <small className="muted">{t("Last time: {detail}", { detail: l.seen[0].detail })}</small>}
            </>
          ) : (
            note.matches >= 2 && <span>{t("No mistake kept coming back in them. Play your game.")}</span>
          )}
        </div>
        {note.items.length > 0 && (
          <div>
            <small className="muted">{t("When your items usually come")}</small>
            <ul>
              {note.items.map((i) => (
                <li key={i.item} title={t("Top players buy it around {time}", { time: clock(i.top_s) })}>
                  <img src={i.icon} alt="" />
                  <span>{i.name}</span>
                  <b>{clock(i.mine_s)}</b>
                </li>
              ))}
            </ul>
          </div>
        )}
      </div>
    </div>
  );
}

/** Both teams of a Street Brawl match, the player's first. */
function BrawlTeams({ live, byId }: { live: LiveMatch; byId: Map<number, Hero> }) {
  return (
    <div className="group brawl-teams">
      {[true, false].map((ally) => (
        <div key={String(ally)}>
          <h3>{ally ? t("Your team") : t("Enemy team")}</h3>
          {live.players
            .filter((p) => p.ally === ally)
            .map((p) => byId.get(p.hero))
            .filter((h): h is Hero => !!h)
            .map((h) => (
              <span key={h.id}>
                <img src={h.icon} alt="" />
                {h.name}
              </span>
            ))}
        </div>
      ))}
    </div>
  );
}

/** The match being played, followed on its own: both teams player by player, the note for the lane, the player's own
 *  note on their hero, and a way to plan the build for it; in Street Brawl what to pick. Read once, at the start of the
 *  match. */
export default function LiveView({ heroes, onPlan }: { heroes: Hero[]; onPlan: (preset: MatchPreset) => void }) {
  const live = useLive();
  const [, setTrack] = useSetting(SETTINGS.liveTrack);
  const elapsed = useElapsed(live.since);
  const byId = new Map(heroes.map((h) => [h.id, h]));
  const mine = live.live && byId.get(live.live.hero);
  const cls = (ids: number[]) => ids.map((id) => byId.get(id)?.class_name).filter((c): c is string => !!c);
  const plan = () => {
    const m = live.live;
    const me = m && byId.get(m.hero);
    if (!m || !me) return;
    onPlan({
      key: `live-${m.match_id}-${Date.now()}`,
      match_id: m.match_id,
      player_name: t("Live match"),
      hero: me.class_name,
      allies: cls(m.allies),
      enemies: cls(m.enemies),
      lane: cls(m.lane),
      net_worth: 0,
      won: false,
      bought: [],
    });
  };

  return (
    <div className="live-view">
      <div className="live-head group">
        <span className={"live-dot " + live.phase} />
        <div className="live-status">
          {live.phase === "off" && (
            <>
              <b>{t("Following your matches is turned off")}</b>
              <button onClick={() => setTrack("1")}>{t("Turn it on")}</button>
            </>
          )}
          {live.phase === "no-log" && (
            <>
              <b>{t("The game's console log was not found")}</b>
              <small className="muted">{CONDEBUG_HELP}</small>
            </>
          )}
          {live.phase === "waiting" && (
            <>
              <b>{t("Waiting for your match")}</b>
              <small className="muted">{t("When a match starts, its teams and players show up here on their own.")}</small>
            </>
          )}
          {live.phase === "loading" && (
            <>
              <b>{t("Match {id} started · {time}", { id: live.matchId ?? "", time: elapsed })}</b>
              <small className="muted">{t("Getting the teams from the match's broadcast… This takes about a minute the first time.")}</small>
            </>
          )}
          {live.phase === "ready" && (
            <>
              <b>
                {t("Match {id} · {time}", { id: live.matchId ?? "", time: elapsed })}
                {live.live?.brawl && " · Street Brawl"}
              </b>
              <small className="muted">{t("Read once at the start. It doesn't follow the match.")}</small>
            </>
          )}
          {live.phase === "ended" && (
            <>
              <b>{t("Match {id} ended", { id: live.matchId ?? "" })}</b>
              <small className="muted">{t("You'll find it in Match analysis once it's ready.")}</small>
            </>
          )}
        </div>
        {live.live && !live.live.brawl && live.phase !== "ended" && <button onClick={plan}>{t("Plan my build")}</button>}
        {live.phase === "loading" && live.error && (
          <button className="ghost" onClick={live.retry}>
            {t("Try again")}
          </button>
        )}
      </div>
      {live.phase === "loading" && <ErrorNote error={live.error} />}
      {live.phase === "ready" && live.error && (live.error === PARTIAL ? <p className="muted">{t(PARTIAL)}</p> : <ErrorNote error={live.error} />)}
      {live.lane && live.lane.length > 0 && (
        <div className="group live-lane">
          <h3>{t("Your lane")}</h3>
          <div className="live-lane-list">
            <LaneEnemies enemies={live.lane} />
          </div>
        </div>
      )}
      {live.note && mine && <OwnNote note={live.note} hero={mine} />}
      {live.live &&
        (live.live.brawl ? (
          <>
            <BrawlTeams live={live.live} byId={byId} />
            {mine && <BrawlGuide hero={mine} />}
          </>
        ) : (
          <LobbyScout live={live.live} heroes={heroes} />
        ))}
    </div>
  );
}
