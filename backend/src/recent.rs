//! A player's matches taken together: their history, and the last ones read closely.

use engine::{matches, popular};

use crate::host::{match_path, Host};
use crate::matches::{REFERENCE_BADGE, REFERENCE_DAYS, REFERENCE_KEEP_S};
use crate::service::{days_ago, get, kept, matches_once, parse, steam_account, with_max, Analytics, Range, ASCENDANT, SERVICE, TIER_NAMES};
use crate::{players, Backend};

pub fn match_history(b: &Backend, account_id: String) -> Result<Vec<matches::HistoryEntry>, String> {
    let id = steam_account(&account_id)?;
    matches::parse_history(&b.data(), &players::history(b.host(), id, true)?, 40)
}

/// How the player does over a sitting: win rate by the match's place in the session, after wins and losses in a
/// row, and by the time of day. One request for the match history.
pub fn session_report(b: &Backend, account_id: String, utc_offset_s: i64) -> Result<engine::sessions::SessionReport, String> {
    let id = steam_account(&account_id)?;
    engine::sessions::sessions(&players::history(b.host(), id, false)?, utc_offset_s, b.host().now())
}

/// How the player's numbers on each hero moved from match to match. One request for the match history.
pub fn growth(b: &Backend, account_id: String) -> Result<engine::progress::Growth, String> {
    let id = steam_account(&account_id)?;
    engine::progress::growth(&b.data(), &players::history(b.host(), id, false)?, b.host().now())
}

/// The most of a player's last matches read together.
const RECENT_MAX: usize = 20;
/// Top-rank matches whose every player's time, minute by minute, is the timeline's reference.
const TOP_MINUTE_MATCHES: usize = 5;

/// Time minute by minute of every player of a few recent matches at the ranks given (the top of the ladder
/// without), read once a week.
fn top_minutes(host: &dyn Host, ranks: Option<Range>) -> Option<engine::recent::TopMinutes> {
    let file = ranks.map(|(min, _)| format!("top-minutes-{min}-v1.json")).unwrap_or_else(|| "top-minutes-v1.json".into());
    let (min, max) = ranks.unwrap_or((REFERENCE_BADGE, None));
    let ranks = with_max(&format!("min_average_badge={min}"), max);
    let text = kept(host, &format!("references/{file}"), REFERENCE_KEEP_S, || {
        let from = days_ago(host, REFERENCE_DAYS);
        let url = format!(
            "{SERVICE}/matches/metadata?{ranks}&min_unix_timestamp={from}&min_duration_s=1500&game_mode=normal&order_by=match_id&order_direction=desc&limit=10"
        );
        let bulk: Vec<serde_json::Value> = parse(&get(host, &url, "No recent matches at these ranks.")?)?;
        let ids: Vec<u64> = bulk.iter().filter_map(|m| m.get("match_id")?.as_u64()).take(TOP_MINUTE_MATCHES).collect();
        let read: Vec<_> = matches_once(host, &ids).iter().filter_map(|json| engine::review::minutes_of(json.as_ref()?).ok()).collect();
        let matches = read.len() as u32;
        let all: Vec<_> = read.into_iter().flatten().map(|m| m.1).collect();
        if all.is_empty() {
            return Err("No recent match at these ranks could be read.".into());
        }
        let (mut minutes, counts) = engine::recent::average_minutes(&all.iter().collect::<Vec<_>>());
        // Minutes past the end of most of the matches are a few players' only.
        let shown = counts.iter().take_while(|n| **n as usize * 2 >= all.len()).count();
        minutes.truncate(shown);
        serde_json::to_string(&engine::recent::TopMinutes { minutes, players: all.len() as u32, matches }).map_err(|e| e.to_string())
    })
    .ok()?;
    serde_json::from_str(&text).ok()
}

/// The ranks a player's matches are compared with: the player's own (`own`), the one above it (`above`) or a tier by
/// its number; `None` is the top of the ladder, also when the player's rank is not known.
fn compared_with(choice: &str, own: u32) -> Option<Range> {
    let tier = match choice {
        "own" if own >= 10 => own / 10,
        "above" if own >= 10 => own / 10 + 1,
        other => other.parse().ok()?,
    };
    (1..=TIER_NAMES.len() as u32).contains(&tier).then_some((tier * 10 + 1, Some(tier * 10 + 6)))
}

/// The player's part of the matches given, in their order, and how many could not be read.
fn read_matches(b: &Backend, id: u64, match_ids: &[u64]) -> (Vec<engine::recent::Read>, u32) {
    let data = b.data();
    // One at a time: the match service limits how fast it can be asked; matches seen before are kept.
    let reads: Vec<_> = match_ids.iter().filter_map(|m| engine::recent::read(&data, &b.host().match_json(*m).ok()?, id)).collect();
    let skipped = match_ids.len() - reads.len();
    (reads, skipped as u32)
}

