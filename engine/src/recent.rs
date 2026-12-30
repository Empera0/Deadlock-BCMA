//! A player's last matches read together: the lessons that keep coming back, what their time went to minute by
//! minute beside top players, where on the map they died, and when their items came beside top players' timing.
//! Every match is read from its own metadata; top players' numbers come from a few of their matches and from the
//! analytics service's item statistics.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::data::GameData;
use crate::matches::{self, MatchSummary, Purchase};
use crate::popular::ItemStat;
use crate::review::{self, Lesson, KINDS};
use crate::timing;

/// The game mode read: the normal 6 against 6 (Street Brawl plays differently).
const NORMAL_MODE: u64 = 1;
/// The minute the timeline stops at, and the matches a minute needs to be shown.
const MAX_MINUTES: usize = 45;
const MINUTE_MATCHES: u32 = 2;
/// A difference from top players in a part of the match is pointed out from this many points of its time on.
const NOTE_POINTS: f64 = 4.0;
const NOTES: usize = 5;
/// The kinds of time the notes speak of: fighting heroes, troopers and objectives, neutral camps, in base,
/// waiting and dead (moving is how the others are reached).
const NOTE_KINDS: [usize; 6] = [0, 1, 2, 4, 5, 6];
/// From the own base at the bottom: past this share of the map from the top is the own base.
const BASE_FROM: f64 = 0.86;
/// Items are compared once bought in this many of the matches on a hero; heroes need this many matches.
const USUAL: u32 = 2;
const TIMED_HEROES: usize = 3;
const TIMED_ITEMS: usize = 12;
const MISSING_SHOWN: usize = 5;
/// Items from this price up are the big ones.
const BIG_ITEM: u32 = 3_200;
/// Past the late quartile by this much (or by the spread of the middle half, if more), an item is very late.
const VERY_LATE_S: u32 = 180;

/// A hero is offered on its own from this many normal matches on.
const PLAYED: u32 = 3;

/// The normal matches of a player's history (deadlock-api `/v1/players/{id}/match-history`) the player did not
/// leave, newest first, as (match, hero).
fn normal(history_json: &str) -> Result<Vec<(u64, u64)>, String> {
    let rows: Vec<Value> = serde_json::from_str(history_json).map_err(|e| format!("Unreadable match history: {e}"))?;
    let num = |r: &Value, k: &str| r.get(k).and_then(Value::as_u64).unwrap_or(0);
    let mut all: Vec<(u64, u64, u64)> = rows
        .iter()
        .filter(|r| num(r, "game_mode") == NORMAL_MODE && num(r, "abandoned_time_s") == 0 && num(r, "match_id") > 0)
        .map(|r| (num(r, "start_time"), num(r, "match_id"), num(r, "hero_id")))
        .collect();
    all.sort_by(|a, b| b.cmp(a));
    all.dedup_by_key(|m| m.1);
    Ok(all.into_iter().map(|m| (m.1, m.2)).collect())
}

/// The newest of a player's matches worth reading, on one hero (by id) when given.
pub fn pick(history_json: &str, count: usize, hero: Option<u64>) -> Result<Vec<u64>, String> {
    Ok(normal(history_json)?.into_iter().filter(|m| hero.is_none_or(|h| m.1 == h)).take(count).map(|m| m.0).collect())
}

/// A hero the player has played often enough to read its matches on their own.
#[derive(Debug, Clone, Serialize)]
pub struct Played {
    pub hero_id: u64,
    pub name: String,
    pub icon: String,
    pub matches: u32,
}

/// The heroes of a player's normal matches, the most played first.
pub fn played(data: &GameData, history_json: &str) -> Result<Vec<Played>, String> {
    let mut out: Vec<Played> = vec![];
    for (_, hero_id) in normal(history_json)? {
        match out.iter_mut().find(|p| p.hero_id == hero_id) {
            Some(p) => p.matches += 1,
            None => {
                if let Some(h) = data.heroes.iter().find(|h| h.id == hero_id) {
                    out.push(Played { hero_id, name: h.name.clone(), icon: h.icon.clone(), matches: 1 });
                }
            }
        }
    }
    out.retain(|p| p.matches >= PLAYED);
    out.sort_by(|a, b| b.matches.cmp(&a.matches).then(a.name.cmp(&b.name)));
    Ok(out)
}

