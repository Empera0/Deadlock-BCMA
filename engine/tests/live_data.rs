//! What must hold for the game data the app ships with, whatever a patch does to the numbers.
//!
//! The other tests check the engine against known numbers, so they read a copy of the game data that stays the same
//! (`tests/data/snapshot.json`, version 6965). They used to read the app's own data, and a balance patch that moved one
//! cooldown failed the monthly refresh. Only what is here reads the app's data: it must load, name things and add up.

use engine::{
    build::BuildInput,
    calc,
    combo::{self, Action, ComboInput, ComboResult},
    data::GameData,
    popular,
};

fn data() -> GameData {
    serde_json::from_str(include_str!("../../src-tauri/data/snapshot.json")).unwrap()
}

fn cast(index: usize) -> Action {
    Action::Ability { index, duration: None, hits: None }
}

fn run(d: &GameData, b: &BuildInput, actions: Vec<Action>, headshot_rate: f64) -> ComboResult {
    combo::simulate(d, b, &ComboInput { actions, headshot_rate, ..Default::default() }).unwrap()
}

#[test]
fn heroes_and_items_are_whole() {
    let d = data();
    assert!(d.client_version.is_some());
    assert!(d.heroes.len() >= 40, "{} heroes", d.heroes.len());
    assert!(d.items.len() >= 120, "{} items", d.items.len());
    for h in &d.heroes {
        assert!(!h.name.is_empty() && !h.icon.is_empty(), "{}", h.class_name);
        assert_eq!(h.abilities.len(), 4, "{}", h.name);
        assert!(h.abilities.iter().all(|a| !a.name.is_empty()), "{}", h.name);
        assert!(h.base.get("max_health").copied().unwrap_or(0.0) > 0.0, "{}", h.name);
        assert!(h.levels.len() > 20 && h.levels.windows(2).all(|w| w[0].required_souls <= w[1].required_souls), "{}", h.name);
    }
    for i in &d.items {
        assert!(!i.name.is_empty() && i.cost > 0 && (1..=5).contains(&i.tier), "{}", i.class_name);
        assert!(i.components.iter().all(|c| d.item(c).is_some()), "{} is made of an item that is not in the shop", i.name);
    }
}

#[test]
fn every_hero_and_ability_simulates_without_errors() {
    let d = data();
    for h in &d.heroes {
        for tier in [0u8, 3] {
            let mut b = BuildInput { hero: h.class_name.clone(), ability_tiers: vec![tier; 4], ..Default::default() };
            b.target.health = 5000.0;
            let mut actions: Vec<Action> = (0..4).map(cast).collect();
            actions.push(Action::Shoot { seconds: 3.0 });
            actions.push(Action::Melee { heavy: true });
            let r = run(&d, &b, actions, 25.0);
            assert!(r.total.is_finite() && r.total > 0.0, "{} tier {tier}: {}", h.name, r.total);
            assert_eq!(r.abilities.len(), 4, "{}", h.name);
            assert!(r.abilities.iter().all(|a| !a.lines.is_empty()), "{}", h.name);
        }
    }
}

#[test]
fn every_hero_condition_can_be_switched_on() {
    let d = data();
    for h in &d.heroes {
        let b = BuildInput { hero: h.class_name.clone(), ability_tiers: vec![3; 4], ..Default::default() };
        let listed = run(&d, &b, vec![], 0.0).usable_items;
        for c in listed.iter().filter(|u| u.condition) {
            let mut actions = vec![Action::Condition { item: c.item.clone(), count: None }];
            actions.extend((0..4).map(cast));
            actions.push(Action::Shoot { seconds: 2.0 });
            let r = run(&d, &b, actions, 0.0);
            assert!(r.total.is_finite() && r.total > 0.0, "{} / {}", h.name, c.name);
            assert!(r.events.iter().any(|e| e.source == c.name), "{} / {} left no trace in the timeline", h.name, c.name);
        }
    }
}

#[test]
fn every_item_can_be_bought_and_counted() {
    let d = data();
    for i in &d.items {
        let b = BuildInput { hero: d.heroes[0].class_name.clone(), purchases: vec![i.class_name.clone()], ..Default::default() };
        let sheet = calc::compute(&d, &b).unwrap_or_else(|e| panic!("{}: {e}", i.name));
        assert!(sheet.stats.iter().all(|s| s.value.is_finite()), "{}", i.name);
    }
}

#[test]
fn event_items_without_a_name_are_kept_apart() {
    let d = data();
    assert!(d.items.iter().all(|i| i.name != i.class_name && !i.name.starts_with("upgrade_")));
    assert!(d.seasonal.iter().all(|i| !i.name.is_empty() && !i.name.starts_with("upgrade_")));
}

#[test]
fn nearly_every_hero_has_a_measured_gun_share() {
    let d = data();
    let missing: Vec<&str> = d.heroes.iter().filter(|h| popular::measured_gun_pct(h.id).is_none()).map(|h| h.name.as_str()).collect();
    // A hero just released has too few matches to be measured.
    assert!(missing.len() <= 2, "{missing:?}");
    assert!(d.heroes.iter().filter_map(|h| popular::measured_gun_pct(h.id)).all(|p| (0.0..=100.0).contains(&p)));
}
