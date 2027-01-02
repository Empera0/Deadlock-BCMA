//! Heroes and items by how they do at a rank range, and a player's own record on them.

use engine::brawl::Mode;
use engine::popular;

use crate::host::Host;
use crate::master::{ENOUGH_SCALING_MATCHES, LONG_MATCH_S, SHORT_MATCH_S};
use crate::service::{get, kept, matches_of, parse, steam_account, with_max, Analytics, Job, DAY_S, SERVICE};
use crate::{players, Backend};

/// The draft helper reads matchups from this many days: the window its weights were fitted with.
pub const DRAFT_DAYS: u64 = 30;
/// A player's own record on each hero comes from this many days of their matches, at any rank.
const OWN_RECORD_DAYS: u64 = 90;

/// Picks, bans and the draft's chance for the heroes picked so far, at a rank (lowest average badge).
#[allow(clippy::too_many_arguments)]
pub fn draft_picks(b: &Backend, allies: Vec<u64>, enemies: Vec<u64>, lane: Vec<u64>, banned: Vec<u64>, badge: u32, max_badge: Option<u32>, account_id: Option<String>) -> Result<engine::draft::DraftReport, String> {
    let data = b.data();
    let cache = Analytics::new(b.host(), &data);
    // A rank range: from `badge` up, and up to `max_badge` when one is given.
    let upto = move |query: &str| with_max(query, max_badge);
    cache.ahead(
        vec![
            ("hero-stats", upto(""), badge, DRAFT_DAYS),
            ("hero-counter-stats", upto("same_lane_filter=false"), badge, DRAFT_DAYS),
            ("hero-counter-stats", upto("same_lane_filter=true"), badge, DRAFT_DAYS),
            ("hero-ban-stats", upto(""), badge, DRAFT_DAYS),
            ("hero-synergy-stats", upto("same_lane_filter=false"), badge, DRAFT_DAYS),
        ],
    );
    let read = |endpoint: &str, query: &str| cache.over(endpoint, &upto(query), badge, DRAFT_DAYS);
    let mine = match account_id.filter(|text| !text.trim().is_empty()) {
        Some(text) => parse(&cache.over("hero-stats", &format!("account_id={}", steam_account(&text)?), 0, OWN_RECORD_DAYS)?)?,
        None => vec![],
    };
    let stats = engine::draft::DraftData {
        heroes: parse(&read("hero-stats", "")?)?,
        counters: engine::draft::parse_counters(&read("hero-counter-stats", "same_lane_filter=false")?)?,
        lane_counters: engine::draft::parse_counters(&read("hero-counter-stats", "same_lane_filter=true")?)?,
        synergies: engine::draft::parse_synergies(&read("hero-synergy-stats", "same_lane_filter=false")?)?,
        mine,
        bans: engine::draft::parse_bans(&read("hero-ban-stats", "")?)?,
    };
    let input = engine::draft::DraftInput { allies, enemies, lane, banned };
    Ok(engine::draft::draft(&data, &stats, &input))
}

/// The ranks a mode's matches are read at: those asked for, or all of them in Street Brawl, which isn't ranked.
fn ranks(mode: Mode, badge: u32, max_badge: Option<u32>) -> (u32, Option<u32>) {
    match mode {
        Mode::Normal => (badge, max_badge),
        Mode::StreetBrawl => (0, None),
    }
}

/// The heroes ranked in a mode at a rank range, from the same statistics as the draft (so neither asks the service
/// twice). Nobody is banned in Street Brawl.
pub fn hero_tiers(b: &Backend, mode: Mode, badge: u32, max_badge: Option<u32>) -> Result<Vec<engine::tiers::HeroTier>, String> {
    let data = b.data();
    let cache = Analytics::of(mode, b.host(), &data);
    let (badge, max_badge) = ranks(mode, badge, max_badge);
    let all = with_max("", max_badge);
    cache.ahead(tier_jobs(mode, &all, badge));
    let rows: Vec<engine::tiers::HeroRow> = parse(&cache.over("hero-stats", &all, badge, DRAFT_DAYS)?)?;
    Ok(engine::tiers::tiers(&data, mode, &rows, &bans(mode, &cache, &all, badge)?))
}

