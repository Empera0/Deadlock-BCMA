//! How a player is doing over time and on which heroes: the heroes they play better than the average player of
//! their rank (and the ones they do worse on), heroes worth a try that play like their best ones, and how their
//! numbers on a hero have moved from match to match. Read from the player's match history and their statistics on
//! each hero.

use std::collections::BTreeMap;

use serde::Serialize;
use serde_json::Value;

use crate::data::GameData;
use crate::tiers::{HeroRow, Mastery};

/// A hero is judged from this many matches on; heroes worth a try are those played fewer times than this.
const FIT_MATCHES: u64 = 5;
const TRIED: u64 = 3;
/// Matches that make a win rate count half: fewer pull it toward the average.
const WIN_PULL: f64 = 15.0;
const STAT_PULL: f64 = 5.0;
/// Each stat's difference counts toward the score up to this share either way.
const STAT_CAP: f64 = 0.5;
/// Heroes named as best, as weakest and as worth a try; and the score past which a hero is either.
const BEST: usize = 3;
const WEAK: usize = 2;
const TRY: usize = 3;
const CLEAR_SCORE: f64 = 2.0;
/// A hero worth a try deals its damage within this many points of gun share of a best hero, and wins at least
/// this often at the rank, with matches enough.
const LIKE_GUN_PP: f64 = 10.0;
const TRY_WIN_PCT: f64 = 50.0;
const TRY_MATCHES: u64 = 2_000;
/// A difference in a stat is named from this share on.
const REASON_SHARE: f64 = 0.08;
const REASONS: usize = 3;

