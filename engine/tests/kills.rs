use engine::build::{resolve, BuildInput, Target};
use engine::combo::{self, Action, ComboInput};
use engine::data::GameData;
use engine::{calc, kills};

fn data() -> GameData {
    serde_json::from_str(include_str!("../../src-tauri/data/snapshot.json")).unwrap()
}

fn class_of(d: &GameData, name: &str) -> String {
    d.items.iter().find(|i| i.name == name).unwrap_or_else(|| panic!("{name} missing")).class_name.clone()
}

fn hero(d: &GameData, name: &str) -> String {
    d.heroes.iter().find(|h| h.name == name).unwrap().class_name.clone()
}

/// Every ability once, then shooting.
fn full_kit(seconds: f64) -> ComboInput {
    let mut actions: Vec<Action> = (0..4).map(|index| Action::Ability { index, duration: None, hits: None }).collect();
    actions.push(Action::Shoot { seconds });
    ComboInput { actions, ..Default::default() }
}

fn infernus(d: &GameData) -> BuildInput {
    let items = ["Extra Charge", "Mystic Burst", "Improved Spirit", "Suppressor", "Mystic Vulnerability", "Toxic Bullets", "Improved Burst", "Spirit Shredder", "Escalating Exposure", "Boundless Spirit"];
    BuildInput { hero: hero(d, "Infernus"), purchases: items.iter().filter(|n| d.items.iter().any(|i| i.name == **n)).map(|n| class_of(d, n)).collect(), ..Default::default() }
}

#[test]
fn every_hero_is_hit_at_three_minutes_by_what_the_build_has_by_then() {
    let d = data();
    let b = infernus(&d);
    let chart = kills::chart(&d, &b, &full_kit(3.0), false).unwrap();
    assert_eq!(chart.stages.iter().map(|s| s.minute).collect::<Vec<_>>(), [10, 20, 30]);
    assert!(chart.heroes.len() >= 38, "{}", chart.heroes.len());
    // No hero is measured in part: it would be missing here.
    let measured: serde_json::Value = serde_json::from_str(include_str!("../data/typical-heroes.json")).unwrap();
    assert_eq!(chart.heroes.len(), measured["heroes"].as_object().unwrap().len());
    for (i, s) in chart.stages.iter().enumerate() {
        // The build as far as the souls carry it, and no further.
        let stage = BuildInput { souls: Some(s.souls), ability_tiers: s.tiers.clone(), ..b.clone() };
        let steps = resolve(&d, &stage).steps;
        let bought = steps.iter().take_while(|x| x.total_spent <= s.souls).count();
        let then = BuildInput { purchases: b.purchases[..bought].to_vec(), ..stage };
        assert_eq!(s.items, resolve(&d, &then).owned.iter().map(|i| i.name.clone()).collect::<Vec<_>>());
        let sheet = calc::compute(&d, &then).unwrap();
        assert!(sheet.ability_points_used <= sheet.ability_points && sheet.ability_points_used > 0, "{} of {}", sheet.ability_points_used, sheet.ability_points);
        assert_eq!(s.kills, chart.heroes.iter().filter(|h| h.cells[i].kill_time.is_some()).count());
        for h in &chart.heroes {
            let c = &h.cells[i];
            assert_eq!(c.kill_time.is_some(), c.left == 0.0, "{}", h.name);
            // The same as the combo screen says with the target typed in.
            let target = Target { health: c.health, bullet_resist: c.bullet_resist, spirit_resist: c.spirit_resist };
            let r = combo::simulate(&d, &BuildInput { target, ..then.clone() }, &full_kit(3.0)).unwrap();
            assert_eq!(r.kill_time, c.kill_time, "{} at {}", h.name, s.minute);
        }
    }
    // More items, more souls: what is left of a hero's health shrinks or stays hidden behind its own growth, but the
    // build's items only grow.
    assert!(chart.stages[0].items.len() < chart.stages[2].items.len());
}

#[test]
fn the_item_named_finishes_the_hero() {
    let d = data();
    let b = infernus(&d);
    let combo = full_kit(3.0);
    let started = std::time::Instant::now();
    let chart = kills::chart(&d, &b, &combo, true).unwrap();
    println!("with closers: {:?}", started.elapsed());
    let mut found = 0;
    for (i, s) in chart.stages.iter().enumerate() {
        println!("minute {} with {} souls, {:?} {:?}: {} of {}", s.minute, s.souls, s.items, s.tiers, s.kills, chart.heroes.len());
        for c in &s.closers {
            println!("   {} ({}): +{}", c.name, c.paid, c.kills);
            assert!(c.kills > 0 && c.kills + s.kills <= chart.heroes.len());
        }
        let bought = resolve(&d, &BuildInput { souls: Some(s.souls), ..b.clone() }).steps.iter().take_while(|x| x.total_spent <= s.souls).count();
        for h in &chart.heroes {
            let c = &h.cells[i];
            let Some(closer) = &c.closer else { continue };
            assert!(c.kill_time.is_none(), "{} is dead already", h.name);
            found += 1;
            let mut with = BuildInput {
                purchases: b.purchases[..bought].to_vec(),
                souls: Some(s.souls),
                ability_tiers: s.tiers.clone(),
                target: Target { health: c.health, bullet_resist: c.bullet_resist, spirit_resist: c.spirit_resist },
                ..b.clone()
            };
            with.purchases.push(closer.item.clone());
            let mut actions = combo.actions.clone();
            let item = d.item(&closer.item).unwrap();
            if item.active {
                actions.insert(0, Action::Item { item: closer.item.clone() });
            }
            // An item imbued into an ability may be meant for any of them.
            let kills = (0..4).any(|ability| {
                let mut with = with.clone();
                if !item.imbue.is_empty() {
                    with.imbues.insert(closer.item.clone(), ability);
                }
                combo::simulate(&d, &with, &ComboInput { actions: actions.clone(), ..Default::default() }).unwrap().kill_time.is_some()
            });
            assert!(kills, "{} at {} with {}", h.name, s.minute, closer.name);
        }
    }
    assert!(found > 0);
}

#[test]
fn an_empty_combo_kills_nobody_and_set_tiers_are_kept() {
    let d = data();
    let b = BuildInput { ability_tiers: vec![3, 0, 0, 1], ..infernus(&d) };
    let chart = kills::chart(&d, &b, &ComboInput::default(), true).unwrap();
    assert!(chart.stages.iter().all(|s| s.kills == 0 && s.closers.is_empty()));
    assert!(chart.heroes.iter().all(|h| h.cells.iter().all(|c| c.closer.is_none() && c.left == c.health)));
    // Nine points are there by minute 20, so the tiers set are all taken, and no others.
    assert_eq!(chart.stages[2].tiers, [3, 0, 0, 1]);
    assert!(chart.stages[0].tiers.iter().zip([3, 0, 0, 1]).all(|(have, set)| *have <= set));
}
