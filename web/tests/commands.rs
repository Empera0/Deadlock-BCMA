//! Every command gives the same answer in a browser, where it runs again and again until it has what it needs, as on a
//! host that gets things as they are asked. The statistics service is imitated: made-up numbers, real match files.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{LazyLock, Mutex};

use backend::host::{match_path, Answer, Failure, Host};
use backend::service::SERVICE;
use backend::{Backend, COMMANDS};
use engine::data::GameData;
use serde_json::{json, Value};
use web::page::{Page, Run};

const SNAPSHOT: &str = include_str!("../../src-tauri/data/snapshot.json");
static DATA: LazyLock<GameData> = LazyLock::new(|| serde_json::from_str(SNAPSHOT).unwrap());

/// A match as Valve packs it.
const MATCH: u64 = 124_883_102;
const MATCH_FILE: &[u8] = include_bytes!("../../engine/tests/cached-meta/124883102_846075101.meta.bz2");
/// A match kept from an earlier visit, and what was read from its replay.
const KEPT: u64 = 1;
const KEPT_SLOT: u32 = 6;
const KEPT_MATCH: &str = include_str!("../../engine/tests/replay/match.json");
const REPLAYS: [(&str, &[u8]); 3] = [
    (engine::replay::QUERY_HITS, include_bytes!("../../engine/tests/replay/hits.ndjson.zst")),
    (engine::replay::QUERY_NOTES, include_bytes!("../../engine/tests/replay/notes.ndjson")),
    (engine::replay::QUERY_KILLS, include_bytes!("../../engine/tests/replay/kills.ndjson")),
];
const ACCOUNT: u64 = 1_000;
const DAY: u64 = 86_400;
const NOW: u64 = 1_796_000_000;

fn param<'a>(url: &'a str, name: &str) -> Option<&'a str> {
    url.split_once('?')?.1.split('&').find_map(|p| p.strip_prefix(name)?.strip_prefix('='))
}

/// A number that looks random but is the same every time.
fn made_up(seed: &[u64], most: u64) -> u64 {
    seed.iter().fold(1_469_598_103_934_665_603, |h: u64, n| (h ^ (n + 1)).wrapping_mul(1_099_511_628_211)).rotate_left(23) % most
}