/// A stat of the player's on a hero against the average player's, as a share (0.12: 12% more).
#[derive(Debug, Clone, Serialize)]
pub struct Reason {
    /// `win_rate` (in points, not a share), `souls`, `damage`, `kills`, `assists`, `deaths` or `last_hits`.
    pub stat: String,
    pub value: f64,
    /// Whether the difference is for the better.
    pub good: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Fit {
    pub hero_id: u64,
    pub hero: String,
    pub name: String,
    pub icon: String,
    pub matches: u64,
    pub win_rate: f64,
    pub average_win_rate: f64,
    /// What the heroes are ranked by: points of win rate above the average, pulled toward zero for few matches,
    /// plus half the average share by which the stats beat the average's, in percent.
    pub score: f64,
    pub reasons: Vec<Reason>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TryHero {
    pub hero_id: u64,
    pub hero: String,
    pub name: String,
    pub icon: String,
    /// Its win rate at the rank, percent.
    pub win_rate: f64,
    pub gun_pct: f64,
    /// The player's best hero it plays like.
    pub like: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct HeroFits {
    pub best: Vec<Fit>,
    pub weak: Vec<Fit>,
    pub try_next: Vec<TryHero>,
    /// Matches a hero needs to be judged.
    pub min_matches: u64,
}

fn shrink(value: f64, n: f64, pull: f64) -> f64 {
    value * n / (n + pull)
}

/// The player's heroes judged against the average player of the rank on each (`mastery`), and heroes worth a try,
/// from the rank's hero statistics (`average`).
pub fn fits(data: &GameData, mastery: &[Mastery], average: &[HeroRow]) -> HeroFits {
    let mut scored: Vec<Fit> = mastery
        .iter()
        .filter(|m| m.matches >= FIT_MATCHES)
        .map(|m| {
            let n = m.matches as f64;
            let share = |mine: f64, avg: f64| if avg > 0.0 { (mine - avg) / avg } else { 0.0 };
            let stats = [
                ("souls", share(m.souls.mine, m.souls.average)),
                ("damage", share(m.damage.mine, m.damage.average)),
                ("kills", share(m.kills.mine, m.kills.average)),
                ("assists", share(m.assists.mine, m.assists.average)),
                // Fewer deaths is better.
                ("deaths", -share(m.deaths.mine, m.deaths.average)),
                ("last_hits", share(m.last_hits.mine, m.last_hits.average)),
            ];
            let perf = stats.iter().map(|s| s.1.clamp(-STAT_CAP, STAT_CAP)).sum::<f64>() / stats.len() as f64 * 100.0;
            let edge = m.win_rate.mine - m.win_rate.average;
            let score = shrink(edge, n, WIN_PULL) + shrink(perf, n, STAT_PULL) / 2.0;
            let mut reasons: Vec<Reason> = stats
                .iter()
                .filter(|s| s.1.abs() >= REASON_SHARE)
                .map(|s| Reason {
                    stat: s.0.into(),
                    // Deaths read as they are: fewer deaths is a negative share and good.
                    value: if s.0 == "deaths" { -s.1 } else { s.1 },
                    good: s.1 > 0.0,
                })
                .collect();
            // The reasons that agree with the score first, the largest first.
            let up = score >= 0.0;
            reasons.sort_by(|a, b| (b.good == up).cmp(&(a.good == up)).then(b.value.abs().total_cmp(&a.value.abs())));
            reasons.truncate(REASONS);
            reasons.insert(0, Reason { stat: "win_rate".into(), value: edge, good: edge >= 0.0 });
            Fit {
                hero_id: m.hero_id,
                hero: m.hero.clone(),
                name: m.name.clone(),
                icon: m.icon.clone(),
                matches: m.matches,
                win_rate: m.win_rate.mine,
                average_win_rate: m.win_rate.average,
                score,
                reasons,
            }
        })
        .collect();
    scored.sort_by(|a, b| b.score.total_cmp(&a.score));
    // A best hero is won on more often than the average player wins on it, a weak one less often.
    let best: Vec<Fit> = scored.iter().filter(|f| f.score >= CLEAR_SCORE && f.win_rate > f.average_win_rate).take(BEST).cloned().collect();
    let mut weak: Vec<Fit> = scored.iter().rev().filter(|f| f.score <= -CLEAR_SCORE && f.win_rate < f.average_win_rate).take(WEAK).cloned().collect();
    weak.sort_by(|a, b| a.score.total_cmp(&b.score));

    // The rank's win rate of every hero.
    let mut rank: BTreeMap<u64, (u64, u64)> = BTreeMap::new();
    for r in average {
        let e = rank.entry(r.hero_id).or_default();
        e.0 += r.wins;
        e.1 += r.matches;
    }
    let played = |id: u64| mastery.iter().find(|m| m.hero_id == id).map(|m| m.matches).unwrap_or(0);
    let mut try_next: Vec<TryHero> = vec![];
    for h in &data.heroes {
        let Some((wins, n)) = rank.get(&h.id).copied() else { continue };
        let win_rate = wins as f64 / n.max(1) as f64 * 100.0;
        if n < TRY_MATCHES || win_rate < TRY_WIN_PCT || played(h.id) >= TRIED {
            continue;
        }
        let Some(gun) = crate::popular::measured_gun_pct(h.id) else { continue };
        // The closest best hero in how much of its damage is gun damage.
        let like = best
            .iter()
            .filter_map(|b| crate::popular::measured_gun_pct(b.hero_id).map(|g| ((g - gun).abs(), b)))
            .filter(|(d, _)| *d <= LIKE_GUN_PP)
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, b)) = like {
            try_next.push(TryHero { hero_id: h.id, hero: h.class_name.clone(), name: h.name.clone(), icon: h.icon.clone(), win_rate, gun_pct: gun, like: b.name.clone() });
        }
    }
    try_next.sort_by(|a, b| b.win_rate.total_cmp(&a.win_rate));
    try_next.truncate(TRY);
    HeroFits { best, weak, try_next, min_matches: FIT_MATCHES }
}

/// Matches looked at for the growth: the normal 6 against 6, within this many days; a hero needs this many.
const GROWTH_DAYS: u64 = 180;
const GROWTH_MATCHES: usize = 6;
const GROWTH_HEROES: usize = 12;
/// A change between the older and the newer matches is clear past this many standard errors.
const CLEAR_SE: f64 = 1.5;

#[derive(Debug, Clone, Serialize)]
pub struct GrowthPoint {
    pub match_id: u64,
    pub start_time: u64,
    pub won: bool,
    pub souls_min: f64,
    /// Deaths per 10 minutes.
    pub deaths_10: f64,
    /// Kills and assists per death (per one death when there were none).
    pub kda: f64,
    pub last_hits_min: f64,
}

/// A number of the older half of the matches against the newer half.
#[derive(Debug, Clone, Serialize)]
pub struct GrowthTrend {
    /// `win_rate` (percent), `souls_min`, `deaths_10`, `kda` or `last_hits_min`.
    pub stat: String,
    pub before: f64,
    pub after: f64,
    pub better: bool,
    /// Larger than chance would make it with these many matches.
    pub clear: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct HeroGrowth {
    pub hero_id: u64,
    pub hero: String,
    pub name: String,
    pub icon: String,
    /// Oldest first.
    pub points: Vec<GrowthPoint>,
    pub trend: Vec<GrowthTrend>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Growth {
    pub heroes: Vec<HeroGrowth>,
    pub days: u64,
    pub min_matches: usize,
}

fn mean_var(values: &[f64]) -> (f64, f64) {
    let n = values.len().max(1) as f64;
    let mean = values.iter().sum::<f64>() / n;
    let var = values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / (n - 1.0).max(1.0);
    (mean, var)
}

/// How the player's numbers on each hero moved from match to match, from their match history (deadlock-api
/// `/v1/players/{id}/match-history`); `now` is the current Unix time.
pub fn growth(data: &GameData, history_json: &str, now: u64) -> Result<Growth, String> {
    let rows: Vec<Value> = serde_json::from_str(history_json).map_err(|e| format!("Unreadable match history: {e}"))?;
    let num = |r: &Value, k: &str| r.get(k).and_then(Value::as_u64).unwrap_or(0);
    let mut by_hero: BTreeMap<u64, Vec<GrowthPoint>> = BTreeMap::new();
    for r in &rows {
        let duration = num(r, "match_duration_s");
        if num(r, "game_mode") != 1 || num(r, "abandoned_time_s") > 0 || duration < 300 || num(r, "start_time") + GROWTH_DAYS * 86_400 < now {
            continue;
        }
        let minutes = duration as f64 / 60.0;
        let (kills, deaths, assists) = (num(r, "player_kills") as f64, num(r, "player_deaths") as f64, num(r, "player_assists") as f64);
        let won = match num(r, "player_match_outcome") {
            0 => r.get("match_result").and_then(Value::as_u64) == r.get("player_team").and_then(Value::as_u64),
            outcome => outcome == 1,
        };
        by_hero.entry(num(r, "hero_id")).or_default().push(GrowthPoint {
            match_id: num(r, "match_id"),
            start_time: num(r, "start_time"),
            won,
            souls_min: num(r, "net_worth") as f64 / minutes,
            deaths_10: deaths / minutes * 10.0,
            kda: (kills + assists) / deaths.max(1.0),
            last_hits_min: num(r, "last_hits") as f64 / minutes,
        });
    }
    let mut heroes: Vec<HeroGrowth> = by_hero
        .into_iter()
        .filter(|(_, p)| p.len() >= GROWTH_MATCHES)
        .filter_map(|(id, mut points)| {
            let h = data.heroes.iter().find(|h| h.id == id)?;
            points.sort_by_key(|p| p.start_time);
            points.dedup_by_key(|p| p.match_id);
            let half = points.len() / 2;
            let (older, newer) = points.split_at(half);
            let stat = |name: &str, f: &dyn Fn(&GrowthPoint) -> f64, higher: bool| {
                let (a, va) = mean_var(&older.iter().map(f).collect::<Vec<_>>());
                let (b, vb) = mean_var(&newer.iter().map(f).collect::<Vec<_>>());
                let se = (va / older.len().max(1) as f64 + vb / newer.len().max(1) as f64).sqrt();
                GrowthTrend { stat: name.into(), before: a, after: b, better: if higher { b > a } else { b < a }, clear: (b - a).abs() > CLEAR_SE * se && se > 0.0 }
            };
            let wins = |p: &[GrowthPoint]| p.iter().filter(|x| x.won).count() as f64 / p.len().max(1) as f64;
            let (wa, wb) = (wins(older), wins(newer));
            let pooled = (wa * older.len() as f64 + wb * newer.len() as f64) / points.len() as f64;
            let wse = (pooled * (1.0 - pooled) * (1.0 / older.len().max(1) as f64 + 1.0 / newer.len().max(1) as f64)).sqrt();
            let trend = vec![
                GrowthTrend { stat: "win_rate".into(), before: wa * 100.0, after: wb * 100.0, better: wb > wa, clear: (wb - wa).abs() > CLEAR_SE * wse && wse > 0.0 },
                stat("souls_min", &|p| p.souls_min, true),
                stat("deaths_10", &|p| p.deaths_10, false),
                stat("kda", &|p| p.kda, true),
                stat("last_hits_min", &|p| p.last_hits_min, true),
            ];
            Some(HeroGrowth { hero_id: id, hero: h.class_name.clone(), name: h.name.clone(), icon: h.icon.clone(), points, trend })
        })
        .collect();
    heroes.sort_by(|a, b| b.points.len().cmp(&a.points.len()));
    heroes.truncate(GROWTH_HEROES);
    Ok(Growth { heroes, days: GROWTH_DAYS, min_matches: GROWTH_MATCHES })
}