/// What the hero tiers ask for.
fn tier_jobs(mode: Mode, all: &str, badge: u32) -> Vec<Job> {
    let mut jobs = vec![("hero-stats", all.to_string(), badge, DRAFT_DAYS)];
    if mode == Mode::Normal {
        jobs.push(("hero-ban-stats", all.to_string(), badge, DRAFT_DAYS));
    }
    jobs
}

fn bans(mode: Mode, cache: &Analytics, all: &str, badge: u32) -> Result<Vec<(u64, u64)>, String> {
    match mode {
        Mode::Normal => engine::draft::parse_bans(&cache.over("hero-ban-stats", all, badge, DRAFT_DAYS)?),
        Mode::StreetBrawl => Ok(vec![]),
    }
}

#[derive(serde::Serialize)]
pub struct HeroPage {
    tier: Option<engine::tiers::HeroTier>,
    /// How the hero fares against each other hero, and beside it, the best first.
    against: Vec<engine::draft::Fit>,
    with: Vec<engine::draft::Fit>,
}

/// One hero in a mode at a rank range: its line of the tier list, its matchups and its partners. Read from the
/// draft's statistics, so it shares their cache.
pub fn hero_page(b: &Backend, mode: Mode, hero_id: u64, badge: u32, max_badge: Option<u32>) -> Result<HeroPage, String> {
    let data = b.data();
    let cache = Analytics::of(mode, b.host(), &data);
    let (badge, max_badge) = ranks(mode, badge, max_badge);
    let upto = |query: &str| with_max(query, max_badge);
    let mut jobs = tier_jobs(mode, &upto(""), badge);
    jobs.extend(["hero-counter-stats", "hero-synergy-stats"].map(|endpoint| (endpoint, upto("same_lane_filter=false"), badge, DRAFT_DAYS)));
    cache.ahead(jobs);
    let read = |endpoint: &str, query: &str| cache.over(endpoint, &upto(query), badge, DRAFT_DAYS);
    let hero_json = read("hero-stats", "")?;
    let rows: Vec<engine::tiers::HeroRow> = parse(&hero_json)?;
    let bans = bans(mode, &cache, &upto(""), badge)?;
    let stats = engine::draft::DraftData {
        heroes: parse(&hero_json)?,
        counters: engine::draft::parse_counters(&read("hero-counter-stats", "same_lane_filter=false")?)?,
        synergies: engine::draft::parse_synergies(&read("hero-synergy-stats", "same_lane_filter=false")?)?,
        ..Default::default()
    };
    let tier = engine::tiers::tiers(&data, mode, &rows, &bans).into_iter().find(|h| h.hero_id == hero_id);
    let (against, with) = engine::draft::matchups(&data, &stats, hero_id);
    Ok(HeroPage { tier, against, with })
}

/// What is bought against one hero in a mode at a rank range: the items that win more there than others of their price,
/// the best first. Everybody's purchases and the hero's own are those of the item tiers, so they share their cache.
pub fn hero_counters(b: &Backend, mode: Mode, hero_id: u64, badge: u32, max_badge: Option<u32>) -> Result<Vec<engine::tiers::CounterItem>, String> {
    let data = b.data();
    let cache = Analytics::of(mode, b.host(), &data);
    let (badge, max_badge) = ranks(mode, badge, max_badge);
    let queries = counter_queries(hero_id).map(|query| with_max(&query, max_badge));
    cache.ahead(queries.iter().map(|query| ("item-stats", query.clone(), badge, DRAFT_DAYS)).collect());
    counters_from(&data, &queries, |query| cache.over("item-stats", query, badge, DRAFT_DAYS))
}

/// The three sets of item statistics that tell what works against a hero: everybody's purchases, its own and those
/// made against it.
fn counter_queries(hero_id: u64) -> [String; 3] {
    [String::new(), format!("hero_id={hero_id}"), format!("enemy_hero_ids={hero_id}")]
}

