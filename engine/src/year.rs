//! A player's year, read from their match history alone: month by month, what changed between its two halves, every
//! hero, and what the wins went with.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::data::GameData;
use crate::history::{self, Match, CLEAR_SE};
use crate::progress::GrowthTrend;
use crate::sessions::{sittings, Group, Sittings};

/// The year shown until one is picked is the newest with this many matches.
const ENOUGH: u32 = 20;
/// A hero has a row of its own from this many matches on.
const HERO_MATCHES: u32 = 5;
/// Heroes with fewer matches than this are rarely played ones. Of the others, this many are played the most.
const REGULAR_MATCHES: u32 = 10;
const MOST_PLAYED: usize = 3;
/// A hero counts in the comparison of the halves with this many matches in each. They need this many in all.
const HALF_MATCHES: usize = 3;
const HALVES_MATCHES: usize = 20;
/// Minutes: a match is short up to the first and long from the second.
const SHORT_MIN: u64 = 30;
const LONG_MIN: u64 = 40;
const DAY_S: i64 = 86_400;

#[derive(Debug, Clone, Default, Serialize)]
pub struct Month {
    pub matches: u32,
    pub wins: u32,
}

/// The ranks of the year's ranked matches, as badges.
#[derive(Debug, Clone, Serialize)]
pub struct Ranks {
    pub first: u32,
    pub last: u32,
    pub best: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct YearHero {
    pub hero_id: u64,
    pub icon: String,
    /// The matches on the hero against those on the others, with the hero's name as the label.
    #[serde(flatten)]
    pub group: Group,
    pub souls_min: f64,
    pub deaths_10: f64,
    pub kda: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Halves {
    /// When the second half starts: the one match after which there are as many as before.
    pub at: u64,
    /// Matches and heroes that count: those of heroes played in both halves.
    pub matches: u32,
    pub heroes: u32,
    pub changes: Vec<GrowthTrend>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Year {
    pub year: i64,
    /// Every year with normal matches, the newest first, and how many it has.
    pub years: Vec<(i64, u32)>,
    pub matches: u32,
    pub win_pct: f64,
    pub hours: f64,
    /// Street Brawl matches of the year: nothing else here counts them.
    pub brawl: u32,
    /// When the first and the last match started.
    pub first: u64,
    pub last: u64,
    /// The year before, when it had enough matches: how many, and the win rate.
    pub before: Option<(u32, f64)>,
    pub ranks: Option<Ranks>,
    /// January to December.
    pub months: Vec<Month>,
    pub halves: Option<Halves>,
    pub heroes: Vec<YearHero>,
    /// Heroes with too few matches for a row: how many, and their matches together.
    pub other_heroes: u32,
    pub others: Group,
    pub by_hero: Vec<Group>,
    pub by_length: Vec<Group>,
    /// Two and two: ranked and not (when there are both), the sides, and the days of the week.
    pub by_kind: Vec<[Group; 2]>,
    #[serde(flatten)]
    pub sittings: Sittings,
}

/// The year and the month (0 to 11) of a day counted from 1970-01-01.
fn civil(day: i64) -> (i64, usize) {
    // Days from 0000-03-01, in the 400 years the calendar repeats after.
    let z = day + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let month = (5 * (doe - (365 * yoe + yoe / 4 - yoe / 100)) + 2) / 153;
    // March is the first month there.
    (yoe + era * 400 + i64::from(month >= 10), ((month + 2) % 12) as usize)
}

/// What changed from the older matches to the newer ones on the same heroes: each hero counts as much in one half as
/// in the other, so playing other heroes changes nothing.
fn halves(older: &[Match], newer: &[Match]) -> Option<Halves> {
    let mut heroes: BTreeMap<u64, [Vec<&Match>; 2]> = BTreeMap::new();
    for (half, list) in [older, newer].into_iter().enumerate() {
        for m in list {
            heroes.entry(m.hero_id).or_default()[half].push(m);
        }
    }
    let pairs: Vec<[Vec<&Match>; 2]> = heroes.into_values().filter(|p| p.iter().all(|half| half.len() >= HALF_MATCHES)).collect();
    let matches: usize = pairs.iter().flatten().map(Vec::len).sum();
    if matches < HALVES_MATCHES {
        return None;
    }
    let change = |stat: &str, value: fn(&Match) -> f64, higher: bool| {
        let (mut sums, mut weight) = ([0.0; 2], 0.0);
        // How much the matches of a half on a hero differ from their average, over all of them.
        let (mut spread, mut free) = (0.0, 0.0);
        for pair in &pairs {
            let [a, b] = [0, 1].map(|half| pair[half].len() as f64);
            let w = a * b / (a + b);
            weight += w;
            free += a + b - 2.0;
            for (sum, half) in sums.iter_mut().zip(pair) {
                let mean = half.iter().map(|m| value(m)).sum::<f64>() / half.len() as f64;
                *sum += w * mean;
                spread += half.iter().map(|m| (value(m) - mean).powi(2)).sum::<f64>();
            }
        }
        let [before, after] = sums.map(|s| s / weight);
        // The weights make the difference as unsure as one of `weight` matches.
        let se = (spread / free / weight).sqrt();
        GrowthTrend { stat: stat.into(), before, after, better: (after > before) == higher, clear: se > 0.0 && (after - before).abs() >= CLEAR_SE * se }
    };
    Some(Halves {
        at: newer[0].start,
        matches: matches as u32,
        heroes: pairs.len() as u32,
        changes: vec![
            change("win_rate", |m| if m.won { 100.0 } else { 0.0 }, true),
            change("souls_min", Match::souls_min, true),
            change("deaths_10", Match::deaths_10, false),
            change("kda", Match::kda, true),
            change("last_hits_min", Match::last_hits_min, true),
        ],
    })
}

/// A year of a player's match history: the one picked, or the newest with enough matches. `utc_offset_s` is the
/// player's time zone, seconds east of UTC, for the days.
pub fn year(data: &GameData, json: &str, picked: Option<i64>, utc_offset_s: i64) -> Result<Year, String> {
    let day = |m: &Match| (m.start as i64 + utc_offset_s).div_euclid(DAY_S);
    let year_of = |m: &Match| civil(day(m)).0;
    // A match of a few seconds is none.
    let all: Vec<Match> = history::matches(json, history::NORMAL)?.into_iter().filter(|m| m.duration_s > 0).collect();
    let mut counts: BTreeMap<i64, u32> = BTreeMap::new();
    for m in &all {
        *counts.entry(year_of(m)).or_default() += 1;
    }
    let years: Vec<(i64, u32)> = counts.into_iter().rev().collect();
    let newest = years.iter().find(|y| y.1 >= ENOUGH).or(years.iter().max_by_key(|y| y.1)).ok_or("No matches found for this account.")?.0;
    let year = picked.filter(|p| years.iter().any(|y| y.0 == *p)).unwrap_or(newest);
    let of = |year: i64| all.iter().filter(|m| year_of(m) == year).cloned().collect::<Vec<_>>();
    let list = of(year);

    let mut months = vec![Month::default(); 12];
    let mut played: BTreeMap<u64, u32> = BTreeMap::new();
    for m in &list {
        let month = &mut months[civil(day(m)).1];
        month.matches += 1;
        month.wins += u32::from(m.won);
        *played.entry(m.hero_id).or_default() += 1;
    }
    let total = Group::of("", &list, |_| true);
    let last = of(year - 1);
    let ranks: Vec<u32> = list.iter().filter(|m| m.ranked && m.badge > 0).map(|m| m.badge).collect();

    let mut order: Vec<(u64, u32)> = played.iter().map(|(id, n)| (*id, *n)).collect();
    order.sort_by_key(|(id, n)| (std::cmp::Reverse(*n), *id));
    let heroes: Vec<YearHero> = order
        .iter()
        .filter(|(_, n)| *n >= HERO_MATCHES)
        .filter_map(|(id, n)| {
            let hero = data.heroes.iter().find(|h| h.id == *id)?;
            let mean = |value: fn(&Match) -> f64| list.iter().filter(|m| m.hero_id == *id).map(value).sum::<f64>() / *n as f64;
            Some(YearHero {
                hero_id: *id,
                icon: hero.icon.clone(),
                group: Group::of(&hero.name, &list, |i| list[i].hero_id == *id),
                souls_min: mean(Match::souls_min),
                deaths_10: mean(Match::deaths_10),
                kda: mean(Match::kda),
            })
        })
        .collect();
    let shown = |id: u64| heroes.iter().any(|h| h.hero_id == id);
    let most: Vec<u64> = order.iter().filter(|(_, n)| *n >= REGULAR_MATCHES).take(MOST_PLAYED).map(|(id, _)| *id).collect();
    let rare = |i: usize| played[&list[i].hero_id] < REGULAR_MATCHES;
    let is_most = |i: usize| most.contains(&list[i].hero_id);
    let minutes = |i: usize| list[i].duration_s / 60;
    // 1970-01-01 was a Thursday.
    let weekend = |i: usize| (day(&list[i]) + 3).rem_euclid(7) >= 5;
    let pair = |names: [&str; 2], first: &dyn Fn(usize) -> bool| [Group::of(names[0], &list, first), Group::of(names[1], &list, |i| !first(i))];
    let mut by_kind = vec![];
    if list.iter().any(|m| m.ranked) && list.iter().any(|m| !m.ranked) {
        by_kind.push(pair(["Ranked matches", "Matches that aren't ranked"], &|i| list[i].ranked));
    }
    by_kind.push(pair(["Hidden King", "Archmother"], &|i| list[i].team == 0));
    by_kind.push(pair(["Monday to Friday", "Saturday and Sunday"], &|i| !weekend(i)));

    Ok(Year {
        year,
        matches: total.matches,
        win_pct: total.win_pct,
        hours: list.iter().map(|m| m.duration_s as f64).sum::<f64>() / 3600.0,
        brawl: history::matches(json, history::STREET_BRAWL)?.iter().filter(|m| year_of(m) == year).count() as u32,
        first: list[0].start,
        last: list[list.len() - 1].start,
        before: (last.len() as u32 >= ENOUGH).then(|| (last.len() as u32, Group::of("", &last, |_| true).win_pct)),
        ranks: ranks.last().map(|last| Ranks { first: ranks[0], last: *last, best: *ranks.iter().max().unwrap() }),
        months,
        halves: {
            let (older, newer) = list.split_at(list.len() / 2);
            halves(older, newer)
        },
        other_heroes: order.iter().filter(|(id, _)| !shown(*id)).count() as u32,
        others: Group::of("", &list, |i| !shown(list[i].hero_id)),
        by_hero: vec![
            Group::of("The heroes you play most", &list, is_most),
            Group::of("Your other heroes", &list, |i| !is_most(i) && !rare(i)),
            Group::of("Heroes you played under 10 times", &list, rare),
        ],
        by_length: vec![
            Group::of("Under 30 minutes", &list, |i| minutes(i) < SHORT_MIN),
            Group::of("30 to 40 minutes", &list, |i| (SHORT_MIN..LONG_MIN).contains(&minutes(i))),
            Group::of("40 minutes and over", &list, |i| minutes(i) >= LONG_MIN),
        ],
        by_kind,
        sittings: sittings(&list, utc_offset_s),
        heroes,
        years,
    })
}