/// What the statistics service would answer.
fn service(url: &str) -> Answer {
    let data = &*DATA;
    let of: u64 = param(url, "hero_id").or(param(url, "enemy_hero_ids")).and_then(|x| x.parse().ok()).unwrap_or(0);
    let played = |seed: &[u64]| {
        let matches = 3_000 + made_up(seed, 4_000);
        (matches, matches * (40 + made_up(seed, 20)) / 100)
    };
    let path = url.strip_prefix(SERVICE).unwrap().split('?').next().unwrap();
    // Street Brawl isn't ranked.
    if param(url, "game_mode") == Some("street_brawl") && url.contains("_average_badge=") {
        return Err(Failure::Status(400));
    }
    let rows = match path {
        "/analytics/hero-stats" => data
            .heroes
            .iter()
            .map(|h| {
                let (matches, wins) = played(&[h.id, url.len() as u64]);
                json!({ "hero_id": h.id, "matches": matches, "wins": wins, "total_kills": matches * 7, "total_deaths": matches * 6, "total_assists": matches * 12,
                    "total_net_worth": matches * 40_000, "total_player_damage": matches * 30_000, "total_last_hits": matches * 150, "total_shots_hit": matches * 900, "total_shots_missed": matches * 1_100 })
            })
            .collect(),
        "/analytics/item-stats" => {
            let buckets: Vec<Option<u64>> = match param(url, "bucket") {
                Some("net_worth_by_1000") => (0..45).map(|n| Some(n * 1_000)).collect(),
                Some(_) => (0..40).map(Some).collect(),
                None => vec![None],
            };
            data.items
                .iter()
                .flat_map(|i| {
                    buckets.iter().map(move |bucket| {
                        let (matches, wins) = played(&[i.id, of, bucket.unwrap_or(0)]);
                        json!({ "item_id": i.id, "bucket": bucket, "matches": matches, "wins": wins, "losses": matches - wins, "avg_buy_time_s": made_up(&[i.id], 2_000) as f64, "sold": matches / 10 })
                    })
                })
                .collect()
        }
        "/analytics/item-wpa-stats" => data
            .items
            .iter()
            .map(|i| json!({ "item_id": i.id, "bucket": 0, "wpa": made_up(&[i.id, of], 600) as f64 / 100.0 - 3.0, "standard_error": 0.2, "grade": "unclear", "purchases": 9_000 }))
            .collect(),
        "/analytics/hero-counter-stats" | "/analytics/hero-synergy-stats" => data
            .heroes
            .iter()
            .flat_map(|a| data.heroes.iter().filter(|b| b.id != a.id).map(|b| (a.id, b.id)).collect::<Vec<_>>())
            .map(|(a, b)| {
                let (matches, wins) = played(&[a, b]);
                json!({ "hero_id": a, "enemy_hero_id": b, "hero_id1": a, "hero_id2": b, "wins": wins, "matches_played": matches })
            })
            .collect(),
        "/analytics/hero-ban-stats" => data.heroes.iter().map(|h| json!({ "hero_id": h.id, "bucket": 0, "bans": made_up(&[h.id], 900) })).collect(),
        "/analytics/ability-order-stats" => {
            let abilities: Vec<u64> = data.heroes.iter().find(|h| h.id == of).unwrap().abilities.iter().take(4).map(|a| a.id).collect();
            // Street Brawl has nothing to unlock.
            let times = if param(url, "game_mode").is_some() { 3 } else { 4 };
            vec![json!({ "abilities": abilities.repeat(times), "matches": 900, "wins": 500 })]
        }
        "/analytics/hero-build-stats" => (1..40)
            .map(|id| {
                let (matches, wins) = played(&[id, 7]);
                json!({ "hero_id": param(url, "hero_ids").unwrap().parse::<u64>().unwrap(), "hero_build_id": id, "matches": matches, "wins": wins, "losses": matches - wins, "players": matches / 4 })
            })
            .collect(),
        "/builds" => {
            let id: u64 = param(url, "build_id").and_then(|x| x.parse().ok()).unwrap_or(3);
            // One of the builds shown first is gone.
            if id == GONE_BUILD { vec![] } else { vec![game_build(id)] }
        }
        "/players/hero-stats" => data
            .heroes
            .iter()
            .take(6)
            .map(|h| {
                json!({ "account_id": ACCOUNT, "hero_id": h.id, "matches_played": 40 + h.id, "last_played": NOW - DAY, "time_played": 90_000, "wins": 25, "kills": 300, "deaths": 200, "assists": 400,
                    "total_player_damage": 900_000, "networth_per_min": 1_100.0, "last_hits_per_min": 5.0, "accuracy": 0.5 })
            })
            .collect(),
        "/matches/metadata" if url.contains("match_ids=") => vec![],
        "/matches/metadata" => {
            let players: Vec<Value> = data.heroes.iter().map(|h| json!({ "hero_id": h.id, "player_slot": 1, "assigned_lane": 1 })).collect();
            vec![json!({ "match_id": MATCH, "players": players })]
        }
        "/players/steam" | "/players/rank" => vec![],
        "/patches" => vec![json!({ "title": "11-20-2026 Update" }), json!({ "title": "10-30-2026 Update" })],
        "/assets/client-versions" => return Ok(json!([data.client_version.unwrap()]).to_string().into_bytes()),
        _ if path == format!("/matches/{MATCH}/metadata/raw") => return Ok(MATCH_FILE.to_vec()),
        _ if path == format!("/matches/{MATCH}/salts") => return Ok(json!({ "metadata_salt": 1, "replay_salt": 2 }).to_string().into_bytes()),
        _ if path == format!("/players/{ACCOUNT}/rank") => return Ok(json!({ "badge": 63 }).to_string().into_bytes()),
        _ if path == format!("/players/{}/match-history", account()) => (0..30)
            .map(|n| {
                // The newest one is the match at hand, the others can't be read.
                let id = if n == 0 { MATCH } else { 7_000 - n };
                json!({ "account_id": account(), "match_id": id, "hero_id": hero(), "start_time": NOW - 3_000 * (n + 1), "game_mode": 1, "match_mode": 1, "player_team": 0, "abandoned_time_s": 0,
                    "player_kills": 5, "player_deaths": 6, "player_assists": 7, "net_worth": 40_000, "last_hits": 120, "denies": 3, "hero_level": 30, "match_duration_s": 2_000, "match_result": n % 2 })
            })
            .collect(),
        _ => return Err(Failure::Status(404)),
    };
    Ok(Value::from(rows).to_string().into_bytes())
}

