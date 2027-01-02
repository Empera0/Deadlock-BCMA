//! Measures how each hero fights, from recent high-rank matches: how much of its damage to enemy heroes is gun damage
//! (bullets and melee), from the damage matrices, and how many of its kills it makes from far away, from where the two
//! stood at each death. Writes engine/data/gun-share.json. Run it about once a month:
//! `cargo run -p engine --example damage_split -- <cache dir> [matches]`. Match answers are kept in the cache
//! directory and the requests are spaced out, so a second run asks the service for nothing it already gave. With 0
//! matches it asks for none and reads what the directory holds.
//! A third argument, hero ids separated by commas, measures only those heroes from matches they played and adds them
//! to the file: for a new hero too rare yet in the general sample.

use std::collections::BTreeMap;
use std::process::Command;

use engine::raw::UNITS_PER_METER;
use serde_json::Value;

const MIN_BADGE: u32 = 91;
const PAUSE_MS: u64 = 400;
/// A hero needs this many players in the sample for its share to be written.
const MIN_PLAYERS: u32 = 15;
/// From here the long-range items work and the close-range ones don't, meters.
const FAR_M: f64 = 15.0;
/// A hero needs this many kills in the sample for its share of far ones to be written.
const MIN_KILLS: u32 = 50;

fn curl(url: &str) -> String {
    let out = Command::new("curl").args(["-s", "--max-time", "120", url]).output().expect("curl");
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let dir = &args[1];
    let wanted: usize = args.get(2).and_then(|n| n.parse().ok()).unwrap_or(200);
    let only: Vec<u64> = args.get(3).map(|a| a.split(',').filter_map(|n| n.trim().parse().ok()).collect()).unwrap_or_default();
    let filter = if only.is_empty() { String::new() } else { format!("&hero_ids={}", args[3]) };
    std::fs::create_dir_all(dir).unwrap();
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    let ids: Vec<u64> = if wanted == 0 {
        let files = std::fs::read_dir(dir).unwrap().filter_map(|f| f.ok()?.file_name().into_string().ok());
        files.filter_map(|f| f.strip_suffix(".json")?.parse().ok()).collect()
    } else {
        let list = curl(&format!(
            "https://api.deadlock-api.com/v1/matches/metadata?min_unix_timestamp={}&min_average_badge={MIN_BADGE}&min_duration_s=1200&limit={wanted}{filter}",
            now - 3 * 86_400
        ));
        serde_json::from_str::<Vec<Value>>(&list).unwrap().iter().filter_map(|m| m.get("match_id")?.as_u64()).collect()
    };
    // hero id -> (gun damage, all damage, players)
    let mut totals: BTreeMap<u64, (f64, f64, u32)> = BTreeMap::new();
    // hero id -> (kills from far away, all kills)
    let mut kills: BTreeMap<u64, (u32, u32)> = BTreeMap::new();
    let mut read = 0;
    for id in ids {
        let path = format!("{dir}/{id}.json");
        let json = match std::fs::read_to_string(&path) {
            Ok(s) => s,
            Err(_) => {
                std::thread::sleep(std::time::Duration::from_millis(PAUSE_MS));
                let s = curl(&format!("https://api.deadlock-api.com/v1/matches/{id}/metadata"));
                std::fs::write(&path, &s).unwrap();
                s
            }
        };
        let Ok(root) = serde_json::from_str::<Value>(&json) else { continue };
        let Some(info) = root.get("match_info") else { continue };
        let players = info.get("players").and_then(Value::as_array).cloned().unwrap_or_default();
        let slot = |p: &Value| p.get("player_slot").and_then(Value::as_u64).unwrap_or(0);
        let team_of: BTreeMap<u64, (u64, String)> = players
            .iter()
            .map(|p| (slot(p), (p.get("hero_id").and_then(Value::as_u64).unwrap_or(0), p.get("team").map(|t| t.to_string()).unwrap_or_default())))
            .collect();
        for p in &players {
            for death in p.get("death_details").and_then(Value::as_array).into_iter().flatten() {
                let Some((hero, team)) = death.get("killer_player_slot").and_then(Value::as_u64).and_then(|s| team_of.get(&s)) else { continue };
                let place = |key: &str| -> Option<[f64; 3]> {
                    let at = death.get(key)?;
                    Some([at.get("x")?.as_f64()?, at.get("y")?.as_f64()?, at.get("z")?.as_f64()?])
                };
                let (Some(a), Some(b)) = (place("death_pos"), place("killer_pos")) else { continue };
                if team_of.get(&slot(p)).is_some_and(|t| &t.1 != team) {
                    let meters = (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>().sqrt() / UNITS_PER_METER;
                    let k = kills.entry(*hero).or_default();
                    k.0 += (meters > FAR_M) as u32;
                    k.1 += 1;
                }
            }
        }
        let Some(matrix) = info.get("damage_matrix") else { continue };
        let names = matrix.pointer("/source_details/source_name").and_then(Value::as_array).cloned().unwrap_or_default();
        let types = matrix.pointer("/source_details/stat_type").and_then(Value::as_array).cloned().unwrap_or_default();
        let mut per: BTreeMap<u64, (f64, f64)> = BTreeMap::new();
        for dealer in matrix.get("damage_dealers").and_then(Value::as_array).into_iter().flatten() {
            let from = dealer.get("dealer_player_slot").and_then(Value::as_u64).unwrap_or(99);
            let Some((hero, team)) = team_of.get(&from) else { continue };
            for source in dealer.get("damage_sources").and_then(Value::as_array).into_iter().flatten() {
                let index = source.get("source_details_index").and_then(Value::as_u64).unwrap_or(0) as usize;
                let name = names.get(index).and_then(Value::as_str).unwrap_or("");
                // The matrix sums each dealer's damage by kind in rows of their own: Bullet (every bullet, also from
                // abilities such as Haze's Fixation and Bullet Dance), Melee, Ability (spirit) and Misc (pure).
                // Resists work by kind, so these rows are what counts; the detailed rows name the source.
                if types.get(index).and_then(Value::as_u64) != Some(0) || !["Ability", "Bullet", "Melee"].contains(&name) {
                    continue;
                }
                let gun = name != "Ability";
                for target in source.get("damage_to_players").and_then(Value::as_array).into_iter().flatten() {
                    let to = target.get("target_player_slot").and_then(Value::as_u64).unwrap_or(99);
                    // Only damage to enemy heroes.
                    if team_of.get(&to).is_none_or(|t| &t.1 == team) {
                        continue;
                    }
                    let amount = target.get("damage").and_then(Value::as_array).and_then(|d| d.last()).and_then(Value::as_f64).unwrap_or(0.0);
                    let e = per.entry(*hero).or_default();
                    e.1 += amount;
                    if gun {
                        e.0 += amount;
                    }
                }
            }
        }
        if per.is_empty() {
            continue;
        }
        read += 1;
        for (hero, (gun, all)) in per {
            let t = totals.entry(hero).or_default();
            t.0 += gun;
            t.1 += all;
            t.2 += 1;
        }
    }
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/data/gun-share.json");
    let pct = |part: f64, all: f64| (part / all.max(1.0) * 1000.0).round() / 10.0;
    let (far, all) = kills.values().fold((0, 0), |sum, k| (sum.0 + k.0, sum.1 + k.1));
    // Heroes measured on their own are added to the general sample, which keeps its size.
    let (mut shares, mut far_shares, far_all, sample): (BTreeMap<String, f64>, BTreeMap<String, f64>, f64, u64) = if only.is_empty() {
        (BTreeMap::new(), BTreeMap::new(), pct(far as f64, all as f64), read)
    } else {
        let old: Value = serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
        let heroes = |key: &str| serde_json::from_value(old[key].clone()).unwrap();
        (heroes("gun_pct"), heroes("far_pct"), old["far_pct_all"].as_f64().unwrap(), old["matches"].as_u64().unwrap_or(0))
    };
    let asked = |hero: &u64| only.is_empty() || only.contains(hero);
    shares.extend(totals.iter().filter(|(hero, t)| asked(hero) && t.2 >= MIN_PLAYERS && t.1 > 0.0).map(|(hero, t)| (hero.to_string(), pct(t.0, t.1))));
    far_shares.extend(kills.iter().filter(|(hero, k)| asked(hero) && k.1 >= MIN_KILLS).map(|(hero, k)| (hero.to_string(), pct(k.0 as f64, k.1 as f64))));
    let out = serde_json::json!({
        "about": "How each hero fights, percent, by hero id. gun_pct: the share of its damage to enemy heroes that is bullet or melee damage (the rest is spirit damage). far_pct: the share of its kills made from more than 15 m away (far_pct_all: of every hero's). Written by examples/damage_split.rs.",
        "matches": sample,
        "min_average_badge": MIN_BADGE,
        "measured_at": now,
        "gun_pct": shares,
        "far_pct": far_shares,
        "far_pct_all": far_all,
    });
    std::fs::write(file, serde_json::to_string_pretty(&out).unwrap() + "\n").unwrap();
    println!("{read} matches, {} heroes", shares.len());
}
