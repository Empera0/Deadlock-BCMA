//! Measures what each hero usually is at minutes 10, 20 and 30 of recent high-rank matches, and writes
//! engine/data/typical-heroes.json: the souls, the health and the resists of the middle player, and the build that has
//! the most in common with everyone else's. A minute that too few players of a hero reached stays as it was measured
//! before. Run it about once a month: `cargo run --release -p engine --example typical_heroes -- <cache dir>`. It asks
//! the service for two lists of matches and keeps them in the cache directory, so a second run asks for nothing.

use std::collections::{BTreeMap, BTreeSet};
use std::process::Command;

use engine::build::BuildInput;
use engine::data::GameData;
use engine::{calc, deaths};
use serde_json::{json, Value};

const MINUTES: [u32; 3] = [10, 20, 30];
const MIN_BADGE: u32 = 91;
/// The lists end this many days ago, and hold this many matches each.
const DAYS_AGO: [u64; 2] = [1, 3];
const MATCHES: u32 = 500;
/// A hero needs this many players in the sample at a minute for it to be measured again.
const MIN_PLAYERS: usize = 15;
/// What an ability point counts for next to the souls of the items, when two builds are compared.
const SOULS_PER_POINT: f64 = 300.0;
/// Ability points each tier costs.
const TIER_POINTS: [f64; 3] = [1.0, 2.0, 5.0];

fn num(v: &Value, key: &str) -> f64 {
    v.get(key).and_then(Value::as_f64).unwrap_or(0.0)
}

fn list<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    v.get(key).and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default()
}

/// The matches of one list, from the cache directory or from the service.
fn matches(dir: &str, days_ago: u64, now: u64) -> Vec<Value> {
    let path = format!("{dir}/typical-{days_ago}.json");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|_| {
        let to = now - days_ago * 86_400;
        let url = format!(
            "https://api.deadlock-api.com/v1/matches/metadata?min_average_badge={MIN_BADGE}&min_duration_s=900&game_mode=normal\
             &min_unix_timestamp={}&max_unix_timestamp={to}&order_by=match_id&order_direction=desc&limit={MATCHES}\
             &include_info=true&include_player_items=true\
             &extra_player_columns=player_slot,hero_id,stats.time_stamp_s,stats.net_worth,stats.level,stats.max_health",
            to - 86_400
        );
        let out = Command::new("curl").args(["-sf", "--compressed", "--max-time", "180", &url]).output().expect("curl");
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        std::fs::write(&path, &text).unwrap();
        text
    });
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{path} is not a list of matches: {e}"))
}

/// A match of a list in the shape of a single match's answer, which the engine reads.
fn raw(m: &Value) -> Value {
    let players: Vec<Value> = list(m, "players")
        .iter()
        .map(|p| {
            let column = |key: &str| list(p, key).to_vec();
            let (times, souls, levels, health) = (column("stats_time_stamp_s"), column("stats_net_worth"), column("stats_level"), column("stats_max_health"));
            let stats: Vec<Value> = (0..times.len())
                .map(|i| json!({ "time_stamp_s": times[i], "net_worth": souls.get(i), "level": levels.get(i), "max_health": health.get(i) }))
                .collect();
            json!({ "player_slot": p["player_slot"], "hero_id": p["hero_id"], "items": p["items"], "stats": stats })
        })
        .collect();
    json!({ "match_info": { "players": players } })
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

/// One player at one minute.
struct Player {
    souls: f64,
    health: f64,
    bullet_resist: f64,
    spirit_resist: f64,
    build: BuildInput,
}

/// What a build is made of and what each part is worth: its items at their price, its ability tiers at their points.
fn parts(data: &GameData, b: &BuildInput) -> BTreeMap<String, f64> {
    let items = b.purchases.iter().filter_map(|c| data.item(c)).map(|i| (i.class_name.clone(), i.cost as f64));
    let tiers = b.ability_tiers.iter().enumerate().flat_map(|(i, t)| {
        (0..(*t as usize).min(TIER_POINTS.len())).map(move |tier| (format!("{i}/{tier}"), TIER_POINTS[tier] * SOULS_PER_POINT))
    });
    items.chain(tiers).collect()
}

/// Of the players with about the usual souls, the one whose build has the most in common with everyone's.
fn usual<'a>(data: &GameData, players: &'a [Player]) -> &'a Player {
    let parts: Vec<BTreeMap<String, f64>> = players.iter().map(|p| parts(data, &p.build)).collect();
    let all: Vec<f64> = parts.iter().map(|p| p.values().sum()).collect();
    let alike = |a: usize, b: usize| {
        let shared: f64 = parts[a].iter().filter(|(k, _)| parts[b].contains_key(*k)).map(|(_, v)| v).sum();
        shared / (all[a] + all[b] - shared).max(1.0)
    };
    let mut by_souls: Vec<usize> = (0..players.len()).collect();
    by_souls.sort_by(|a, b| players[*a].souls.total_cmp(&players[*b].souls));
    let quarter = players.len() / 4;
    let best = by_souls[quarter..players.len() - quarter]
        .iter()
        .map(|a| (*a, (0..players.len()).map(|b| alike(*a, b)).sum::<f64>()))
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .unwrap();
    &players[best.0]
}