/// An in-game build of Haze that the service no longer has.
const GONE_BUILD: u64 = 5;

/// An in-game build of Haze as the service gives it.
fn game_build(id: u64) -> Value {
    let data = &*DATA;
    let haze = data.heroes.iter().find(|h| h.name == "Haze").unwrap();
    let mods: Vec<Value> = data.items.iter().filter(|i| i.cost == 1_600 + 1_600 * (id % 2) as u32).take(9).map(|i| json!({ "ability_id": i.id, "annotation": "Good early", "sell_priority": 0 })).collect();
    let order: Vec<Value> = [1, 2, 5].iter().flat_map(|cost| haze.abilities.iter().take(4).map(move |a| json!({ "ability_id": a.id, "currency_type": 1, "delta": -cost }))).collect();
    json!({ "hero_build": { "hero_id": haze.id, "hero_build_id": id, "author_account_id": 1, "version": 3, "name": format!("Build {id}"), "description": "", "last_updated_timestamp": NOW - DAY,
        "details": { "mod_categories": [{ "name": "#Citadel_HeroBuilds_EarlyGame", "description": null, "optional": null, "mods": mods }], "ability_order": { "currency_changes": order } } } })
}

/// A player of the match, by their slot.
const SLOT: u32 = 1;
static PLAYER: LazyLock<Value> = LazyLock::new(|| {
    let whole: Value = serde_json::from_str(&engine::cached_meta::metadata_json(MATCH_FILE).unwrap()).unwrap();
    whole["match_info"]["players"].as_array().unwrap().iter().find(|p| p["player_slot"] == SLOT).unwrap().clone()
});
fn account() -> u64 {
    PLAYER["account_id"].as_u64().unwrap()
}
fn hero() -> u64 {
    PLAYER["hero_id"].as_u64().unwrap()
}

/// A host that gets things as they are asked and keeps its files in memory.
#[derive(Default)]
struct Plain {
    files: Mutex<BTreeMap<String, String>>,
    asked: Mutex<BTreeSet<String>>,
    /// An address the service gives up on.
    stuck: String,
}

impl Host for Plain {
    fn now(&self) -> u64 {
        NOW
    }
    fn read(&self, path: &str) -> Option<String> {
        self.files.lock().unwrap().get(path).cloned()
    }
    fn write(&self, path: &str, text: &str) -> Result<(), String> {
        self.files.lock().unwrap().insert(path.into(), text.into());
        Ok(())
    }
    fn remove(&self, path: &str) -> Result<(), String> {
        self.files.lock().unwrap().remove(path);
        Ok(())
    }
    fn list(&self, folder: &str) -> Vec<String> {
        self.files.lock().unwrap().keys().filter_map(|p| p.strip_prefix(folder)?.strip_prefix('/')).map(String::from).collect()
    }
    fn age(&self, path: &str) -> Option<u64> {
        self.files.lock().unwrap().get(path).map(|_| 0)
    }
    fn get(&self, url: &str) -> Answer {
        self.asked.lock().unwrap().insert(url.into());
        if url == self.stuck { Err(Failure::Status(504)) } else { service(url) }
    }
    fn match_json(&self, match_id: u64) -> Result<String, String> {
        if let Some(json) = self.read(&match_path(match_id)) {
            return Ok(json);
        }
        let file = self.get(&format!("{SERVICE}/matches/{match_id}/metadata/raw")).map_err(|_| "Match not found. Very recent matches can take a while to become available.")?;
        let json = engine::cached_meta::metadata_json(&file)?;
        self.write(&match_path(match_id), &json)?;
        Ok(json)
    }
    fn query_replay(&self, _: u64, queries: &[&str]) -> Vec<Result<Vec<u8>, String>> {
        queries.iter().map(|query| Ok(replay_answer(query))).collect()
    }
}

