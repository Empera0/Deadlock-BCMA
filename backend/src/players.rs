//! What the statistics service says of one player, kept for a while: screens opened together read the same copy.

use engine::brawl::Mode;

use crate::host::Host;
use crate::service::{get, kept, SERVICE};

/// How long a match history, a rank (it changes only with ranked matches) and the record on each hero are kept.
const HISTORY_KEEP_S: u64 = 300;
const RANK_KEEP_S: u64 = 12 * 3600;
const RECORD_KEEP_S: u64 = 12 * 3600;

/// The player's match history: the copy kept a few minutes ago, or a fresh one; `fresh` always asks again.
pub fn history(host: &dyn Host, id: u64, fresh: bool) -> Result<String, String> {
    let keep = if fresh { 0 } else { HISTORY_KEEP_S };
    kept(host, &format!("players/{id}.history.json"), keep, || get(host, &format!("{SERVICE}/players/{id}/match-history"), "No match history found for this account."))
}

/// The player's rank badge, 0 when it is not known.
pub fn badge(host: &dyn Host, id: u64) -> u32 {
    let rank: serde_json::Value = kept(host, &format!("players/{id}.rank.json"), RANK_KEEP_S, || get(host, &format!("{SERVICE}/players/{id}/rank"), ""))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    rank.get("badge").and_then(serde_json::Value::as_u64).unwrap_or(0) as u32
}

/// The player's statistics on each hero they have played in a mode.
pub fn record(host: &dyn Host, mode: Mode, id: u64) -> Result<String, String> {
    let (file, filter) = match mode {
        Mode::Normal => ("hero-stats", ""),
        Mode::StreetBrawl => ("brawl-stats", "&game_mode=street_brawl"),
    };
    kept(host, &format!("players/{id}.{file}.json"), RECORD_KEEP_S, || {
        get(host, &format!("{SERVICE}/players/hero-stats?account_ids={id}{filter}"), "No matches found for this account.")
    })
}
