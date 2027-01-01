//! The teams of the match being played, from the statistics service.

use std::io::BufRead;
use std::sync::Mutex;
use std::time::Duration;

use backend::service::{get, steam_account, SERVICE};
use backend::Backend;
use engine::brawl::Mode;
use engine::matches::{self, LiveMatch};
use tauri::{AppHandle, Manager};

use crate::in_background;

/// The teams read last, with the match and the account they were read for: the build, the draft and the lane note all
/// ask for them as a match starts.
static TEAMS: Mutex<Option<(u64, u64, LiveMatch)>> = Mutex::new(None);

/// Every player is in.
fn full(live: &LiveMatch) -> bool {
    live.players.len() >= if live.brawl { Mode::StreetBrawl } else { Mode::Normal }.players()
}

/// The broadcast doesn't name the mode: a match that still has the same eight players, four a side, when it is read
/// again is a Street Brawl one.
fn four_a_side(live: &LiveMatch, before: &LiveMatch) -> bool {
    let accounts = |m: &LiveMatch| {
        let mut ids: Vec<u64> = m.players.iter().map(|p| p.account_id).collect();
        ids.sort_unstable();
        ids
    };
    live.players.len() == Mode::StreetBrawl.players() && live.players.iter().filter(|p| p.ally).count() == 4 && accounts(live) == accounts(before)
}

/// Every player of a match being played, with team, hero and lane, from the statistics service's live query: it
/// spectates the match and reads its broadcast, which takes about a minute the first time.
#[tauri::command]
pub async fn match_teams(app: AppHandle, match_id: u64, account_id: String) -> Result<LiveMatch, String> {
    let account = steam_account(&account_id)?;
    let before = TEAMS.lock().unwrap().as_ref().filter(|(m, a, _)| *m == match_id && *a == account).map(|(_, _, live)| live.clone());
    // Teams read before every player was in are asked for again.
    if let Some(live) = before.as_ref().filter(|live| full(live)) {
        return Ok(live.clone());
    }
    let mut live = in_background(move || {
        // Valve's list of matches open to spectators has the teams at once, without anyone watching the match; it
        // only holds the matches the game's Watch tab lists, so the broadcast is read for the others.
        let active = get(app.state::<Backend>().host(), &format!("{SERVICE}/matches/active?account_id={account}"), "No live match found.");
        active.and_then(|json| matches::parse_active(&json, match_id, account)).or_else(|_| watch(match_id, account))
    })
    .await??;
    live.brawl |= before.is_some_and(|before| four_a_side(&live, &before));
    *TEAMS.lock().unwrap() = Some((match_id, account, live.clone()));
    Ok(live)
}

/// The teams as the match's broadcast has them.
fn watch(match_id: u64, account: u64) -> Result<LiveMatch, String> {
    const QUERY: &str = r#"SELECT "m_steamID", "m_iTeamNum", "m_PlayerDataGlobal__m_nHeroID" AS hero, "m_nAssignedLane" AS lane FROM CCitadelPlayerController WHERE "m_PlayerDataGlobal__m_nHeroID" > 0 LIMIT 24"#;
    let resp = match ureq::get(&format!("{SERVICE}/matches/demo/live/query"))
        .query("match_id", &match_id.to_string())
        .query("query", QUERY)
        .timeout(Duration::from_secs(180))
        .call()
    {
        Ok(resp) => resp,
        Err(ureq::Error::Status(429, _)) => return Err("The spectating service is busy (it takes a few matches an hour). Trying again shortly.".to_string()),
        Err(ureq::Error::Status(code, r)) => return Err(format!("The spectating service couldn't watch the match ({code}): {}", r.into_string().unwrap_or_default())),
        Err(e) => return Err(format!("Download failed: {e}")),
    };
    // Server-sent events: read until every player is in or the stream ends.
    let mut text = String::new();
    let mut players = 0;
    for line in std::io::BufReader::new(resp.into_reader()).lines() {
        let Ok(line) = line else { break };
        if line.contains("m_steamID") {
            players += 1;
        }
        let end = line.starts_with("event: end");
        text.push_str(&line);
        text.push('\n');
        if end || players >= Mode::Normal.players() {
            break;
        }
    }
    matches::parse_live_query(&text, match_id, account).map_err(|e| {
        // Valve's relay sometimes never broadcasts a match: say so plainly rather than pass on the relay's words.
        if e.to_lowercase().contains("broadcast") {
            format!("Match {match_id} was found, but Valve isn't broadcasting it, so its teams can't be read. Try again in a few minutes, or enter the teams by hand.")
        } else {
            e
        }
    })
}