/// A death of the player, laid on the minimap with the own base at the bottom.
#[derive(Debug, Clone, Serialize)]
pub struct DeathMark {
    pub match_id: u64,
    pub time: u32,
    pub left: f64,
    pub top: f64,
    pub hero_icon: String,
    pub killer_name: String,
    pub killer_icon: String,
    pub in_fight: bool,
    /// Outside a team fight with no teammate near, against two or more enemies or deep on the enemy's side.
    pub caught: bool,
}

/// One of the player's matches, read.
#[derive(Debug, Clone)]
pub struct Read {
    pub match_id: u64,
    pub start_time: u64,
    pub duration_s: u32,
    pub hero: String,
    pub hero_id: u64,
    pub hero_name: String,
    pub hero_icon: String,
    pub won: bool,
    pub map_image: String,
    pub lessons: Vec<Lesson>,
    /// Share of each minute per kind of time (`KINDS`).
    pub minutes: Vec<[f64; 7]>,
    pub deaths: Vec<DeathMark>,
    pub purchases: Vec<Purchase>,
    /// Net worth over the match, (time, souls).
    pub worth: Vec<(u32, u32)>,
    pub summary: Option<MatchSummary>,
}

/// The player's part of a match, from its metadata (deadlock-api JSON).
pub fn read(data: &GameData, json: &str, account_id: u64) -> Option<Read> {
    let report = matches::parse(data, json).ok()?;
    let p = report.players.iter().find(|p| p.account_id == account_id)?;
    let hero = data.hero(&p.hero)?;
    let minutes = review::minutes_of(json).ok().and_then(|all| all.into_iter().find(|m| m.0 == p.slot)).map(|m| m.1).unwrap_or_default();
    let by_slot = |slot: u32| report.players.iter().find(|x| x.slot == slot);
    let deaths = report
        .deaths
        .iter()
        .filter(|d| d.slot == p.slot)
        .map(|d| DeathMark {
            match_id: report.match_id,
            time: d.time,
            left: d.left,
            top: if p.team == 1 { 1.0 - d.top } else { d.top },
            hero_icon: p.hero_icon.clone(),
            killer_name: by_slot(d.killer).map(|k| k.hero_name.clone()).unwrap_or_default(),
            killer_icon: by_slot(d.killer).map(|k| k.hero_icon.clone()).unwrap_or_default(),
            in_fight: d.in_fight,
            caught: d.caught,
        })
        .collect();
    Some(Read {
        match_id: report.match_id,
        start_time: report.start_time,
        duration_s: report.duration_s,
        hero: p.hero.clone(),
        hero_id: hero.id,
        hero_name: p.hero_name.clone(),
        hero_icon: p.hero_icon.clone(),
        won: p.won,
        map_image: report.map.image.clone(),
        lessons: report.lessons.iter().find(|l| l.0 == p.slot).map(|l| l.1.clone()).unwrap_or_default(),
        minutes,
        deaths,
        purchases: p.purchases.clone(),
        worth: p.timeline.iter().map(|s| (s.time, s.net_worth)).collect(),
        summary: matches::summarize(&report, account_id),
    })
}

/// A match a lesson came up in.
#[derive(Debug, Clone, Serialize)]
pub struct Seen {
    pub match_id: u64,
    pub start_time: u64,
    pub hero_name: String,
    pub hero_icon: String,
    pub detail: String,
    pub points: f64,
}

/// A lesson of the match analysis, over the matches read.
#[derive(Debug, Clone, Serialize)]
pub struct Recurring {
    pub title: String,
    pub section: String,
    /// Matches it came up in, of those read.
    pub count: u32,
    pub of: u32,
    /// Points of the score it cost, on average where it came up.
    pub points: f64,
    /// Times it came up in the older and in the newer half of the matches: whether it is going away.
    pub older: u32,
    pub newer: u32,
    /// The matches it came up in, newest first.
    pub seen: Vec<Seen>,
}