fn counters_from(data: &engine::data::GameData, queries: &[String; 3], read: impl Fn(&str) -> Result<String, String>) -> Result<Vec<engine::tiers::CounterItem>, String> {
    let rows = |query: &String| parse::<Vec<popular::ItemStat>>(&read(query)?);
    Ok(engine::tiers::counter_items(data, &popular::lifts(data, &rows(&queries[0])?, &rows(&queries[1])?, &rows(&queries[2])?)))
}

/// The items ranked in a mode at a rank range, for every hero or for one.
pub fn item_tiers(b: &Backend, mode: Mode, badge: u32, max_badge: Option<u32>, hero_id: Option<u64>) -> Result<Vec<engine::tiers::ItemTier>, String> {
    let data = b.data();
    let cache = Analytics::of(mode, b.host(), &data);
    let (badge, max_badge) = ranks(mode, badge, max_badge);
    let items_query = with_max(&hero_id.map(|h| format!("hero_id={h}")).unwrap_or_default(), max_badge);
    cache.ahead(vec![("hero-stats", with_max("", max_badge), badge, DRAFT_DAYS), ("item-stats", items_query.clone(), badge, DRAFT_DAYS)]);
    let heroes: Vec<popular::HeroStat> = parse(&cache.over("hero-stats", &with_max("", max_badge), badge, DRAFT_DAYS)?)?;
    let players = match hero_id {
        Some(h) => heroes.iter().filter(|r| r.hero_id == h).map(|r| r.matches).sum(),
        None => heroes.iter().map(|r| r.matches).sum(),
    };
    let rows: Vec<popular::ItemStat> = parse(&cache.over("item-stats", &items_query, badge, DRAFT_DAYS)?)?;
    Ok(engine::tiers::item_tiers(&data, mode, &rows, players))
}

/// What buying each item does to the chance to win at a rank range, for every hero or for one: a purchase next to the
/// others its buyer could have made at that moment. The service works it out for 6v6 only.
pub fn item_worth(b: &Backend, badge: u32, max_badge: Option<u32>, hero_id: Option<u64>) -> Result<Vec<engine::tiers::ItemWorth>, String> {
    let data = b.data();
    if badge == 0 && max_badge.is_none() && hero_id.is_none() {
        return Ok(engine::tiers::everyones_worth(&data));
    }
    let cache = Analytics::new(b.host(), &data);
    let query = with_max(&hero_id.map(|h| format!("hero_ids={h}")).unwrap_or_default(), max_badge);
    let rows: Vec<engine::tiers::WorthRow> = parse(&cache.over("item-wpa-stats", &query, badge, DRAFT_DAYS)?)?;
    Ok(engine::tiers::item_worth(&data, &rows))
}

/// What each item of a mode does in a match, for every hero or for one. It was measured beforehand, so nobody is asked.
pub fn item_effects(_: &Backend, mode: Mode, hero_id: Option<u64>) -> Result<engine::item_effects::EffectsReport, String> {
    Ok(engine::item_effects::effects(mode, hero_id))
}

/// What one item does on each hero that buys it, the most frequent buyers first.
pub fn item_heroes(_: &Backend, mode: Mode, item: String) -> Result<Vec<engine::item_effects::Effects>, String> {
    Ok(engine::item_effects::by_hero(mode, &item))
}

#[derive(serde::Serialize)]
pub struct BrawlGuide {
    /// The items by how they do on the hero, the best of each cost first.
    items: Vec<engine::tiers::ItemTier>,
    /// Where its ability points win the most; `None` when that isn't known.
    points: Option<engine::brawl::Points>,
}