fn replay_answer(query: &str) -> Vec<u8> {
    const ZSTD: [u8; 4] = [0x28, 0xb5, 0x2f, 0xfd];
    let file = REPLAYS.iter().find(|(q, _)| *q == query).unwrap().1;
    if file.starts_with(&ZSTD) { file.to_vec() } else { ruzstd::encoding::compress_to_vec(file, ruzstd::encoding::CompressionLevel::Uncompressed) }
}

/// A browser: the page, its storage, and what it got from the web.
struct Browser {
    page: Page,
    backend: Backend,
    storage: BTreeMap<String, String>,
    asked: BTreeSet<String>,
    /// An address the service gives up on.
    stuck: String,
    commands: u32,
}

impl Browser {
    fn open() -> Browser {
        let mut storage = BTreeMap::from([(match_path(KEPT), KEPT_MATCH.to_string())]);
        let page = Page::new(storage.keys().map(|path| (path.clone(), NOW - DAY)).collect());
        let Run::Done(backend, files) = page.run(0, NOW, || Backend::new(Box::new(page.clone()), SNAPSHOT)) else { panic!("a first visit misses nothing") };
        storage.extend(files.into_iter().filter_map(|(path, text)| Some((path, text?))));
        Browser { page, backend, storage, asked: BTreeSet::new(), stuck: String::new(), commands: 0 }
    }

    /// Runs a command the way src/web/worker.ts does, and says how many runs it took.
    fn call(&mut self, name: &str, args: &Value) -> (Result<String, String>, usize) {
        self.commands += 1;
        for runs in 1..40 {
            match self.page.run(self.commands, NOW, || self.backend.call(name, &args.to_string())) {
                Run::Done(answer, files) => {
                    for (path, text) in files {
                        match text {
                            Some(text) => self.storage.insert(path, text),
                            None => self.storage.remove(&path),
                        };
                    }
                    return (answer, runs);
                }
                Run::Misses(questions) => {
                    for q in questions {
                        let (kind, what) = q.split_at(1);
                        let answer = match kind {
                            "F" => self.storage.get(what).map(|text| text.clone().into_bytes()).ok_or(Failure::Status(404)),
                            "U" => {
                                self.asked.insert(what.into());
                                if what == self.stuck { Err(Failure::Hidden("Failed to fetch".into())) } else { service(what) }
                            }
                            _ => Ok(replay_answer(what.split_once(' ').unwrap().1)),
                        };
                        self.page.give(self.commands, q, answer);
                    }
                }
            }
        }
        panic!("{name} never finished");
    }
}