fn main() {
    let data: GameData = serde_json::from_str(include_str!("../../src-tauri/data/snapshot.json")).unwrap();
    let dir = std::env::args().nth(1).expect("a cache directory");
    std::fs::create_dir_all(&dir).unwrap();
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    let mut seen: BTreeMap<(u64, u32), Vec<Player>> = BTreeMap::new();
    // The game's health over the engine's for the same build: how well the two agree.
    let mut agree = vec![];
    let mut read = BTreeSet::new();
    let (mut from, mut to) = (String::new(), String::new());
    for m in DAYS_AGO.iter().flat_map(|d| matches(&dir, *d, now)) {
        if !read.insert(num(&m, "match_id") as u64) {
            continue;
        }
        let day = m["start_time"].as_str().unwrap_or_default().chars().take(10).collect::<String>();
        from = if from.is_empty() { day.clone() } else { from.min(day.clone()) };
        to = to.max(day);
        let root = raw(&m);
        for p in list(&root["match_info"], "players") {
            let (hero, slot, stats) = (num(p, "hero_id") as u64, num(p, "player_slot") as u32, list(p, "stats"));
            for minute in MINUTES {
                let time = minute * 60;
                let (Some(souls), Some(health)) = (at(stats, "net_worth", time as f64), at(stats, "max_health", time as f64)) else { continue };
                let Some(build) = deaths::build_in_match(&data, &root, slot, time) else { continue };
                let Ok(sheet) = calc::compute(&data, &build) else { continue };
                let stat = |key: &str| sheet.stat(key).unwrap_or(0.0);
                agree.push(health / stat("max_health").max(1.0));
                let player = Player { souls, health, bullet_resist: stat("bullet_resist"), spirit_resist: stat("spirit_resist"), build };
                seen.entry((hero, minute)).or_default().push(player);
            }
        }
    }
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/data/typical-heroes.json");
    let before: Value = std::fs::read_to_string(file).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    let mut heroes: Vec<(u64, Vec<Value>)> = vec![];
    for hero in &data.heroes {
        let measure = |minute: u32| {
            let players = seen.get(&(hero.id, minute)).map(Vec::as_slice).unwrap_or_default();
            if players.len() < MIN_PLAYERS {
                println!("{} at minute {minute}: only {} players, kept as it was", hero.name, players.len());
                return before["heroes"][hero.id.to_string()].as_array()?.iter().find(|r| r["minute"] == minute).cloned();
            }
            let of = |value: fn(&Player) -> f64| middle(players.iter().map(value).collect());
            let usual = usual(&data, players);
            Some(json!({
                "minute": minute,
                "souls": of(|p| p.souls).round(),
                "health": of(|p| p.health).round(),
                "bullet_resist": (of(|p| p.bullet_resist) * 10.0).round() / 10.0,
                "spirit_resist": (of(|p| p.spirit_resist) * 10.0).round() / 10.0,
                "players": players.len(),
                "build": {
                    "souls": usual.souls.round(),
                    "items": usual.build.purchases,
                    "tiers": usual.build.ability_tiers,
                    "imbues": usual.build.imbues,
                },
            }))
        };
        // The app can only use a hero with all of them.
        if let Some(all) = MINUTES.iter().map(|m| measure(*m)).collect::<Option<Vec<_>>>() {
            heroes.push((hero.id, all));
        } else {
            println!("{}: not measured at every minute, left out", hero.name);
        }
    }
    // One line per hero and minute, so that a change is easy to read.
    let rows: Vec<String> = heroes
        .iter()
        .map(|(id, all)| format!("    \"{id}\": [\n{}\n    ]", all.iter().map(|r| format!("      {r}")).collect::<Vec<_>>().join(",\n")))
        .collect();
    let about = "What each hero usually is at minutes 10, 20 and 30 of a high-rank match, by hero id: souls, health and resists (percent) of the middle player, and the build that has the most in common with everyone's. Health is the game's own record, resists are the engine's for the items owned. Written by examples/typical_heroes.rs.";
    let text = format!(
        "{{\n  \"about\": {},\n  \"matches\": {},\n  \"min_average_badge\": {MIN_BADGE},\n  \"from\": \"{from}\",\n  \"to\": \"{to}\",\n  \"heroes\": {{\n{}\n  }}\n}}\n",
        json!(about),
        read.len(),
        rows.join(",\n")
    );
    std::fs::write(file, text).unwrap();
    agree.sort_by(f64::total_cmp);
    let share = |p: f64| agree[((agree.len() - 1) as f64 * p) as usize];
    println!("{} matches, {} heroes; the game's health over the engine's: {:.3} {:.3} {:.3}", read.len(), heroes.len(), share(0.1), share(0.5), share(0.9));
}