/// What to take on a hero in Street Brawl: the items to pick out of those offered, and where the ability points go
/// before each round.
pub fn brawl_guide(b: &Backend, hero_id: u64) -> Result<BrawlGuide, String> {
    let data = b.data();
    let cache = Analytics::of(Mode::StreetBrawl, b.host(), &data);
    // An order seen in fewer matches says nothing, and there are thousands of them.
    let orders = format!("hero_id={hero_id}&min_matches=50");
    cache.ahead(vec![
        ("ability-order-stats", orders.clone(), 0, DRAFT_DAYS),
        ("hero-stats", String::new(), 0, DRAFT_DAYS),
        ("item-stats", format!("hero_id={hero_id}"), 0, DRAFT_DAYS),
    ]);
    let points = cache.over("ability-order-stats", &orders, 0, DRAFT_DAYS).and_then(|json| engine::brawl::points(&data, hero_id, &json));
    Ok(BrawlGuide { items: item_tiers(b, Mode::StreetBrawl, 0, None, Some(hero_id))?, points: points.unwrap_or_default() })
}

/// The days compared around a patch: up to this many before it and after it.
const META_DAYS: u64 = 14;
/// The patch list is read again after this long.
const PATCHES_KEEP_S: u64 = DAY_S;
/// An answer about days that are over never changes; one about days still running is read again after this long.
const META_OPEN_KEEP_S: u64 = 6 * 3600;

#[derive(serde::Serialize)]
pub struct MetaReport {
    patches: Vec<engine::meta::PatchDay>,
    /// The patch compared, and the days each window covers.
    patch: engine::meta::PatchDay,
    days_before: u64,
    days_after: u64,
    shift: engine::meta::MetaShift,
}

/// An analytics endpoint between two times, for a mode at a rank range, kept.
fn between(host: &dyn Host, endpoint: &str, mode: Mode, badge: u32, max_badge: Option<u32>, from: u64, to: u64) -> Result<String, String> {
    let query = with_max(&format!("min_unix_timestamp={from}&max_unix_timestamp={to}&{}", matches_of(mode, badge).1), max_badge);
    let key: String = format!("{endpoint}-{query}").chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
    let keep = if to < host.now() { u64::MAX } else { META_OPEN_KEEP_S };
    kept(host, &format!("meta/{key}.json"), keep, || get(host, &format!("{SERVICE}/analytics/{endpoint}?{query}"), "The statistics service has no data for these days."))
}

/// Every hero's and item's win and pick rate before a patch beside after it, in a mode at a rank range. `patch` picks
/// the patch by its day; the newest is taken otherwise. Five requests the first time; days that are over are kept.
pub fn meta_shift(b: &Backend, mode: Mode, patch: Option<u64>, badge: u32, max_badge: Option<u32>) -> Result<MetaReport, String> {
    let (host, data) = (b.host(), b.data());
    let (badge, max_badge) = ranks(mode, badge, max_badge);
    let now = host.now();
    let patches = engine::meta::patch_days(&kept(host, "meta/patches.json", PATCHES_KEEP_S, || get(host, &format!("{SERVICE}/patches"), "No patch notes found."))?);
    // The newest patch with at least a day after it, unless one is asked for.
    let chosen = match patch {
        Some(day) => patches.iter().find(|p| p.day == day).cloned(),
        None => patches.iter().find(|p| p.day + 2 * DAY_S <= now).cloned(),
    }
    .ok_or("No patch found to compare.")?;
    // The patch day itself is left out: the patch came out some time in it. The window before stops at the
    // patch before, so it holds one version of the game.
    let previous = patches.iter().find(|p| p.day < chosen.day).map(|p| p.day + DAY_S).unwrap_or(0);
    let before_from = chosen.day.saturating_sub(META_DAYS * DAY_S).max(previous);
    let next = patches.iter().filter(|p| p.day > chosen.day).map(|p| p.day).min().unwrap_or(u64::MAX);
    let after_from = chosen.day + DAY_S;
    let after_to = (after_from + META_DAYS * DAY_S).min(next).min(now);
    if after_to <= after_from {
        return Err("The patch is too new. There isn't a full day of matches after it yet.".into());
    }
    // All four are asked for before any is looked at.
    let [heroes, items] = ["hero-stats", "item-stats"].map(|endpoint| {
        [(before_from, chosen.day), (after_from, after_to)].map(|(from, to)| between(host, endpoint, mode, badge, max_badge, from, to))
    });
    let [heroes_before, heroes_after] = heroes.map(|json| parse::<Vec<engine::tiers::HeroRow>>(&json?));
    let [items_before, items_after] = items.map(|json| parse::<Vec<popular::ItemStat>>(&json?));
    Ok(MetaReport {
        days_before: (chosen.day - before_from) / DAY_S,
        days_after: (after_to - after_from).div_ceil(DAY_S),
        shift: engine::meta::shift(&data, mode, &heroes_before?, &heroes_after?, &items_before?, &items_after?),
        patches,
        patch: chosen,
    })
}

