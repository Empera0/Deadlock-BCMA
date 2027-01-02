//! One match read closely: the whole of it, and one of its players.

use engine::brawl::Mode;
use engine::{matches, popular};

use crate::host::Host;
use crate::service::{days_ago, get, kept, matches_once, parse, steam_account, Analytics, ASCENDANT, DAY_S, SERVICE};
use crate::{players, Backend};

/// A match, turned into a report.
pub fn fetch_match(b: &Backend, match_id: u64) -> Result<matches::MatchReport, String> {
    let host = b.host();
    let mut report = matches::parse(&b.data(), &host.match_json(match_id)?)?;
    let ids = report.players.iter().map(|p| p.account_id.to_string()).collect::<Vec<_>>().join(",");
    // Read once per match.
    let of_players = |what: &str, file: &str| {
        kept(host, &format!("matches/{match_id}.{file}.json"), u64::MAX, || get(host, &format!("{SERVICE}/players/{what}?account_ids={ids}"), "No player data found."))
    };
    // Player names are a separate lookup; without them the report is still complete.
    if let Ok(names) = of_players("steam", "names") {
        matches::apply_names(&mut report, &names);
    }
    // Ranked matches record each player's rank; the others show the players' current ranks.
    if report.players.iter().any(|p| p.badge_from.is_empty() && p.account_id > 0) {
        if let Ok(ranks) = of_players("rank", "ranks") {
            matches::apply_ranks(&mut report, &ranks);
        }
    }
    Ok(report)
}

/// How long the top players' habits on a hero are kept before they are read again.
pub const REFERENCE_KEEP_S: u64 = 7 * DAY_S;
/// Top players' matches read for them, and the rank and days they come from.
const REFERENCE_MATCHES: usize = 3;
pub const REFERENCE_BADGE: u32 = 100;
pub const REFERENCE_DAYS: u64 = 14;

#[derive(serde::Serialize)]
pub struct MatchReview {
    habits: engine::review::Habits,
    lane: engine::review::LaneFlow,
}

/// Where a player spent the match, what their time went to and how the laning phase went minute by minute. Read
/// from the match alone: nothing is downloaded.
pub fn match_review(b: &Backend, match_id: u64, slot: u32) -> Result<MatchReview, String> {
    let data = b.data();
    let json = b.host().match_json(match_id)?;
    let report = matches::parse(&data, &json)?;
    Ok(MatchReview { habits: engine::review::habits(&json, slot)?, lane: engine::review::lane_flow(&report, &json, slot)? })
}

/// The same habits of top players on the hero a player played in a match, in the same lane when possible: a few
/// recent high-rank matches of the hero, read once a week.
pub fn top_habits(b: &Backend, match_id: u64, slot: u32) -> Result<engine::review::Habits, String> {
    let (host, data) = (b.host(), b.data());
    let json = host.match_json(match_id)?;
    let report = matches::parse(&data, &json)?;
    let player = report.players.iter().find(|p| p.slot == slot).ok_or("No such player in the match")?;
    let hero_id = data.hero(&player.hero).ok_or("Unknown hero")?.id;
    let lane = engine::review::assigned_lane(&json, slot);
    // v2: with where the souls came from.
    let text = kept(host, &format!("references/{hero_id}-{lane}-v2.json"), REFERENCE_KEEP_S, || {
        let from = days_ago(host, REFERENCE_DAYS);
        let url = format!(
            "{SERVICE}/matches/metadata?hero_ids={hero_id}&min_average_badge={REFERENCE_BADGE}&min_unix_timestamp={from}&min_duration_s=1500&game_mode=normal&include_player_info=true&order_by=match_id&order_direction=desc&limit=10"
        );
        let bulk = get(host, &url, "No recent top-rank matches of this hero.")?;
        let picked = engine::review::reference_matches(&bulk, hero_id, lane, REFERENCE_MATCHES);
        let ids: Vec<u64> = picked.iter().map(|(id, _)| *id).collect();
        let all: Vec<engine::review::Habits> =
            matches_once(host, &ids).iter().zip(&picked).filter_map(|(json, (_, slot))| engine::review::habits(json.as_ref()?, *slot).ok()).collect();
        if all.is_empty() {
            return Err("No recent top-rank matches of this hero could be read.".into());
        }
        serde_json::to_string(&engine::review::average(&all)).map_err(|e| e.to_string())
    })?;
    serde_json::from_str(&text).map_err(|e| e.to_string())
}

/// A player's match next to their own average on the hero.
pub fn hero_average(b: &Backend, match_id: u64, slot: u32) -> Result<Option<engine::review::VersusAverage>, String> {
    let data = b.data();
    let report = matches::parse(&data, &b.host().match_json(match_id)?)?;
    let player = report.players.iter().find(|p| p.slot == slot).ok_or("No such player in the match")?;
    if player.account_id == 0 {
        return Ok(None);
    }
    let hero_id = data.hero(&player.hero).ok_or("Unknown hero")?.id;
    Ok(engine::review::versus_average(&report, slot, hero_id, &players::record(b.host(), Mode::Normal, player.account_id)?))
}

