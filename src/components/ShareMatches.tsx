import { useEffect, useState } from "react";
import { api } from "../api";
import { savedAccount } from "../live";
import { SETTINGS, useSetting } from "../settings";
import { t } from "../i18n";

const STATE_KEY = "shared-matches";
/** How often the console log is read for a match that ended, ms. */
const EVERY_MS = 60_000;
/** A match whose replay is not out yet is asked about again after these waits, ms: Valve keeps the replay a while
 * after the match, or not at all. */
const RETRY_MS = [30 * 60_000, 3 * 60 * 60_000];
/** Matches remembered, the most recent kept. */
const KEEP = 200;

interface Entry {
  tries: number;
  last: number;
  metadata: boolean;
  replay: boolean;
}

function load(): Record<string, Entry> {
  try {
    return JSON.parse(localStorage.getItem(STATE_KEY) ?? "{}");
  } catch {
    return {};
  }
}

function save(state: Record<string, Entry>) {
  try {
    const kept = Object.entries(state)
      .sort((a, b) => b[1].last - a[1].last)
      .slice(0, KEEP);
    localStorage.setItem(STATE_KEY, JSON.stringify(Object.fromEntries(kept)));
  } catch {
    /* Storage unavailable: the matches are asked about again next time. */
  }
}

/** Whether a match is due: never shared, or shared without its replay and its next wait is over. */
function due(e: Entry | undefined, now: number): boolean {
  if (!e) return true;
  if (e.replay) return false;
  const wait = RETRY_MS[e.tries - 1];
  return wait !== undefined && now - e.last >= wait;
}

/**
 * Shares every match the player finishes with the statistics service (deadlock-api), read from the game's console
 * log: the service fetches its salts from Steam and keeps them, so the match and its replay can be studied. On by
 * default; the switch is remembered.
 */
export default function ShareMatches({ quiet = false }: { quiet?: boolean }) {
  const [setting, setSetting] = useSetting(SETTINGS.shareMatches);
  const on = setting !== "0";
  const setOn = (v: boolean) => setSetting(v ? "1" : "0");
  const [last, setLast] = useState<string>("");

  useEffect(() => {
    if (!on) return;
    let busy = false;
    // The matches in Steam's cache are offered once at start and again whenever a match has ended.
    let ended = -1;
    const tick = async () => {
      if (busy) return;
      busy = true;
      try {
        const c = await api.consoleMatch();
        const count = c.finished?.length ?? 0;
        if (count !== ended) {
          ended = count;
          api.shareCachedSalts().catch(() => {});
          // The player's recent matches the service does not have yet, from their match history.
          const account = c.account_id ? String(c.account_id) : savedAccount();
          if (account) {
            api
              .shareHistory(account)
              .then((r) => r.shared.length > 0 && setLast(t("Shared {n} of your matches the service didn't have", { n: r.shared.length })))
              .catch(() => {});
          }
        }
        if (!c.found) return;
        const state = load();
        const now = Date.now();
        for (const id of c.finished ?? []) {
          const key = String(id);
          if (!due(state[key], now)) continue;
          try {
            const s = await api.shareMatch(id);
            state[key] = { tries: (state[key]?.tries ?? 0) + 1, last: now, metadata: s.metadata, replay: s.replay };
            setLast(t(s.replay ? "Match {id} shared with its replay" : s.metadata ? "Match {id} shared. Its replay isn't out yet" : "Match {id} shared", { id }));
          } catch {
            // Not known to the service yet: asked again on the next round, as if never tried.
          }
        }
        save(state);
      } finally {
        busy = false;
      }
    };
    tick();
    const timer = window.setInterval(tick, EVERY_MS);
    return () => window.clearInterval(timer);
  }, [on]);

  // Running in the background only: the switch is in Settings.
  if (quiet) return null;
  return (
    <label
      className="share-matches"
      title={t(
        "When your match ends, the app picks up its number from the game's console log (-condebug) and tells deadlock-api about it. They keep the match and its replay so anyone can study it. Only the match number is sent.",
      )}
    >
      <input type="checkbox" checked={on} onChange={(e) => setOn(e.target.checked)} />
      <span>
        {t("Share my finished matches")}
        {on && last && <small>{last}</small>}
      </span>
    </label>
  );
}