#[derive(serde::Serialize)]
pub struct MyHeroes {
    /// The player's rank badge (0 when unranked), and the ranks the averages come from.
    badge: u32,
    min_badge: u32,
    max_badge: Option<u32>,
    heroes: Vec<engine::tiers::Mastery>,
}

/// The player's own rank, the ranks the averages come from (the rank's own tier when the player has a rank, the
/// ranks given otherwise, every match in Street Brawl), the player's statistics on each hero and the average player's
/// at those ranks.
type MasteryRows = (u32, u32, Option<u32>, Vec<engine::tiers::MyHeroRow>, Vec<engine::tiers::HeroRow>);
fn mastery_rows(b: &Backend, mode: Mode, cache: &Analytics, id: u64, badge: u32, max_badge: Option<u32>) -> Result<MasteryRows, String> {
    let own = if mode == Mode::Normal { players::badge(b.host(), id) } else { 0 };
    let (min, max) = if own >= 10 { (own / 10 * 10 + 1, Some(own / 10 * 10 + 6)) } else { ranks(mode, badge, max_badge) };
    let mine: Vec<engine::tiers::MyHeroRow> = parse(&players::record(b.host(), mode, id)?)?;
    let average: Vec<engine::tiers::HeroRow> = parse(&cache.over("hero-stats", &with_max("", max), min, DRAFT_DAYS)?)?;
    Ok((own, min, max, mine, average))
}

/// The player's heroes in a mode beside the average player of their rank: the rank's own tier when the player has a
/// rank, the ranks given otherwise.
pub fn my_heroes(b: &Backend, mode: Mode, account_id: String, badge: u32, max_badge: Option<u32>) -> Result<MyHeroes, String> {
    let id = steam_account(&account_id)?;
    let data = b.data();
    let cache = Analytics::of(mode, b.host(), &data);
    let (own, min, max, mine, average) = mastery_rows(b, mode, &cache, id, badge, max_badge)?;
    Ok(MyHeroes { badge: own, min_badge: min, max_badge: max, heroes: engine::tiers::mastery(&data, &mine, &average) })
}

#[derive(serde::Serialize)]
pub struct FitsReport {
    badge: u32,
    min_badge: u32,
    max_badge: Option<u32>,
    fits: engine::progress::HeroFits,
    heroes: Vec<engine::tiers::Mastery>,
}

/// The heroes the player plays better and worse than the average player of their rank, why, and heroes worth a
/// try that play like the best ones.
pub fn hero_fits(b: &Backend, account_id: String, badge: u32, max_badge: Option<u32>) -> Result<FitsReport, String> {
    let id = steam_account(&account_id)?;
    let data = b.data();
    let cache = Analytics::new(b.host(), &data);
    let (own, min, max, mine, average) = mastery_rows(b, Mode::Normal, &cache, id, badge, max_badge)?;
    let heroes = engine::tiers::mastery(&data, &mine, &average);
    Ok(FitsReport { badge: own, min_badge: min, max_badge: max, fits: engine::progress::fits(&data, &heroes, &average), heroes })
}