/// Top players' (or the given ranks') purchases of each item by the minute, on a hero.
fn item_minutes(cache: &Analytics, hero_id: u64, ranks: Option<Range>) -> Option<Vec<popular::ItemStat>> {
    let rows = cache.ranked("item-stats", &format!("hero_id={hero_id}&bucket=game_time_min"), ranks.unwrap_or((ASCENDANT, None))).ok()?;
    serde_json::from_str(&rows).ok()
}

#[derive(serde::Serialize)]
pub struct RecentReview {
    #[serde(flatten)]
    report: engine::recent::RecentReport,
    /// The heroes whose matches can be read on their own.
    played: Vec<engine::recent::Played>,
    /// The player's rank badge (0 unknown), and the ranks compared with: none for the top of the ladder.
    badge: u32,
    against: Option<Range>,
}

/// A player's last matches read together, on one hero when given: the lessons that keep coming back, what their time
/// went to minute by minute beside other players', where they died and when their items came. `against` says whose:
/// the top players', or those of a rank near the player's (`compared_with`). Matches read before are kept.
pub fn recent_review(b: &Backend, account_id: String, count: usize, hero: Option<u64>, against: String) -> Result<RecentReview, String> {
    let id = steam_account(&account_id)?;
    let (host, data) = (b.host(), b.data());
    let history = players::history(host, id, false)?;
    let played = engine::recent::played(&data, &history)?;
    let badge = players::badge(host, id);
    let ranks = compared_with(&against, badge);
    let top = top_minutes(host, ranks);
    let (reads, skipped) = read_matches(b, id, &engine::recent::pick(&history, count.clamp(1, RECENT_MAX), hero)?);
    if reads.is_empty() {
        return Err("None of the recent matches could be read.".into());
    }
    let cache = Analytics::new(host, &data);
    let stats: Vec<(u64, Vec<popular::ItemStat>)> =
        engine::recent::timed_heroes(&reads).into_iter().filter_map(|hero_id| Some((hero_id, item_minutes(&cache, hero_id, ranks)?))).collect();
    Ok(RecentReview { report: engine::recent::report(&data, &reads, skipped, top.as_ref(), &stats), played, badge, against: ranks })
}

/// The matches on a hero its note is made from.
const NOTE_MATCHES: usize = 6;

/// What the player's own last matches on a hero say as the next one starts: how they went, what keeps going wrong
/// and when their items usually come. A match is downloaded once, so later notes on the hero ask for little.
pub fn hero_note(b: &Backend, account_id: String, hero_id: u64) -> Result<Option<engine::recent::HeroNote>, String> {
    let id = steam_account(&account_id)?;
    let data = b.data();
    let (reads, _) = read_matches(b, id, &engine::recent::pick(&players::history(b.host(), id, false)?, NOTE_MATCHES, Some(hero_id))?);
    if reads.is_empty() {
        return Ok(None);
    }
    let cache = Analytics::new(b.host(), &data);
    Ok(engine::recent::hero_note(&data, &reads, item_minutes(&cache, hero_id, None).unwrap_or_default()))
}

/// The matches looked at for how often a lesson comes back.
const HABIT_MATCHES: usize = 10;

#[derive(serde::Serialize)]
pub struct LessonHabits {
    of: u32,
    /// Each lesson with the matches it came up in.
    lessons: Vec<(String, u32)>,
}

/// How often each lesson came up in the player's matches apart from the one just played, from those already kept:
/// nothing is downloaded for it but the match history.
pub fn lesson_habits(b: &Backend, account_id: String, except: u64) -> Result<LessonHabits, String> {
    let id = steam_account(&account_id)?;
    let picked = engine::recent::pick(&players::history(b.host(), id, false)?, HABIT_MATCHES + 1, None)?;
    let before = picked.into_iter().filter(|m| *m != except).take(HABIT_MATCHES);
    let (reads, _) = read_matches(b, id, &before.filter(|m| b.host().age(&match_path(*m)).is_some()).collect::<Vec<_>>());
    let lessons = engine::recent::recurring(&reads).into_iter().map(|l| (l.title, l.count)).collect();
    Ok(LessonHabits { of: reads.len() as u32, lessons })
}

/// Why a player keeps dying: the deaths of their last matches put together, on one hero when given.
pub fn death_trend(b: &Backend, account_id: String, count: usize, hero: Option<u64>) -> Result<engine::deaths::DeathTrend, String> {
    let id = steam_account(&account_id)?;
    let (host, data) = (b.host(), b.data());
    let picked = engine::recent::pick(&players::history(host, id, false)?, count.clamp(1, RECENT_MAX), hero)?;
    // One at a time: the match service limits how fast it can be asked; matches seen before are kept.
    let analyses: Vec<_> = picked
        .into_iter()
        .filter_map(|match_id| {
            let json = host.match_json(match_id).ok()?;
            Some((match_id, engine::deaths::analyze(&data, &json, engine::deaths::slot_of(&json, id)?).ok()?))
        })
        .collect();
    if analyses.is_empty() {
        return Err("None of the recent matches could be read.".into());
    }
    Ok(engine::deaths::trend(&analyses))
}