/// Every command with arguments that make it do its whole work.
fn everything() -> Vec<(&'static str, Value)> {
    let data = &*DATA;
    let class = |name: &str| data.heroes.iter().find(|h| h.name == name).unwrap().class_name.clone();
    let id = |name: &str| data.heroes.iter().find(|h| h.name == name).unwrap().id;
    let item = |name: &str| data.items.iter().find(|i| i.name == name).unwrap().class_name.clone();
    let items: Vec<&str> = data.items.iter().filter(|i| i.cost == 1_600).take(5).map(|i| i.class_name.as_str()).collect();
    let build = json!({ "hero": class("Infernus"), "purchases": items, "souls": 20_000, "ability_tiers": [2, 1, 1, 0] });
    let account = account().to_string();
    let ranks = json!({ "badge": 61, "maxBadge": 66 });
    let with = |more: Value| {
        let mut all = ranks.as_object().unwrap().clone();
        all.extend(more.as_object().unwrap().clone());
        Value::from(all)
    };
    let one = json!({ "matchId": MATCH, "slot": SLOT });
    vec![
        ("get_data", json!(null)),
        ("refresh_data", json!({ "force": false })),
        ("patch_notes", json!({})),
        ("compute", json!({ "build": build })),
        ("rank_next", json!({ "build": build, "metric": "dps_sustained", "conditional": false })),
        ("advise_build", json!({ "build": build, "style": "gun" })),
        ("simulate_combo", json!({ "build": build, "combo": { "actions": [{ "kind": "ability", "index": 0 }] } })),
        ("combo_kills", json!({ "build": build, "combo": { "actions": [{ "kind": "ability", "index": 0 }, { "kind": "shoot", "seconds": 4.0 }] }, "closers": true })),
        ("build_threats", json!({ "build": build, "savers": true })),
        ("power_curve", json!({ "builds": [build] })),
        ("farm_report", json!({ "build": build, "minute": 10 })),
        ("rift_comeback", json!({ "minute": 20, "ownSouls": 100_000, "enemySouls": 130_000 })),
        ("ability_order", json!({ "build": build })),
        ("save_build", json!({ "name": "Mine / best", "build": build })),
        ("list_builds", json!(null)),
        ("load_build", json!({ "name": "Mine / best" })),
        ("fetch_match", json!({ "matchId": MATCH })),
        ("suggest_builds", json!({ "build": build, "styles": ["gun"] })),
        ("backup", json!({ "settings": { "theme": "dark" }, "includeMatches": true })),
        ("import_backup", json!({ "content": json!({ "app": "deadlock-bcma", "version": 1, "exported_at": 1, "settings": {}, "builds": { "Old": build, "../no": build } }).to_string() })),
        ("delete_build", json!({ "name": "Mine / best" })),
        ("popular_build", json!({ "heroId": id("Haze") })),
        (
            "master_build",
            json!({ "myHero": class("Infernus"), "allies": [id("Seven")], "enemies": [id("Haze"), id("Wraith")], "lane": [id("Haze")], "focus": "", "damage": "", "bought": null, "minBadge": 91 }),
        ),
        ("hero_tiers", with(json!({ "mode": "normal" }))),
        ("hero_page", with(json!({ "mode": "normal", "heroId": id("Haze") }))),
        ("hero_counters", with(json!({ "mode": "normal", "heroId": id("Haze") }))),
        ("item_tiers", with(json!({ "mode": "normal", "heroId": null }))),
        ("item_worth", with(json!({ "heroId": null }))),
        ("item_worth", json!({ "badge": 0, "maxBadge": null, "heroId": null })),
        ("item_effects", json!({ "mode": "normal", "heroId": null })),
        ("item_heroes", json!({ "mode": "normal", "item": item("Restorative Shot") })),
        ("game_builds", with(json!({ "heroId": id("Haze"), "search": "" }))),
        ("game_builds", with(json!({ "heroId": id("Haze"), "search": "Ünlü build 1" }))),
        ("game_builds", with(json!({ "heroId": id("Haze"), "search": "7" }))),
        ("game_build_study", with(json!({ "heroId": id("Haze"), "buildId": 7 }))),
        ("meta_shift", with(json!({ "mode": "normal", "patch": null }))),
        ("my_heroes", with(json!({ "mode": "normal", "accountId": ACCOUNT.to_string() }))),
        ("hero_tiers", with(json!({ "mode": "street_brawl" }))),
        ("hero_page", with(json!({ "mode": "street_brawl", "heroId": id("Haze") }))),
        ("hero_counters", with(json!({ "mode": "street_brawl", "heroId": id("Haze") }))),
        ("item_tiers", with(json!({ "mode": "street_brawl", "heroId": null }))),
        ("item_effects", json!({ "mode": "street_brawl", "heroId": id("Haze") })),
        ("meta_shift", with(json!({ "mode": "street_brawl", "patch": null }))),
        ("my_heroes", with(json!({ "mode": "street_brawl", "accountId": ACCOUNT.to_string() }))),
        ("brawl_guide", json!({ "heroId": id("Haze") })),
        ("hero_fits", with(json!({ "accountId": ACCOUNT.to_string() }))),
        ("played_heroes", json!({ "accountId": ACCOUNT.to_string() })),
        ("lane_note", with(json!({ "heroId": id("Haze"), "lane": [id("Wraith"), id("Lash")] }))),
        ("draft_picks", with(json!({ "allies": [id("Seven")], "enemies": [id("Haze")], "lane": [], "banned": [], "accountId": ACCOUNT.to_string() }))),
        ("match_review", one.clone()),
        ("top_habits", one.clone()),
        ("hero_average", one.clone()),
        ("item_timing", one.clone()),
        ("item_payoff", one.clone()),
        ("match_order", one.clone()),
        ("death_analysis", one),
        ("replay_study", json!({ "matchId": KEPT, "slot": KEPT_SLOT })),
        ("share_match", json!({ "matchId": MATCH })),
        ("open_to_others", json!({ "matchId": MATCH })),
        ("share_history", json!({ "accountId": account })),
        ("scout_lobby", json!({ "players": [{ "account_id": ACCOUNT, "hero": id("Haze"), "ally": true, "lane": 1 }] })),
        ("match_history", json!({ "accountId": account })),
        ("session_report", json!({ "accountId": account, "utcOffsetS": 3_600 })),
        ("year_report", json!({ "accountId": account, "year": null, "utcOffsetS": 3_600 })),
        ("growth", json!({ "accountId": account })),
        ("recent_review", json!({ "accountId": account, "count": 10, "hero": null, "against": "top" })),
        ("own_items", json!({ "accountId": ACCOUNT.to_string(), "hero": null, "against": "own" })),
        ("own_items", json!({ "accountId": ACCOUNT.to_string(), "hero": 15, "against": "top" })),
        ("hero_note", json!({ "accountId": account, "heroId": hero() })),
        ("lesson_habits", json!({ "accountId": account, "except": 1 })),
        ("death_trend", json!({ "accountId": account, "count": 10, "hero": null })),
    ]
}

