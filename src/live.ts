import { t } from "./i18n";
import { api, LiveMatch } from "./api";
import { readSetting, SETTINGS } from "./settings";

/** The player's own account, from Settings. */
export function savedAccount(): string {
  return readSetting(SETTINGS.account).trim();
}

export const CONDEBUG_HELP = t(
  "In Steam, right-click Deadlock, open Properties and add -condebug to the launch options. Then restart the game. That's how the app sees your match.",
);

/** Said where a screen is about 6v6 and the match being played isn't. */
export const NOT_IN_BRAWL = t("You're in a Street Brawl match, and this screen is for 6v6. The Live screen shows what to pick.");

/**
 * The 6v6 match being played, with both teams and the lane: the match number and the account come from the game's
 * console log (written with -condebug), the teams from the statistics service watching that match.
 */
export async function findLiveMatch(): Promise<LiveMatch> {
  const c = await api.consoleMatch();
  const account = c.account_id ? String(c.account_id) : savedAccount();
  if (c.found && c.match_id) {
    if (!account) throw new Error(t("The console log doesn't say which account you're on. Add your Steam account ID in Settings."));
    const live = await api.matchTeams(c.match_id, account);
    if (live.brawl) throw new Error(NOT_IN_BRAWL);
    return live;
  }
  throw new Error(c.found ? t("You're not in a match yet, going by the game's console log.") : `${t("The game's console log was not found ({path}).", { path: c.path })} ${CONDEBUG_HELP}`);
}
