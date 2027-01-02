//! Writes what the engine says about matches, as the app receives it, to one JSON file per match: the match
//! analysis, every player's death study, and for each player's final build the stats, the combo, the advisor, the
//! ability order and the farm report. `builds.json` holds a generated build for every hero against six others,
//! for every role and kind of damage, on the statistics the tests use. `kits.json` holds what the stats and the combo
//! say about every ability and every item. The texts in them are what a translation has to cover:
//! `cargo run --release -p engine --example text_dump -- <out dir> <match metadata json>...`

use engine::master::{self, MasterInput};
use engine::popular::{self, Ally, Enemy, ItemStat, Matchup};
use engine::{advisor, build::BuildInput, calc, combo, data::GameData, deaths, farm, matches, order, replay, suggest};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

/// Runs `work` over the items on every core; the results keep the items' order.
fn each<T: Sync, R: Send>(items: &[T], work: impl Fn(usize, &T) -> R + Sync) -> Vec<R> {
    let next = AtomicUsize::new(0);
    let done = Mutex::new(Vec::with_capacity(items.len()));
    std::thread::scope(|scope| {
        for _ in 0..std::thread::available_parallelism().map_or(4, |n| n.get()) {
            scope.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                let Some(item) = items.get(i) else { break };
                let result = work(i, item);
                done.lock().unwrap().push((i, result));
            });
        }
    });
    let mut done = done.into_inner().unwrap();
    done.sort_by_key(|d| d.0);
    done.into_iter().map(|d| d.1).collect()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let out = &args[1];
    std::fs::create_dir_all(out).unwrap();
    let data: GameData = serde_json::from_str(include_str!("../../src-tauri/data/snapshot.json")).unwrap();
    // The replay study of the engine's test match.
    let fixture = |f: &str| std::fs::read(format!("engine/tests/replay/{f}")).unwrap();
    let text = String::from_utf8(fixture("match.json")).unwrap();
    let hits = replay::decompress(&fixture("hits.ndjson.zst")).unwrap();
    let (notes, kills) = (String::from_utf8(fixture("notes.ndjson")).unwrap(), String::from_utf8(fixture("kills.ndjson")).unwrap());
    let study = replay::study(&data, &text, 6, &hits, &notes, &kills).ok();
    std::fs::write(format!("{out}/replay.json"), serde_json::to_string(&study).unwrap()).unwrap();
    let mut analyses = vec![];
    for path in &args[2..] {
        let text = std::fs::read_to_string(path).unwrap();
        let Ok(report) = matches::parse(&data, &text) else { continue };
        let studied = each(&report.players, |_, p| {
            let deaths = deaths::analyze(&data, &text, p.slot).ok();
            let summary = matches::summarize(&report, p.account_id);
            let mut builds = vec![];
            // The build at a third, two thirds and the end of the match.
            let samples: Vec<&BuildInput> = p.timeline.iter().map(|x| &x.build).collect();
            for b in [samples.get(samples.len() / 3), samples.get(samples.len() * 2 / 3), samples.last()].into_iter().flatten() {
                let b: &BuildInput = b;
                let mut on = b.clone();
                on.active = on.purchases.clone();
                // Every ability, shooting, a heavy melee and every owned item, against an enemy of the match.
                let mut actions = vec![json!({ "kind": "shoot", "seconds": 3 }), json!({ "kind": "melee", "heavy": true }), json!({ "kind": "parry" })];
                actions.extend((0..4).map(|i| json!({ "kind": "ability", "index": i })));
                actions.extend(on.purchases.iter().map(|c| json!({ "kind": "item", "item": c })));
                actions.extend(on.purchases.iter().map(|c| json!({ "kind": "condition", "item": c, "count": 3 })));
                let enemy = report.players.iter().find(|e| e.team != p.team).map(|e| e.build.clone());
                let combo: combo::ComboInput =
                    serde_json::from_value(json!({ "actions": actions, "headshot_rate": 20, "own_health": 50, "enemy": enemy, "zone": { "rift": true, "minute": 25, "own_souls": 30000, "enemy_souls": 36000, "enemy_walker": true } })).unwrap();
                builds.push(json!({
                    "sheet": calc::compute(&data, &on).ok(),
                    "ranked": calc::rank_next(&data, &on, "dps_sustained", true).ok(),
                    "combo": combo::simulate(&data, &on, &combo).ok(),
                    "fight": suggest::fight(&data, &on),
                    "advice": advisor::advise(&data, &on, "hybrid").ok(),
                    "order": order::ability_order(&data, &on).ok(),
                    "farm": farm::farm(&data, &on, 20.0).ok(),
                }));
            }
            (json!({ "slot": p.slot, "deaths": deaths, "summary": summary, "builds": builds }), deaths)
        });
        let id = report.match_id;
        analyses.extend(studied.iter().filter_map(|s| Some((id, s.1.clone()?))));
        let players: Vec<Value> = studied.into_iter().map(|s| s.0).collect();
        let all: Value = json!({ "report": report, "players": players });
        std::fs::write(format!("{out}/{id}.json"), serde_json::to_string(&all).unwrap()).unwrap();
        println!("{id}");
    }
    std::fs::write(format!("{out}/trend.json"), serde_json::to_string(&deaths::trend(&analyses)).unwrap()).unwrap();
    std::fs::write(format!("{out}/builds.json"), serde_json::to_string(&generated(&data)).unwrap()).unwrap();
    std::fs::write(format!("{out}/kits.json"), serde_json::to_string(&kits(&data)).unwrap()).unwrap();
}

