//! The builds read from what players buy: a hero's popular build, and a full build against an enemy team.

use engine::data::GameData;
use engine::{master, popular};

use crate::service::{parse, rank_name, with_max, Analytics, Range, ANALYTICS_DAYS, ASCENDANT, ETERNUS};
use crate::Backend;

/// A hero needs this many matches at a rank for its build, and an enemy this many for what is bought against it.
const ENOUGH_HERO_MATCHES: u64 = 400;
const ENOUGH_ITEM_MATCHES: u64 = 1_500;

/// A hero's popular build: what top players bought and kept over the last two weeks, and the rank it was read at.
/// The ranks a hero's build is read at, in turn: the next is tried when a hero has too few matches in one. At
/// the top of the ladder that is Eternus, then Ascendant and up; a range the player chose is read as it is.
fn popular_for(data: &GameData, cache: &Analytics, hero_id: u64, ladder: &[Range]) -> Result<(popular::PopularBuild, usize), String> {
    for (at, range) in ladder.iter().enumerate() {
        let heroes: Vec<popular::HeroStat> = parse(&cache.ranked("hero-stats", "", *range)?)?;
        let matches = heroes.iter().find(|h| h.hero_id == hero_id).map(|h| h.matches).unwrap_or(0);
        if matches < ENOUGH_HERO_MATCHES && at + 1 < ladder.len() {
            continue;
        }
        if matches == 0 {
            return Err("No recent matches of this hero in these ranks.".into());
        }
        let stats: Vec<popular::ItemStat> = parse(&cache.ranked("item-stats", &format!("hero_id={hero_id}"), *range)?)?;
        return popular::popular_build(data, hero_id, matches, &stats).map(|b| (b, at)).ok_or_else(|| "Unknown hero.".to_string());
    }
    Err("No recent matches of this hero in these ranks.".into())
}

/// The ranks builds are read at: the player's range, or the top of the ladder when none is set.
fn ladder(min_badge: Option<u32>, max_badge: Option<u32>) -> Vec<Range> {
    match min_badge {
        Some(min) => vec![(min, max_badge)],
        None => vec![(ETERNUS, None), (ASCENDANT, None)],
    }
}

#[derive(serde::Serialize)]
pub struct MasterReport {
    master: master::MasterBuild,
    /// What each enemy usually builds.
    builds: Vec<popular::PopularBuild>,
    plan: popular::CounterPlan,
    days: u64,
    /// The rank the enemy builds and what is bought against them were read at.
    rank: String,
}

#[derive(serde::Serialize)]
pub struct PopularReport {
    build: popular::PopularBuild,
    days: u64,
    rank: String,
}

pub fn popular_build(b: &Backend, hero_id: u64, min_badge: Option<u32>, max_badge: Option<u32>) -> Result<PopularReport, String> {
    let data = b.data();
    let cache = Analytics::new(b.host(), &data);
    let ladder = ladder(min_badge, max_badge);
    let (build, at) = popular_for(&data, &cache, hero_id, &ladder)?;
    Ok(PopularReport { build, days: ANALYTICS_DAYS, rank: rank_name(ladder[at]) })
}

/// Matches this long are long ones, and this short short ones, when telling which heroes grow strong late.
pub const LONG_MATCH_S: u32 = 35 * 60;
pub const SHORT_MATCH_S: u32 = 25 * 60;
/// A hero needs this many long and short matches for the comparison.
pub const ENOUGH_SCALING_MATCHES: u64 = 200;