/// When a player of a match bought each item, against when top players of the hero buy it, and the items most of
/// them buy that the player never did.
pub fn item_timing(b: &Backend, match_id: u64, slot: u32) -> Result<engine::timing::TimingReport, String> {
    let data = b.data();
    let cache = Analytics::new(b.host(), &data);
    let json = b.host().match_json(match_id)?;
    let report = matches::parse(&data, &json)?;
    let player = report.players.iter().find(|p| p.slot == slot).ok_or("No such player in the match")?;
    let hero = data.hero(&player.hero).ok_or("Unknown hero")?;
    let stats: Vec<popular::ItemStat> = parse(&cache.read("item-stats", &format!("hero_id={}&bucket=game_time_min", hero.id), ASCENDANT)?)?;
    let worth: Vec<(u32, u32)> = player.timeline.iter().map(|s| (s.time, s.net_worth)).collect();
    Ok(engine::timing::compare(&data, &stats, &player.purchases, report.duration_s, &worth))
}

/// What each item a player bought in a match gave back: its own damage, healing and prevented healing, and the
/// damage its resist reductions added for teammates. Read from the match alone.
pub fn item_payoff(b: &Backend, match_id: u64, slot: u32) -> Result<Vec<engine::payoff::ItemPayoff>, String> {
    let data = b.data();
    let json = b.host().match_json(match_id)?;
    let report = matches::parse(&data, &json)?;
    engine::payoff::payoff(&data, &report, &json, slot)
}

/// A player's ability upgrades in a match beside the order top players of the hero go with most.
pub fn match_order(b: &Backend, match_id: u64, slot: u32) -> Result<Option<engine::order::OrderCompare>, String> {
    let data = b.data();
    let cache = Analytics::new(b.host(), &data);
    let json = b.host().match_json(match_id)?;
    let report = matches::parse(&data, &json)?;
    let p = report.players.iter().find(|p| p.slot == slot).ok_or("No such player in the match")?;
    let hero_id = data.hero(&p.hero).map(|h| h.id).ok_or("Unknown hero")?;
    let popular = cache
        .read("ability-order-stats", &format!("hero_id={hero_id}"), ASCENDANT)
        .ok()
        .and_then(|json| engine::order::popular_orders(&data, hero_id, &json).ok())
        .unwrap_or_default();
    let steps: Vec<(usize, u8, u32)> = p.abilities.iter().map(|a| (a.index, a.tier, a.time)).collect();
    Ok(engine::order::compare_order(&data, &p.hero, &steps, &popular))
}

/// Why a player in a match died, death by death, and what would have helped.
pub fn death_analysis(b: &Backend, match_id: u64, slot: u32) -> Result<engine::deaths::DeathAnalysis, String> {
    let json = b.host().match_json(match_id)?;
    engine::deaths::analyze(&b.data(), &json, slot)
}

/// One player of a match studied from its replay: the last seconds before each death, and what each ability's
/// casts caught and held. The first look has the service read the replay, about a minute; the answers are kept.
pub fn replay_study(b: &Backend, match_id: u64, slot: u32) -> Result<engine::replay::ReplayStudy, String> {
    let host = b.host();
    let json = host.match_json(match_id)?;
    let asked = [("hits", engine::replay::QUERY_HITS), ("notes", engine::replay::QUERY_NOTES), ("kills", engine::replay::QUERY_KILLS)];
    let path = |name: &str| format!("replays/{match_id}-{name}.ndjson");
    let mut texts = asked.map(|(name, _)| host.read(&path(name)));
    let missing: Vec<usize> = (0..asked.len()).filter(|i| texts[*i].is_none()).collect();
    let answers = host.query_replay(match_id, &missing.iter().map(|i| asked[*i].1).collect::<Vec<_>>());
    for (i, answer) in missing.into_iter().zip(answers) {
        let text = engine::replay::decompress(&answer?)?;
        let _ = host.write(&path(asked[i].0), &text);
        texts[i] = Some(text);
    }
    let [hits, notes, kills] = texts.map(Option::unwrap_or_default);
    engine::replay::study(&b.data(), &json, slot, &hits, &notes, &kills)
}

/// What the statistics service holds of a finished match once it is shared: its salts, which let anyone read its
/// metadata and, when Valve kept one, its replay.
#[derive(serde::Serialize)]
pub struct Shared {
    match_id: u64,
    metadata: bool,
    replay: bool,
}

/// Shares a finished match with the statistics service: asking for its salts makes the service fetch them from
/// Steam and keep them, so the match and its replay can be read by anyone. The match's metadata is then downloaded
/// and kept, as the Match analysis screen would.
pub fn share_match(b: &Backend, match_id: u64) -> Result<Shared, String> {
    let host = b.host();
    let v: serde_json::Value = parse(&get(host, &format!("{SERVICE}/matches/{match_id}/salts"), "The match isn't known yet.")?)?;
    let has = |key: &str| v.get(key).and_then(serde_json::Value::as_u64).is_some();
    let shared = Shared { match_id, metadata: has("metadata_salt"), replay: has("replay_salt") };
    if shared.metadata {
        let _ = host.match_json(match_id);
    }
    Ok(shared)
}