/// The texts of an answer under their fields' names, each once: two that differ in their numbers count as the same.
fn texts(v: &Value, field: &str, out: &mut BTreeMap<String, Value>) {
    match v {
        Value::String(s) => {
            let mut shape = format!("{field}: ");
            for c in s.chars() {
                match c {
                    '0'..='9' if shape.ends_with('#') => {}
                    '0'..='9' => shape.push('#'),
                    c => shape.push(c),
                }
            }
            out.entry(shape).or_insert_with(|| json!({ field: s }));
        }
        Value::Array(list) => list.iter().for_each(|x| texts(x, field, out)),
        Value::Object(map) => map.iter().for_each(|(k, x)| texts(x, k, out)),
        _ => {}
    }
}

/// What the stats and the combo say with every hero's abilities, bare and fully upgraded, every item and every
/// condition: what comes up in a match is only a part of it.
fn kits(data: &GameData) -> Vec<Value> {
    let items: Vec<String> = data.items.iter().filter(|i| i.cost > 0).map(|i| i.class_name.clone()).collect();
    let found = each(&data.heroes, |at, hero| {
        let mut out = BTreeMap::new();
        for (i, group) in items.chunks(10).enumerate() {
            let b = BuildInput { hero: hero.class_name.clone(), purchases: group.to_vec(), active: group.to_vec(), ability_tiers: vec![if i % 2 == 0 { 3 } else { 0 }; 4], souls: Some(40_000), ..Default::default() };
            let enemy = json!({ "hero": data.heroes[(at + i + 1) % data.heroes.len()].class_name, "purchases": group, "active": group, "souls": 40_000 });
            let run = |actions: Value| -> Option<combo::ComboResult> {
                let input = json!({ "actions": actions, "headshot_rate": 20, "own_health": 50, "enemy": enemy, "zone": { "rift": true, "minute": 25, "own_souls": 30_000, "enemy_souls": 36_000, "enemy_walker": true, "own_walker": true } });
                combo::simulate(data, &b, &serde_json::from_value(input).unwrap()).ok()
            };
            let Some(bare) = run(json!([])) else { continue };
            let mut actions: Vec<Value> = bare.usable_items.iter().filter(|u| u.condition).map(|u| json!({ "kind": "condition", "item": u.item, "count": 3 })).collect();
            actions.extend([json!({ "kind": "shoot", "seconds": 4 }), json!({ "kind": "melee", "heavy": true }), json!({ "kind": "parry" })]);
            actions.extend((0..4).map(|i| json!({ "kind": "ability", "index": i })));
            actions.extend(bare.usable_items.iter().filter(|u| !u.condition).map(|u| json!({ "kind": "item", "item": u.item })));
            actions.extend(bare.enemy_items.iter().map(|u| json!({ "kind": "enemy_item", "item": u.item })));
            actions.extend((0..4).map(|i| json!({ "kind": "ability", "index": i })));
            texts(&json!({ "sheet": calc::compute(data, &b).ok(), "bare": bare, "combo": run(json!(actions)) }), "", &mut out);
        }
        out
    });
    let mut all = BTreeMap::new();
    for (shape, text) in found.into_iter().flatten() {
        all.entry(shape).or_insert(text);
    }
    all.into_values().collect()
}