/// The note for the player's lane at the start of a match: how the player's hero does against each lane enemy, when
/// that enemy is strong, and what is bought against it. Read at the draft's ranks, from cached statistics.
pub fn lane_note(b: &Backend, hero_id: u64, lane: Vec<u64>, badge: u32, max_badge: Option<u32>) -> Result<Vec<engine::tiers::LaneEnemy>, String> {
    let data = b.data();
    let cache = Analytics::new(b.host(), &data);
    let upto = |query: &str| with_max(query, max_badge);
    let mut jobs = vec![
        ("hero-stats", upto(""), badge, DRAFT_DAYS),
        ("hero-counter-stats", upto("same_lane_filter=false"), badge, DRAFT_DAYS),
        ("hero-counter-stats", upto("same_lane_filter=true"), badge, DRAFT_DAYS),
        ("hero-stats", upto(&format!("min_duration_s={LONG_MATCH_S}")), badge, DRAFT_DAYS),
        ("hero-stats", upto(&format!("max_duration_s={SHORT_MATCH_S}")), badge, DRAFT_DAYS),
    ];
    for query in lane.iter().flat_map(|id| counter_queries(*id)) {
        jobs.push(("item-stats", upto(&query), badge, DRAFT_DAYS));
    }
    cache.ahead(jobs);
    let read = |endpoint: &str, query: &str| cache.over(endpoint, &upto(query), badge, DRAFT_DAYS);
    let stats = engine::draft::DraftData {
        heroes: parse(&read("hero-stats", "")?)?,
        counters: engine::draft::parse_counters(&read("hero-counter-stats", "same_lane_filter=false")?)?,
        lane_counters: engine::draft::parse_counters(&read("hero-counter-stats", "same_lane_filter=true")?)?,
        ..Default::default()
    };
    let long: Vec<popular::HeroStat> = parse(&read("hero-stats", &format!("min_duration_s={LONG_MATCH_S}"))?)?;
    let short: Vec<popular::HeroStat> = parse(&read("hero-stats", &format!("max_duration_s={SHORT_MATCH_S}"))?)?;
    let rate = |rows: &[popular::HeroStat], id: u64| {
        rows.iter().find(|h| h.hero_id == id).filter(|h| h.matches >= ENOUGH_SCALING_MATCHES).map(|h| h.wins as f64 / h.matches as f64 * 100.0)
    };
    lane.iter()
        .filter_map(|id| data.heroes.iter().find(|h| h.id == *id))
        .map(|h| {
            let (overall, lane_fit) = engine::draft::matchup(&stats, hero_id, h.id);
            let counters = counters_from(&data, &counter_queries(h.id), |query| read("item-stats", query))?;
            Ok(engine::tiers::LaneEnemy {
                hero_id: h.id,
                name: h.name.clone(),
                icon: h.icon.clone(),
                lane: lane_fit,
                overall,
                late: rate(&long, h.id).zip(rate(&short, h.id)).map(|(l, s)| l - s),
                counters: engine::tiers::by_stage(&counters),
            })
        })
        .collect()
}

/// The heroes the player plays: the most played of those played in the last 60 days, by class name.
pub fn played_heroes(b: &Backend, account_id: String) -> Result<Vec<String>, String> {
    const RECENT_S: u64 = 60 * DAY_S;
    const AT_LEAST: u64 = 3;
    const MOST: usize = 8;
    let id = steam_account(&account_id)?;
    let data = b.data();
    let rows: Vec<serde_json::Value> = parse(&players::record(b.host(), Mode::Normal, id)?)?;
    let now = b.host().now();
    let num = |r: &serde_json::Value, k: &str| r.get(k).and_then(serde_json::Value::as_u64).unwrap_or(0);
    let mut played: Vec<&serde_json::Value> =
        rows.iter().filter(|r| num(r, "matches_played") >= AT_LEAST && now.saturating_sub(num(r, "last_played")) <= RECENT_S).collect();
    played.sort_by_key(|r| std::cmp::Reverse(num(r, "matches_played")));
    Ok(played.iter().take(MOST).filter_map(|r| data.heroes.iter().find(|h| h.id == num(r, "hero_id")).map(|h| h.class_name.clone())).collect())
}
