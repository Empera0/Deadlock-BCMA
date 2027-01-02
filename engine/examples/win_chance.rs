//! Measures what the board says about who wins, and writes engine/data/win-chance.json: how much the soul lead, the
//! buildings, the players who are dead and the rejuvenator each count for a team's chance, over matches of every rank.
//! It also tells how often the team with a given chance really won, on matches the weights were not measured on. Run it
//! about once a month: `cargo run --release -p engine --example win_chance -- <cache dir>`. It asks the service for five
//! lists of matches and keeps them in the cache directory, so a second run asks for nothing.

use std::collections::BTreeMap;
use std::process::Command;

use engine::chance::{Course, FACTORS};
use engine::parallel;
use serde_json::{json, Value};

/// The lists end this many days ago, and hold this many matches each.
const DAYS_AGO: [u64; 5] = [1, 3, 5, 7, 9];
const MATCHES: u32 = 800;
/// Fewer matches than this are not worth measuring by.
const MIN_MATCHES: usize = 2000;
/// A match is looked at this often, from the first snapshot on, seconds.
const EVERY_S: u32 = 30;
const FROM_S: u32 = 180;
/// The matches are split into this many parts. Each is judged by weights measured on the others.
const PARTS: usize = 5;
/// What the last moments say about the winner is plain to see, so they are left out of the check, seconds.
const PLAIN_TO_SEE_S: u32 = 120;
const N: usize = FACTORS.len();

fn list<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    v.get(key).and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default()
}

/// The matches of one list, from the cache directory or from the service.
fn matches(dir: &str, days_ago: u64, now: u64) -> Vec<Value> {
    let path = format!("{dir}/winning-{days_ago}.json");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|_| {
        let to = now - days_ago * 86_400;
        let url = format!(
            "https://api.deadlock-api.com/v1/matches/metadata?min_duration_s=900&game_mode=normal\
             &min_unix_timestamp={}&max_unix_timestamp={to}&order_by=match_id&order_direction=desc&limit={MATCHES}\
             &include_info=true&include_objectives=true&include_mid_boss=true&include_player_death_details=true\
             &extra_player_columns=team,player_slot,hero_id,stats.time_stamp_s,stats.net_worth,stats.gold_player,stats.gold_player_orbs,stats.gold_boss,stats.gold_boss_orb",
            to - 86_400
        );
        let out = Command::new("curl").args(["-sf", "--compressed", "--max-time", "180", &url]).output().expect("curl");
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        std::fs::write(&path, &text).unwrap();
        text
    });
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{path} is not a list of matches: {e}"))
}

fn team(v: &Value) -> u32 {
    (v.as_str() == Some("Team1")) as u32
}

/// A building's number in a single match's record, by the word the lists have for it.
fn building(word: &str) -> u64 {
    let lane = word.chars().last().and_then(|c| c.to_digit(10)).unwrap_or(1) as u64;
    match word {
        "Core" => 0,
        "Titan" => 9,
        w if w.starts_with("Tier1") => lane,
        w if w.starts_with("Tier2") => 4 + lane,
        w if w.starts_with("BarrackBoss") => 11 + lane,
        w if w.starts_with("TitanShieldGenerator") => 9 + lane,
        _ => 99,
    }
}

/// A match of a list in the shape of a single match's record, which the engine reads.
fn record(m: &Value) -> Value {
    const COLUMNS: [&str; 6] = ["time_stamp_s", "net_worth", "gold_player", "gold_player_orbs", "gold_boss", "gold_boss_orb"];
    let players: Vec<Value> = list(m, "players")
        .iter()
        .map(|p| {
            let columns = COLUMNS.map(|c| list(p, &format!("stats_{c}")));
            let stats: Vec<Value> = (0..columns[0].len())
                .map(|i| COLUMNS.iter().zip(&columns).map(|(name, c)| (name.to_string(), c.get(i).cloned().unwrap_or_default())).collect::<serde_json::Map<_, _>>().into())
                .collect();
            json!({ "team": team(&p["team"]), "stats": stats, "death_details": p["death_details"] })
        })
        .collect();
    let objectives: Vec<Value> = list(m, "objectives")
        .iter()
        .map(|o| json!({ "team": team(&o["team"]), "team_objective_id": building(o["team_objective"].as_str().unwrap_or("")), "destroyed_time_s": o["destroyed_time_s"] }))
        .collect();
    let bosses: Vec<Value> = list(m, "mid_boss").iter().map(|b| json!({ "team_claimed": team(&b["team_claimed"]), "destroyed_time_s": b["destroyed_time_s"] })).collect();
    json!({ "duration_s": m["duration_s"], "players": players, "objectives": objectives, "mid_boss": bosses })
}

/// One moment of a match: the factors, whether the first team won, which part it is in, and the seconds left.
struct Moment {
    x: [f64; N],
    won: f64,
    part: usize,
    time: u32,
    left: u32,
}

fn said(w: &[f64; N], x: &[f64; N]) -> f64 {
    1.0 / (1.0 + (-w.iter().zip(x).map(|(a, b)| a * b).sum::<f64>()).exp())
}

