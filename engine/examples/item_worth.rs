//! Takes over from the statistics service what buying each item does to the chance to win, in everyone's 6v6 matches of
//! the last 30 days, and writes engine/data/item-worth.json. Over so many matches the service gives up at busy hours, so
//! the app can't count on an answer when it needs one.
//!
//! Run it about once a month: `cargo run --release -p engine --example item_worth -- <cache dir>`. The day's answer is
//! kept in the cache directory, so a second run asks for nothing.

use std::path::Path;
use std::process::Command;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use engine::data::GameData;
use engine::tiers::WorthRow;
use serde_json::json;

const DAY_S: u64 = 86_400;
const DAYS: u64 = 30;
/// How often the service is asked when it gives up, and how long it is left alone in between.
const TRIES: usize = 10;
const PAUSE: Duration = Duration::from_secs(120);

fn day(at: u64) -> String {
    let out = Command::new("date").args(["-u", "-d", &format!("@{at}"), "+%F"]).output().expect("date");
    String::from_utf8(out.stdout).unwrap().trim().to_string()
}

fn main() {
    let dir = std::env::args().nth(1).expect("a cache directory");
    std::fs::create_dir_all(&dir).unwrap();
    let to = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs() / DAY_S * DAY_S;
    let from = to - DAYS * DAY_S;
    let path = format!("{dir}/{}.json", day(to));
    let url = format!("https://api.deadlock-api.com/v1/analytics/item-wpa-stats?min_unix_timestamp={from}");
    let fetch = format!("curl -sf --compressed --max-time 120 -o '{path}.part' '{url}' && mv '{path}.part' '{path}'");
    for again in 0..TRIES {
        if Path::new(&path).exists() {
            break;
        }
        if again > 0 {
            std::thread::sleep(PAUSE);
        }
        let _ = Command::new("bash").args(["-c", &fetch]).status();
    }
    let Ok(answer) = std::fs::read_to_string(&path) else {
        // The month's other measurements are worth having without this one.
        println!("The service gave no answer: the numbers stay as they were.");
        return;
    };
    let rows: Vec<WorthRow> = serde_json::from_str(&answer).expect("rows of item-wpa-stats");
    let data: GameData = serde_json::from_str(include_str!("../../src-tauri/data/snapshot.json")).unwrap();
    let name = |id: u64| data.items.iter().find(|i| i.id == id && i.in_shop()).map(|i| &i.class_name);
    let mut lines: Vec<String> = rows.iter().filter_map(|r| Some(format!("    \"{}\": [{:.3}, {:.3}, {}]", name(r.item_id)?, r.wpa, r.standard_error, r.purchases))).collect();
    lines.sort();
    let about = "What buying each item does to the chance to win, next to what else its buyer could have bought at that moment: percentage points, their standard error, and the purchases. Over everyone's 6v6 matches between these days. Written by examples/item_worth.rs.";
    let text = format!("{{\n  \"about\": {},\n  \"from\": \"{}\",\n  \"to\": \"{}\",\n  \"items\": {{\n{}\n  }}\n}}\n", json!(about), day(from), day(to), lines.join(",\n"));
    std::fs::write(concat!(env!("CARGO_MANIFEST_DIR"), "/data/item-worth.json"), text).unwrap();
    println!("{} items", lines.len());
}
