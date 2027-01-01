//! Measures what each hero usually is as a target at minutes 10, 20 and 30: its souls, its health and its resists, the
//! middle one of the players of recent high-rank matches, and writes engine/data/targets.json. A minute that too few
//! players of a hero reached in them stays as it was measured before. It reads the matches damage_split keeps in its
//! cache directory, so run it after that one:
//! `cargo run -p engine --example typical_targets -- <cache dir>`. It asks the service for nothing.

use std::collections::BTreeMap;

use engine::data::GameData;
use engine::{calc, deaths};
use serde_json::Value;

const MINUTES: [u32; 3] = [10, 20, 30];
/// A hero needs this many players in the sample at a minute for it to be measured again.
const MIN_PLAYERS: usize = 15;

fn num(v: &Value, key: &str) -> f64 {
    v.get(key).and_then(Value::as_f64).unwrap_or(0.0)
}

/// A value of the player's snapshots at a point in the match, between the two around it; `None` after the last one.
fn at(stats: &[Value], key: &str, time: f64) -> Option<f64> {
    let after = stats.iter().position(|s| num(s, "time_stamp_s") >= time)?;
    let (b, a) = (&stats[after], after.checked_sub(1).map(|i| &stats[i]));
    let Some(a) = a else { return Some(num(b, key)) };
    let (from, to) = (num(a, "time_stamp_s"), num(b, "time_stamp_s"));
    Some(num(a, key) + (num(b, key) - num(a, key)) * (time - from) / (to - from).max(1.0))
}

fn middle(mut values: Vec<f64>) -> f64 {
    values.sort_by(f64::total_cmp);
    let n = values.len();
    (values[(n - 1) / 2] + values[n / 2]) / 2.0
}

fn main() {
    let data: GameData = serde_json::from_str(include_str!("../../src-tauri/data/snapshot.json")).unwrap();
    let dir = std::env::args().nth(1).expect("the cache directory of damage_split");
    // (hero, minute) -> souls, health, bullet resist, spirit resist of every player.
    let mut seen: BTreeMap<(u64, u32), Vec<[f64; 4]>> = BTreeMap::new();
    // The game's health over the engine's for the same build: how well the two agree.
    let mut agree = vec![];
    let (mut matches, mut from, mut to) = (0, f64::MAX, 0.0f64);
    for file in std::fs::read_dir(dir).unwrap().flatten() {
        let Ok(text) = std::fs::read_to_string(file.path()) else { continue };
        let Ok(root) = serde_json::from_str::<Value>(&text) else { continue };
        let Some(info) = root.get("match_info") else { continue };
        matches += 1;
        from = from.min(num(info, "start_time"));
        to = to.max(num(info, "start_time"));
        for p in info.get("players").and_then(Value::as_array).into_iter().flatten() {
            let (hero, slot) = (num(p, "hero_id") as u64, num(p, "player_slot") as u32);
            let stats = p.get("stats").and_then(Value::as_array).cloned().unwrap_or_default();
            for minute in MINUTES {
                let time = minute * 60;
                let (Some(souls), Some(health)) = (at(&stats, "net_worth", time as f64), at(&stats, "max_health", time as f64)) else { continue };
                let Some(build) = deaths::build_in_match(&data, &root, slot, time) else { continue };
                let Ok(sheet) = calc::compute(&data, &build) else { continue };
                let stat = |key: &str| sheet.stat(key).unwrap_or(0.0);
                agree.push(health / stat("max_health").max(1.0));
                seen.entry((hero, minute)).or_default().push([souls, health, stat("bullet_resist"), stat("spirit_resist")]);
            }
        }
    }
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/data/targets.json");
    let before: Value = std::fs::read_to_string(file).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    let mut heroes: BTreeMap<u64, Vec<Value>> = BTreeMap::new();
    for hero in &data.heroes {
        let measure = |minute: u32| {
            let rows = seen.get(&(hero.id, minute)).map(Vec::as_slice).unwrap_or_default();
            if rows.len() < MIN_PLAYERS {
                println!("{} at minute {minute}: only {} players, kept as it was", hero.name, rows.len());
                return before["heroes"][hero.id.to_string()].as_array()?.iter().find(|r| r["minute"] == minute).cloned();
            }
            let of = |i: usize| middle(rows.iter().map(|r| r[i]).collect());
            Some(serde_json::json!({
                "minute": minute,
                "souls": of(0).round(),
                "health": of(1).round(),
                "bullet_resist": (of(2) * 10.0).round() / 10.0,
                "spirit_resist": (of(3) * 10.0).round() / 10.0,
                "players": rows.len(),
            }))
        };
        // The app can only use a hero with all of them.
        if let Some(all) = MINUTES.iter().map(|m| measure(*m)).collect::<Option<Vec<_>>>() {
            heroes.insert(hero.id, all);
        } else {
            println!("{}: not measured at every minute, left out", hero.name);
        }
    }
    let out = serde_json::json!({
        "about": "What each hero usually is as a target: souls, health and resists (percent) of the middle player at that minute, by hero id. Health is the game's own record, resists are the engine's for the items owned. Written by examples/typical_targets.rs.",
        "matches": matches,
        "from": from,
        "to": to,
        "heroes": heroes,
    });
    std::fs::write(file, serde_json::to_string_pretty(&out).unwrap() + "\n").unwrap();
    agree.sort_by(f64::total_cmp);
    let share = |p: f64| agree[((agree.len() - 1) as f64 * p) as usize];
    println!("{matches} matches, {} heroes; the game's health over the engine's: {:.3} {:.3} {:.3}", heroes.len(), share(0.1), share(0.5), share(0.9));
}