/// The weights that make the matches the most likely (Newton's method, leaning toward zero a little).
fn fit(moments: &[&Moment]) -> [f64; N] {
    let mut w = [0.0; N];
    for _ in 0..12 {
        let (mut slope, mut bend) = ([0.0; N], [[0.0; N]; N]);
        for m in moments {
            let p = said(&w, &m.x);
            for i in 0..N {
                slope[i] += m.x[i] * (p - m.won);
                for j in 0..N {
                    bend[i][j] += m.x[i] * m.x[j] * p * (1.0 - p);
                }
            }
        }
        for i in 0..N {
            slope[i] += w[i];
            bend[i][i] += 1.0;
        }
        let step = solve(bend, slope);
        for i in 0..N {
            w[i] -= step[i];
        }
    }
    w
}

/// Solves a·x = b.
fn solve(mut a: [[f64; N]; N], mut b: [f64; N]) -> [f64; N] {
    for i in 0..N {
        let top = (i..N).max_by(|p, q| a[*p][i].abs().total_cmp(&a[*q][i].abs())).unwrap();
        a.swap(i, top);
        b.swap(i, top);
        for row in i + 1..N {
            let f = a[row][i] / a[i][i];
            for col in i..N {
                a[row][col] -= f * a[i][col];
            }
            b[row] -= f * b[i];
        }
    }
    let mut x = [0.0; N];
    for i in (0..N).rev() {
        x[i] = (b[i] - (i + 1..N).map(|j| a[i][j] * x[j]).sum::<f64>()) / a[i][i];
    }
    x
}

fn main() {
    let dir = std::env::args().nth(1).expect("a cache directory");
    std::fs::create_dir_all(&dir).unwrap();
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    let lists: Vec<Value> = DAYS_AGO.iter().flat_map(|d| matches(&dir, *d, now)).collect();
    let numbered: Vec<(usize, &Value)> = lists.iter().enumerate().collect();
    let read: Vec<(String, Vec<Moment>)> = parallel::map(&numbered, |(i, m)| {
        let course = Course::read(&record(m))?;
        let won = (m["winning_team"].as_str() == Some("Team0")) as u32 as f64;
        let moments = (FROM_S..course.duration()).step_by(EVERY_S as usize).map(|t| Moment { x: course.factors(t), won, part: i % PARTS, time: t, left: course.duration() - t }).collect();
        Some((m["start_time"].as_str()?.get(..10)?.to_string(), moments))
    })
    .into_iter()
    .flatten()
    .collect();
    println!("{} of {} matches could be read", read.len(), lists.len());
    assert!(read.len() >= MIN_MATCHES, "too few matches to measure by");
    let moments: Vec<&Moment> = read.iter().flat_map(|r| &r.1).collect();

    // How well it tells, on the matches each set of weights has not seen.
    let parts: Vec<usize> = (0..PARTS).collect();
    let weights: Vec<[f64; N]> = parallel::map(&parts, |part| fit(&moments.iter().copied().filter(|m| m.part != *part).collect::<Vec<_>>()));
    let judged: Vec<(f64, &Moment)> = moments.iter().map(|m| (said(&weights[m.part], &m.x), *m)).collect();
    let loss = |from: u32, to: u32| {
        let of: Vec<&(f64, &Moment)> = judged.iter().filter(|j| j.1.time >= from && j.1.time < to && j.1.left > PLAIN_TO_SEE_S).collect();
        of.iter().map(|(p, m)| -(if m.won > 0.0 { *p } else { 1.0 - *p }).max(1e-9).ln()).sum::<f64>() / of.len().max(1) as f64
    };
    println!("log loss (a coin has 0.693): minutes 3-10 {:.4}, 10-20 {:.4}, 20-30 {:.4}, 30-40 {:.4}, 40+ {:.4}, all {:.4}", loss(0, 600), loss(600, 1200), loss(1200, 1800), loss(1800, 2400), loss(2400, u32::MAX), loss(0, u32::MAX));
    for (from, to) in [(0, u32::MAX), (0, 1200), (1200, 2100), (2100, u32::MAX)] {
        let row: Vec<String> = (0..10)
            .filter_map(|i| {
                let of: Vec<&(f64, &Moment)> = judged.iter().filter(|j| (j.0 * 10.0) as usize == i && j.1.left > PLAIN_TO_SEE_S && j.1.time >= from && j.1.time < to).collect();
                let mean = |f: &dyn Fn(&(f64, &Moment)) -> f64| 100.0 * of.iter().map(|j| f(j)).sum::<f64>() / of.len() as f64;
                (!of.is_empty()).then(|| format!("{:.0}→{:.0}", mean(&|j| j.0), mean(&|j| j.1.won)))
            })
            .collect();
        println!("said → won, percent, from {from} s: {}", row.join("  "));
    }

    let w = fit(&moments);
    let weights: BTreeMap<&str, f64> = FACTORS.iter().copied().zip(w.iter().map(|x| (x * 1000.0).round() / 1000.0)).collect();
    println!("{weights:?}");
    let days = || read.iter().map(|r| &r.0);
    let out = json!({ "matches": read.len(), "from": days().min(), "to": days().max(), "weights": weights });
    std::fs::write(concat!(env!("CARGO_MANIFEST_DIR"), "/data/win-chance.json"), serde_json::to_string_pretty(&out).unwrap() + "\n").unwrap();
}