/// Of some matches, those the statistics service has.
fn known(host: &dyn Host, matches: &[u64]) -> Result<Vec<u64>, String> {
    let list = matches.iter().map(u64::to_string).collect::<Vec<_>>().join(",");
    let url = format!("{SERVICE}/matches/metadata?match_ids={list}&include_info=true&limit={}", matches.len());
    // The service answers "not found" when it has none of them.
    let have = get(host, &url, "[]").or_else(|e| if e == "[]" { Ok("[]".into()) } else { Err(e) })?;
    let have: Vec<serde_json::Value> = serde_json::from_str(&have).unwrap_or_default();
    Ok(have.iter().filter_map(|m| m.get("match_id").and_then(serde_json::Value::as_u64)).collect())
}

/// Whether others can open a match they get a link to: the statistics service has it, or gets it from Steam now. A
/// match opened from this computer's own files may be unknown to it.
pub fn open_to_others(b: &Backend, match_id: u64) -> Result<bool, String> {
    Ok(known(b.host(), &[match_id])?.contains(&match_id) || share_match(b, match_id).is_ok_and(|s| s.metadata))
}

/// The player's recent matches looked at for ones the statistics service does not have, and how many of those are
/// shared in one go.
const HISTORY_LOOKED_AT: usize = 30;
const HISTORY_SHARED_AT_ONCE: usize = 10;
/// Matches known to be on the service, remembered so they are not asked about again.
const SHARED: &str = "shared-history.json";
const HISTORY_REMEMBERED: usize = 2000;

#[derive(serde::Serialize)]
pub struct HistoryShare {
    /// Recent matches looked at, and how many of them the service did not have.
    checked: usize,
    missing: usize,
    /// Matches the service now has, and the ones it could not get from Steam (yet).
    shared: Vec<u64>,
    failed: Vec<u64>,
}

/// Finds the player's recent matches the statistics service does not have and shares them: asking for a match's
/// salts makes the service get them from Steam, and reading its metadata makes it download the match from Valve.
/// The match is then kept here too. One request for the history, one to see which matches the service
/// has, and two per missing match.
pub fn share_history(b: &Backend, account_id: String) -> Result<HistoryShare, String> {
    let account = steam_account(&account_id)?;
    let host = b.host();
    let mut done: Vec<u64> = host.read(SHARED).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    let rows: Vec<serde_json::Value> = parse(&players::history(host, account, true)?)?;
    let recent: Vec<u64> = rows.iter().filter_map(|r| r.get("match_id").and_then(serde_json::Value::as_u64)).take(HISTORY_LOOKED_AT).collect();
    let unknown: Vec<u64> = recent.iter().copied().filter(|id| !done.contains(id)).collect();
    let mut out = HistoryShare { checked: recent.len(), missing: 0, shared: vec![], failed: vec![] };
    if unknown.is_empty() {
        return Ok(out);
    }
    let have = known(host, &unknown)?;
    done.extend(have.iter().copied());
    let missing: Vec<u64> = unknown.into_iter().filter(|id| !have.contains(id)).collect();
    out.missing = missing.len();
    for id in missing.into_iter().take(HISTORY_SHARED_AT_ONCE) {
        match share_match(b, id) {
            Ok(s) if s.metadata => {
                out.shared.push(id);
                done.push(id);
            }
            Ok(_) => out.failed.push(id),
            Err(e) => {
                out.failed.push(id);
                // Rate limited: the rest wait for the next round.
                if e.contains("rate limiting") {
                    break;
                }
            }
        }
    }
    done.sort_unstable();
    done.dedup();
    let keep = done.len().saturating_sub(HISTORY_REMEMBERED);
    let _ = host.write(SHARED, &serde_json::to_string(&done[keep..]).unwrap_or_default());
    Ok(out)
}

/// The players of a match: rank, record on their hero, most played heroes, streak and party, from three batch
/// requests to the statistics service.
pub fn scout_lobby(b: &Backend, players: Vec<matches::LivePlayer>) -> Result<Vec<engine::scout::Scout>, String> {
    let data = b.data();
    let ids = players.iter().map(|p| p.account_id.to_string()).collect::<Vec<_>>().join(",");
    let fetch = |path: &str| get(b.host(), &format!("{SERVICE}/players/{path}?account_ids={ids}"), "No player data found.");
    // Each part only adds to the report: without one, the players are still listed with the rest.
    let stats = fetch("hero-stats").unwrap_or_else(|_| "[]".into());
    let ranks = fetch("rank").unwrap_or_else(|_| "[]".into());
    let profiles = fetch("steam").unwrap_or_else(|_| "[]".into());
    Ok(engine::scout::scout(&data, &players, &stats, &ranks, &profiles))
}