/// A full build for the player's hero against an enemy team and alongside the player's own team.
#[allow(clippy::too_many_arguments)]
pub fn master_build(b: &Backend, my_hero: String, allies: Vec<u64>, enemies: Vec<u64>, lane: Vec<u64>, focus: String, damage: String, bought: Option<Vec<(String, u32)>>, min_badge: Option<u32>, max_badge: Option<u32>) -> Result<MasterReport, String> {
    let data = b.data();
    let cache = Analytics::new(b.host(), &data);
    let my_id = data.hero(&my_hero).map(|h| h.id).ok_or("Unknown hero")?;
    // The same hero cannot be on both teams.
    let enemies: Vec<u64> = enemies.into_iter().filter(|id| *id != my_id && !allies.contains(id)).collect();
    let allies: Vec<u64> = allies.into_iter().filter(|id| *id != my_id).collect();
    let ladder = ladder(min_badge, max_badge);
    // The widest ranks of the ladder, for the statistics spread too thin at the top alone.
    let wide = *ladder.last().unwrap();
    // Everything the build below may read, fetched at once; it then reads it from the cache. Every rank of the
    // ladder is fetched, as which one a hero is read at is only known from the answers.
    let job = |endpoint: &'static str, query: String, (min, max): Range| (endpoint, with_max(&query, max), min, ANALYTICS_DAYS);
    let mut jobs = vec![
        job("item-stats", format!("hero_id={my_id}&bucket=net_worth_by_1000"), wide),
        job("hero-stats", format!("min_duration_s={LONG_MATCH_S}"), wide),
        job("hero-stats", format!("max_duration_s={SHORT_MATCH_S}"), wide),
    ];
    for range in &ladder {
        jobs.push(job("hero-stats", String::new(), *range));
        jobs.push(job("item-stats", String::new(), *range));
        for id in allies.iter().chain(&enemies).chain([&my_id]) {
            jobs.push(job("item-stats", format!("hero_id={id}"), *range));
        }
        for id in &enemies {
            jobs.push(job("item-stats", format!("enemy_hero_ids={id}"), *range));
        }
    }
    cache.ahead(jobs);
    let ally_builds: Vec<popular::PopularBuild> = allies.iter().map(|id| popular_for(&data, &cache, *id, &ladder).map(|b| b.0)).collect::<Result<_, _>>()?;
    let ally_team: Vec<popular::Ally> = allies.iter().zip(&ally_builds).map(|(id, build)| popular::Ally { hero_id: *id, build }).collect();
    // What everybody buys against an enemy: one hero's own sample at the top ranks is too small to read.
    // The widest step of the ladder anything was read at.
    let mut lowest = 0;
    let mut builds = vec![];
    let mut lifts = vec![];
    for id in &enemies {
        let (build, at) = popular_for(&data, &cache, *id, &ladder)?;
        lowest = lowest.max(at);
        builds.push(build);
        let mut found = vec![];
        for (at, range) in ladder.iter().enumerate() {
            let general: Vec<popular::ItemStat> = parse(&cache.ranked("item-stats", "", *range)?)?;
            let own: Vec<popular::ItemStat> = parse(&cache.ranked("item-stats", &format!("hero_id={id}"), *range)?)?;
            let against: Vec<popular::ItemStat> = parse(&cache.ranked("item-stats", &format!("enemy_hero_ids={id}"), *range)?)?;
            let sample = against.iter().map(|r| r.matches).max().unwrap_or(0);
            found = popular::lifts(&data, &general, &own, &against);
            if sample >= ENOUGH_ITEM_MATCHES || at + 1 == ladder.len() {
                lowest = lowest.max(at);
                break;
            }
        }
        lifts.push(found);
    }
    let team: Vec<popular::Enemy> =
        enemies.iter().zip(&builds).zip(&lifts).map(|((id, build), lifts)| popular::Enemy { hero_id: *id, build, lifts }).collect();

    // The player's hero: its usual build, and what its top players buy by their souls at the time.
    let (mine, at) = popular_for(&data, &cache, my_id, &ladder)?;
    lowest = lowest.max(at);
    let my_spirit = Some(popular::deals_spirit(&data, &mine));
    let my_core: Vec<String> = mine.core.iter().map(|c| c.item.clone()).collect();
    // Purchases by souls are spread over many phases: Eternus alone has too few late ones, so these come from
    // the widest ranks.
    let heroes: Vec<popular::HeroStat> = parse(&cache.ranked("hero-stats", "", wide)?)?;
    let hero_matches = heroes.iter().find(|h| h.hero_id == my_id).map(|h| h.matches).unwrap_or(0);
    let phase_stats: Vec<popular::ItemStat> =
        parse(&cache.ranked("item-stats", &format!("hero_id={my_id}&bucket=net_worth_by_1000"), wide)?)?;

    // Which heroes grow strong late: their win rate in long matches against short ones.
    let long: Vec<popular::HeroStat> = parse(&cache.ranked("hero-stats", &format!("min_duration_s={LONG_MATCH_S}"), wide)?)?;
    let short: Vec<popular::HeroStat> = parse(&cache.ranked("hero-stats", &format!("max_duration_s={SHORT_MATCH_S}"), wide)?)?;
    let rate = |rows: &[popular::HeroStat], id: u64| {
        rows.iter().find(|h| h.hero_id == id).filter(|h| h.matches >= ENOUGH_SCALING_MATCHES).map(|h| h.wins as f64 / h.matches as f64 * 100.0)
    };
    let scaling: master::Scaling = data.heroes.iter().filter_map(|h| Some((h.id, rate(&long, h.id)? - rate(&short, h.id)?))).collect();

    let input = master::MasterInput {
        matchup: popular::Matchup {
            my_hero: Some(&my_hero),
            my_spirit,
            my_gun_pct: popular::gun_pct(&data, &mine),
            my_core: &my_core,
            allies: &ally_team,
            enemies: &team,
            lane: &lane,
            ranged: !(focus == "frontline" || damage == "melee"),
        },
        hero_id: my_id,
        phase_stats: &phase_stats,
        hero_matches,
        own_build: &mine,
        focus: &focus,
        damage: &damage,
        scaling: &scaling,
        bought: bought.as_deref().unwrap_or(&[]),
    };
    let master = master::master_build(&data, &input)?;
    let plan = master.counter.clone();
    Ok(MasterReport { master, plan, builds: builds.clone(), days: ANALYTICS_DAYS, rank: rank_name(ladder[lowest]) })
}