/// A generated build for every hero. The statistics are those of one hero, so the builds mean nothing: what counts is
/// that every note, reason and verdict the generator can write comes up.
fn generated(data: &GameData) -> Vec<Value> {
    let stats = |f: &str| -> Vec<ItemStat> { serde_json::from_str(&std::fs::read_to_string(format!("engine/tests/popular/{f}")).unwrap()).unwrap() };
    let (haze, infernus, phases) = (stats("items-haze.json"), stats("items-infernus.json"), stats("phases-haze.json"));
    let lifts = popular::lifts(&data, &stats("items-all.json"), &stats("items-infernus.json"), &stats("items-vs-infernus.json"));
    let matches = 20_000;
    let heroes: Vec<_> = data.heroes.iter().filter_map(|h| popular::popular_build(data, h.id, matches, if h.id % 2 == 0 { &haze } else { &infernus }).map(|b| (h, b))).collect();
    each(&heroes, |i, (me, own)| {
        let others = |from: usize, count: usize| (from..from + count).map(|k| &heroes[(i + 1 + k) % heroes.len()]).collect::<Vec<_>>();
        let (foes, mates) = (others(0, 6), others(6, 5));
        let enemies: Vec<Enemy> = foes.iter().map(|(h, build)| Enemy { hero_id: h.id, build, lifts: &lifts }).collect();
        let allies: Vec<Ally> = mates.iter().map(|(h, build)| Ally { hero_id: h.id, build }).collect();
        let core: Vec<String> = own.core.iter().map(|c| c.item.clone()).collect();
        let bought: Vec<(String, u32)> = data.items.iter().filter(|x| x.cost > 0).skip(i % 7).step_by(7).enumerate().map(|(k, x)| (x.class_name.clone(), 1_500 * k as u32)).collect();
        let scaling: Vec<(u64, f64)> = foes.iter().chain(&mates).step_by(2).map(|(h, _)| (h.id, 6.0)).collect();
        let (focus, damage) = (["auto", "carry", "tempo", "support", "frontline"][i % 5], ["auto", "gun", "spirit", "melee"][i % 4]);
        let input = MasterInput {
            matchup: Matchup {
                my_hero: Some(&me.class_name),
                my_spirit: Some(popular::deals_spirit(data, own)),
                my_gun_pct: popular::gun_pct(data, own),
                my_core: &core,
                allies: &allies,
                enemies: &enemies,
                lane: &[foes[0].0.id, foes[1].0.id],
                ranged: i % 3 != 0,
            },
            hero_id: me.id,
            phase_stats: &phases,
            hero_matches: matches,
            own_build: own,
            focus,
            damage,
            scaling: &scaling,
            bought: &bought,
        };
        master::master_build(data, &input).ok().map(|build| json!({ "build": build, "plan": build.counter }))
    })
    .into_iter()
    .flatten()
    .collect()
}