/// The lessons of the matches (newest first) put together, the most frequent first, then the costliest.
pub fn recurring(reads: &[Read]) -> Vec<Recurring> {
    let half = reads.len().div_ceil(2);
    let mut out: Vec<Recurring> = vec![];
    for (i, r) in reads.iter().enumerate() {
        for l in &r.lessons {
            let at = match out.iter().position(|x| x.title == l.title) {
                Some(at) => at,
                None => {
                    out.push(Recurring { title: l.title.clone(), section: l.section.clone(), count: 0, of: reads.len() as u32, points: 0.0, older: 0, newer: 0, seen: vec![] });
                    out.len() - 1
                }
            };
            let x = &mut out[at];
            x.count += 1;
            x.points += l.points;
            if i < half {
                x.newer += 1;
            } else {
                x.older += 1;
            }
            x.seen.push(Seen {
                match_id: r.match_id,
                start_time: r.start_time,
                hero_name: r.hero_name.clone(),
                hero_icon: r.hero_icon.clone(),
                detail: l.detail.clone(),
                points: l.points,
            });
        }
    }
    for x in &mut out {
        x.points /= x.count.max(1) as f64;
    }
    out.sort_by(|a, b| b.count.cmp(&a.count).then(b.points.total_cmp(&a.points)));
    out
}

/// Top players' time minute by minute, as kept between reads.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TopMinutes {
    pub minutes: Vec<[f64; 7]>,
    /// Players averaged, and the matches they come from.
    pub players: u32,
    pub matches: u32,
}

/// Minute-by-minute shares averaged over several players, each minute over those whose match lasted into it, with
/// how many did.
pub fn average_minutes(all: &[&Vec<[f64; 7]>]) -> (Vec<[f64; 7]>, Vec<u32>) {
    let len = all.iter().map(|m| m.len()).max().unwrap_or(0).min(MAX_MINUTES);
    let mut sums = vec![[0.0; 7]; len];
    let mut counts = vec![0u32; len];
    for m in all {
        for (i, minute) in m.iter().take(len).enumerate() {
            for k in 0..7 {
                sums[i][k] += minute[k];
            }
            counts[i] += 1;
        }
    }
    let avg = sums.iter().zip(&counts).map(|(s, n)| s.map(|v| v / (*n).max(1) as f64)).collect();
    (avg, counts)
}