#[test]
fn every_command_answers_the_same_in_a_browser() {
    let plain = Plain::default();
    plain.write(&match_path(KEPT), KEPT_MATCH).unwrap();
    let plain = Backend::new(Box::new(plain), SNAPSHOT);
    let mut browser = Browser::open();
    let mut tried = BTreeSet::new();
    for (name, args) in everything() {
        tried.insert(name);
        let here = plain.call(name, &args.to_string());
        let (there, runs) = browser.call(name, &args);
        assert_eq!(here, there, "{name}");
        // A browser that keeps discovering what it misses one by one is slow: each run is a wait for the web.
        assert!(runs <= 6, "{name} took {runs} runs");
        // A command that can't do its work here is not tested.
        if !matches!(name, "share_history") {
            assert!(here.is_ok(), "{name}: {here:?}");
        }
    }
    assert_eq!(tried, COMMANDS.iter().copied().collect(), "a command without a test, or a test without its command");
}

#[test]
fn a_question_the_service_gives_up_on_is_asked_another_way() {
    let args = json!({ "badge": 61, "maxBadge": null, "heroId": null });
    let mut browser = Browser::open();
    let (answer, _) = browser.call("item_worth", &args);
    assert!(answer.is_ok(), "{answer:?}");
    let stuck = browser.asked.pop_first().unwrap();

    let plain = Backend::new(Box::new(Plain { stuck: stuck.clone(), ..Default::default() }), SNAPSHOT);
    assert_eq!(plain.call("item_worth", &args.to_string()), answer);
    let mut browser = Browser { stuck: stuck.clone(), ..Browser::open() };
    assert_eq!(browser.call("item_worth", &args).0, answer);
    assert_eq!(browser.asked.len(), 2, "{:?}", browser.asked);
    assert!(browser.asked.contains(&stuck));
}

#[test]
fn what_is_kept_is_not_asked_for_again() {
    // These ask anew each time: whether there is a new version or a new match, and the service's share of a match.
    let fresh = ["refresh_data", "match_history", "session_report", "share_match", "open_to_others", "share_history", "scout_lobby", "recent_review", "death_trend"];
    let mut browser = Browser::open();
    let all: Vec<_> = everything().into_iter().filter(|(name, _)| !fresh.contains(name)).collect();
    for (name, args) in &all {
        browser.call(name, args).0.unwrap();
    }
    browser.asked.clear();
    for (name, args) in &all {
        browser.call(name, args).0.unwrap();
    }
    // A match that couldn't be read may be there by now.
    browser.asked.retain(|url| service(url).is_ok());
    assert_eq!(browser.asked, BTreeSet::new());
}