/// A clear difference from top players in a part of the match.
#[derive(Debug, Clone, Serialize)]
pub struct TimelineNote {
    /// The part: 0 the laning phase (to 10 minutes), 1 the mid game (to 20), 2 the late game.
    pub phase: u32,
    /// An index of `KINDS`.
    pub kind: usize,
    /// Shares of the part's time, percent.
    pub mine: f64,
    pub top: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Timeline {
    pub kinds: Vec<String>,
    /// The player's shares per minute and kind, and the matches each minute is the average of.
    pub mine: Vec<[f64; 7]>,
    pub mine_matches: Vec<u32>,
    /// The same of top players: empty when they could not be read.
    pub top: Vec<[f64; 7]>,
    pub top_players: u32,
    pub top_matches: u32,
    pub notes: Vec<TimelineNote>,
}

/// What the player's time went to minute by minute over the matches, beside top players' when known.
pub fn timeline(reads: &[Read], top: Option<&TopMinutes>) -> Timeline {
    let all: Vec<&Vec<[f64; 7]>> = reads.iter().map(|r| &r.minutes).filter(|m| !m.is_empty()).collect();
    let (mut mine, mut counts) = average_minutes(&all);
    // Minutes only one match lasted into say nothing of a habit.
    let needed = MINUTE_MATCHES.min(all.len() as u32).max(1);
    let shown = counts.iter().rposition(|n| *n >= needed).map(|i| i + 1).unwrap_or(0);
    mine.truncate(shown);
    counts.truncate(shown);
    let top_minutes: Vec<[f64; 7]> = top.map(|t| t.minutes.iter().take(MAX_MINUTES).copied().collect()).unwrap_or_default();
    // A part's share of each kind: the minutes of the part weighted by the matches that lasted into them.
    let part = |minutes: &[[f64; 7]], weights: Option<&[u32]>, phase: usize, kind: usize| -> Option<f64> {
        let (from, to) = [(0, 10), (10, 20), (20, MAX_MINUTES)][phase];
        let (mut sum, mut weight) = (0.0, 0.0);
        for (i, m) in minutes.iter().enumerate().take(to).skip(from) {
            let w = weights.map(|w| w.get(i).copied().unwrap_or(0) as f64).unwrap_or(1.0);
            sum += m[kind] * w;
            weight += w;
        }
        (weight > 0.0).then(|| sum / weight * 100.0)
    };
    let mut notes = vec![];
    if !top_minutes.is_empty() {
        for phase in 0..3 {
            for kind in NOTE_KINDS {
                if let (Some(m), Some(t)) = (part(&mine, Some(&counts), phase, kind), part(&top_minutes, None, phase, kind)) {
                    if (m - t).abs() >= NOTE_POINTS {
                        notes.push(TimelineNote { phase: phase as u32, kind, mine: m, top: t });
                    }
                }
            }
        }
    }
    notes.sort_by(|a, b| (b.mine - b.top).abs().total_cmp(&(a.mine - a.top).abs()));
    notes.truncate(NOTES);
    Timeline {
        kinds: KINDS.iter().map(|k| k.to_string()).collect(),
        mine,
        mine_matches: counts,
        top: top_minutes,
        top_players: top.map(|t| t.players).unwrap_or(0),
        top_matches: top.map(|t| t.matches).unwrap_or(0),
        notes,
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct DeathMap {
    pub image: String,
    pub deaths: Vec<DeathMark>,
    pub matches: u32,
    /// Deaths in the laning phase (to 10 minutes), the mid game (to 20) and the late game.
    pub by_phase: [u32; 3],
    /// Deaths in the own base, the rest of the own half and the enemy's half.
    pub by_half: [u32; 3],
    /// Deaths on the left, in the middle and on the right of the map.
    pub by_side: [u32; 3],
    pub in_fight: u32,
    pub caught: u32,
}

/// Where and when the player died over the matches.
pub fn death_map(reads: &[Read]) -> DeathMap {
    let deaths: Vec<DeathMark> = reads.iter().flat_map(|r| r.deaths.iter().cloned()).collect();
    let mut by_phase = [0u32; 3];
    let mut by_half = [0u32; 3];
    let mut by_side = [0u32; 3];
    for d in &deaths {
        by_phase[if d.time < 600 { 0 } else if d.time < 1200 { 1 } else { 2 }] += 1;
        by_half[if d.top >= BASE_FROM { 0 } else if d.top >= 0.5 { 1 } else { 2 }] += 1;
        by_side[if d.left < 1.0 / 3.0 { 0 } else if d.left < 2.0 / 3.0 { 1 } else { 2 }] += 1;
    }
    DeathMap {
        image: reads.iter().map(|r| r.map_image.clone()).find(|i| !i.is_empty()).unwrap_or_default(),
        in_fight: deaths.iter().filter(|d| d.in_fight).count() as u32,
        caught: deaths.iter().filter(|d| d.caught).count() as u32,
        deaths,
        matches: reads.len() as u32,
        by_phase,
        by_half,
        by_side,
    }
}

/// The heroes whose item timing is compared: those with matches enough, the most played first.
pub fn timed_heroes(reads: &[Read]) -> Vec<u64> {
    let mut counts: Vec<(u64, u32)> = vec![];
    for r in reads {
        match counts.iter_mut().find(|c| c.0 == r.hero_id) {
            Some(c) => c.1 += 1,
            None => counts.push((r.hero_id, 1)),
        }
    }
    counts.retain(|c| c.1 >= USUAL);
    counts.sort_by(|a, b| b.1.cmp(&a.1));
    counts.into_iter().take(TIMED_HEROES).map(|c| c.0).collect()
}

/// An item the player usually buys on a hero, their usual minute beside top players'.
#[derive(Debug, Clone, Serialize)]
pub struct UsualTiming {
    pub item: String,
    pub name: String,
    pub icon: String,
    pub cost: u32,
    /// Matches it was bought in.
    pub times: u32,
    /// The player's median minute of purchase, and top players' median and middle half, seconds.
    pub mine_s: u32,
    pub top_s: u32,
    pub early_s: u32,
    pub late_s: u32,
    /// Minutes after top players, the median over the matches: as bought, and once the items bought ahead of
    /// time are taken out (late for want of souls, not for the order).
    pub raw_min: f64,
    pub late_min: f64,
    /// `early`, `on time`, `late` or `very late`.
    pub tone: String,
}

/// An item most top players buy on the hero that the player went without.
#[derive(Debug, Clone, Serialize)]
pub struct UsualMissing {
    pub item: String,
    pub name: String,
    pub icon: String,
    pub cost: u32,
    pub median_s: u32,
    /// Matches it was missing from.
    pub missed: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct HeroTiming {
    pub hero: String,
    pub hero_name: String,
    pub hero_icon: String,
    pub matches: u32,
    /// The dearest first.
    pub items: Vec<UsualTiming>,
    pub missing: Vec<UsualMissing>,
    /// Minutes the big items came after top players', on average; `None` with no big item bought often enough.
    pub big_late_min: Option<f64>,
}

fn median(values: &mut [f64]) -> f64 {
    values.sort_by(f64::total_cmp);
    let n = values.len();
    if n == 0 {
        0.0
    } else if n % 2 == 1 {
        values[n / 2]
    } else {
        (values[n / 2 - 1] + values[n / 2]) / 2.0
    }
}

/// When the player's items usually come on each hero beside top players' timing, from the item statistics by the
/// minute of purchase of each hero (`stats`, by hero id).
pub fn timings(data: &GameData, reads: &[Read], stats: &[(u64, Vec<ItemStat>)]) -> Vec<HeroTiming> {
    let mut out = vec![];
    for (hero_id, rows) in stats {
        let mine: Vec<&Read> = reads.iter().filter(|r| r.hero_id == *hero_id).collect();
        let Some(first) = mine.first() else { continue };
        let reports: Vec<timing::TimingReport> = mine.iter().map(|r| timing::compare(data, rows, &r.purchases, r.duration_s, &r.worth)).collect();
        let mut items: Vec<UsualTiming> = vec![];
        let mut seen: Vec<String> = vec![];
        for t in reports.iter().flat_map(|r| &r.items) {
            if seen.contains(&t.item) {
                continue;
            }
            seen.push(t.item.clone());
            let all: Vec<&timing::ItemTiming> = reports.iter().filter_map(|r| r.items.iter().find(|x| x.item == t.item)).collect();
            if (all.len() as u32) < USUAL {
                continue;
            }
            let mine_s = median(&mut all.iter().map(|x| x.bought_at as f64).collect::<Vec<_>>()) as u32;
            let raw_min = median(&mut all.iter().map(|x| x.minutes_off).collect::<Vec<_>>());
            let late_min = median(&mut all.iter().map(|x| x.minutes_off - x.shift_min).collect::<Vec<_>>());
            let judged = (t.median_s as f64 + late_min * 60.0).max(0.0) as u32;
            let tone = if judged <= t.early_s {
                "early"
            } else if judged <= t.late_s {
                "on time"
            } else if judged <= t.late_s + VERY_LATE_S.max(t.late_s - t.early_s) {
                "late"
            } else {
                "very late"
            };
            items.push(UsualTiming {
                item: t.item.clone(),
                name: t.name.clone(),
                icon: t.icon.clone(),
                cost: t.cost,
                times: all.len() as u32,
                mine_s,
                top_s: t.median_s,
                early_s: t.early_s,
                late_s: t.late_s,
                raw_min,
                late_min,
                tone: tone.into(),
            });
        }
        items.sort_by(|a, b| b.cost.cmp(&a.cost).then(a.mine_s.cmp(&b.mine_s)));
        items.truncate(TIMED_ITEMS);
        let needed = USUAL.max((mine.len() as u32).div_ceil(2));
        let mut missing: Vec<UsualMissing> = vec![];
        for m in reports.iter().flat_map(|r| &r.missing) {
            if missing.iter().any(|x| x.item == m.item) {
                continue;
            }
            let missed = reports.iter().filter(|r| r.missing.iter().any(|x| x.item == m.item)).count() as u32;
            if missed >= needed {
                missing.push(UsualMissing { item: m.item.clone(), name: m.name.clone(), icon: m.icon.clone(), cost: m.cost, median_s: m.median_s, missed });
            }
        }
        missing.sort_by(|a, b| b.missed.cmp(&a.missed).then(a.median_s.cmp(&b.median_s)));
        missing.truncate(MISSING_SHOWN);
        let big: Vec<f64> = items.iter().filter(|i| i.cost >= BIG_ITEM).map(|i| i.late_min).collect();
        out.push(HeroTiming {
            hero: first.hero.clone(),
            hero_name: first.hero_name.clone(),
            hero_icon: first.hero_icon.clone(),
            matches: mine.len() as u32,
            items,
            missing,
            big_late_min: (!big.is_empty()).then(|| big.iter().sum::<f64>() / big.len() as f64),
        });
    }
    out
}

/// Items shown in a hero's note, the first ones the player usually buys.
const NOTE_ITEMS: usize = 5;

/// What a player's last matches on a hero say to them as the next one starts: how they went, what keeps going
/// wrong and when their items usually come. From the player's own matches only.
#[derive(Debug, Clone, Serialize)]
pub struct HeroNote {
    pub matches: u32,
    pub wins: u32,
    /// The lesson that came up in the most of them, when one did in at least two.
    pub lesson: Option<Recurring>,
    /// The first items bought in at least two of them, in the order they usually come.
    pub items: Vec<UsualTiming>,
}

/// The note from the player's matches on one hero (newest first) and the hero's item statistics by minute.
pub fn hero_note(data: &GameData, reads: &[Read], stats: Vec<ItemStat>) -> Option<HeroNote> {
    let hero_id = reads.first()?.hero_id;
    let mut items = timings(data, reads, &[(hero_id, stats)]).pop().map(|t| t.items).unwrap_or_default();
    items.sort_by_key(|i| i.mine_s);
    items.truncate(NOTE_ITEMS);
    Some(HeroNote {
        matches: reads.len() as u32,
        wins: reads.iter().filter(|r| r.won).count() as u32,
        lesson: recurring(reads).into_iter().find(|l| l.count >= 2),
        items,
    })
}

#[derive(Debug, Clone, Serialize)]
pub struct RecentReport {
    pub matches: u32,
    /// Matches of the history that could not be loaded or read.
    pub skipped: u32,
    /// One row per match, newest first, as the match analysis scores it.
    pub rows: Vec<MatchSummary>,
    pub lessons: Vec<Recurring>,
    pub timeline: Timeline,
    pub deaths: DeathMap,
    pub timing: Vec<HeroTiming>,
}

/// The matches (newest first) put together.
pub fn report(data: &GameData, reads: &[Read], skipped: u32, top: Option<&TopMinutes>, stats: &[(u64, Vec<ItemStat>)]) -> RecentReport {
    RecentReport {
        matches: reads.len() as u32,
        skipped,
        rows: reads.iter().filter_map(|r| r.summary.clone()).collect(),
        lessons: recurring(reads),
        timeline: timeline(reads, top),
        deaths: death_map(reads),
        timing: timings(data, reads, stats),
    }
}
