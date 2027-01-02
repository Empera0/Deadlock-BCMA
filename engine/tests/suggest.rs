use engine::build::BuildInput;
use engine::combo::{self, Action, ComboInput};
use engine::data::{GameData, Item};
use engine::{popular, suggest};

fn data() -> GameData {
    serde_json::from_str(include_str!("data/snapshot.json")).unwrap()
}

fn fixtures() -> Vec<String> {
    vec![include_str!("sample-match.json").to_string(), include_str!("sample-match-2.json").to_string()]
}

#[test]
fn the_stages_end_at_the_souls_players_really_have() {
    let s = suggest::stage_souls(&fixtures()).unwrap();
    println!("{s:?}");
    assert_eq!((s.matches, s.players), (2, 24));
    assert!(s.lane > 3_000 && s.lane < 9_000 && s.mid > s.lane && s.late > s.mid);
    assert!(suggest::stage_souls(&[]).is_none());
}

#[test]
fn builds_are_put_together_per_playstyle_stage_by_stage() {
    let d = data();
    let stages = suggest::stage_souls(&fixtures());
    for hero in ["hero_atlas", "hero_haze", "hero_chessmaster"] {
        let b = BuildInput { hero: hero.into(), souls: Some(40_000), ability_tiers: vec![1, 1, 1, 1], ..Default::default() };
        let started = std::time::Instant::now();
        let s = suggest::suggest(&d, &b, &[], stages.clone()).unwrap();
        println!("{hero}: windows {:?} bare {:?} ({:.1}s)", s.windows, s.bare.iter().map(|x| x.round()).collect::<Vec<_>>(), started.elapsed().as_secs_f64());
        assert_eq!(s.builds.len(), 5);
        for build in &s.builds {
            assert!(build.spent <= build.budget, "{} spent {}", build.name, build.spent);
            assert!(!build.purchases.is_empty());
            let mut names: Vec<&str> = build.items.iter().map(|it| it.item.as_str()).collect();
            names.sort();
            names.dedup();
            assert_eq!(names.len(), build.items.len());
            for (i, stage) in build.stages.iter().enumerate() {
                assert!(stage.spent <= stage.souls);
                assert!(build.items.iter().filter(|it| it.stage == i).all(|it| it.cost <= stage.max_cost && it.cost >= stage.min_cost));
            }
            println!("  {:<14} {:>6} souls  after {:?}  ehp {:.0}", build.name, build.spent, build.damage_after.iter().map(|x| x.round()).collect::<Vec<_>>(), build.effective_health_after);
            println!("      {}", build.items.iter().filter(|i| !i.sold && !i.upgraded).map(|i| i.name.as_str()).collect::<Vec<_>>().join(", "));
        }
        let by = |key: &str| s.builds.iter().find(|x| x.key == key).unwrap();
        // Each build leads its own window, or very nearly: items are picked one at a time.
        for (key, window) in [("hybrid", 0), ("gun", 1), ("spirit", 2), ("melee", 3)] {
            let own = by(key).damage_after[window];
            assert!(s.builds.iter().all(|other| own >= other.damage_after[window] * 0.93), "{hero} {key}");
        }
        assert!(by("frontline").effective_health_after > by("hybrid").effective_health_after);
    }
    // A melee build buys melee items.
    let b = BuildInput { hero: "hero_atlas".into(), souls: Some(40_000), ability_tiers: vec![1, 1, 1, 1], ..Default::default() };
    let s = suggest::suggest(&d, &b, &["melee".to_string()], stages).unwrap();
    assert_eq!(s.builds.len(), 1);
    let melee_items = ["Melee Charge", "Lifestrike", "Crushing Fists", "Melee Lifesteal", "Spirit Snatch", "Colossus"];
    assert!(s.builds[0].items.iter().filter(|i| melee_items.contains(&i.name.as_str())).count() >= 2);
}

fn named<'a>(d: &'a GameData, name: &str) -> &'a Item {
    d.items.iter().find(|i| i.name == name).unwrap_or_else(|| panic!("{name}"))
}

#[test]
fn a_bonus_that_needs_a_condition_counts_for_the_part_of_a_fight_it_holds_for() {
    let d = data();
    // Stacks, a bonus with no end of its own, and one that lasts a few seconds.
    for name in ["Berserker", "Opening Rounds", "Burst Fire"] {
        let b = BuildInput { hero: "hero_haze".into(), souls: Some(20_000), purchases: vec![named(&d, name).class_name.clone()], ..Default::default() };
        // Shooting for less than a magazine: a reload would hide part of what more fire rate does.
        let shot = |share: f64, wait: f64| {
            let (actions, holding) = (vec![Action::Wait { seconds: wait }, Action::Shoot { seconds: 1.5 }], vec![(b.purchases[0].clone(), share)]);
            combo::simulate(&d, &b, &ComboInput { actions, holding, ..Default::default() }).unwrap().total
        };
        let (off, half, all) = (shot(0.0, 0.0), shot(0.5, 0.0), shot(1.0, 0.0));
        println!("{name}: {off:.0} without its bonus, {half:.0} with half of it, {all:.0} with all of it");
        assert!(off < half && half < all && (half - (off + all) / 2.0).abs() < all * 0.05, "{name}");
        // It counts to the end of the fight, however short the game makes it last.
        assert!((shot(0.5, 20.0) - half).abs() < 1e-6, "{name}");
    }

    // What takes a kill or a parry isn't counted, and the distance counts as the hero fights.
    let (mut close, mut far) = (d.heroes[0].id, d.heroes[0].id);
    for h in &d.heroes {
        let pct = popular::far_kills_pct(h.id);
        assert!((0.0..=100.0).contains(&pct), "{}: {pct}", h.name);
        close = if pct < popular::far_kills_pct(close) { h.id } else { close };
        far = if pct > popular::far_kills_pct(far) { h.id } else { far };
    }
    let holds = |name: &str, hero: u64| suggest::holds_for(named(&d, name), hero, false);
    let fists = |name: &str| suggest::holds_for(named(&d, name), far, true);
    for name in ["Glass Cannon", "Rebuttal", "Counterspell"] {
        assert!(combo::has_condition(named(&d, name)) && holds(name, far) == 0.0, "{name}");
    }
    for name in ["Battle Vest", "Opening Rounds", "Berserker", "Arcane Surge", "Burst Fire"] {
        assert!((0.25..0.75).contains(&holds(name, far)), "{name}");
    }
    assert!(holds("Close Quarters", close) > 0.75 && holds("Sharpshooter", far) > 0.5);
    for hero in [close, far] {
        assert!((holds("Point Blank", hero) + holds("Long Range", hero) - 1.0).abs() < 1e-9);
    }
    assert_eq!((fists("Close Quarters"), fists("Sharpshooter"), fists("Intensifying Magazine")), (1.0, 0.0, 0.0));
}

#[test]
fn a_hero_gets_the_items_of_the_distance_it_fights_at() {
    let d = data();
    let by_distance = |pick: fn(f64, f64) -> bool| d.heroes.iter().reduce(|a, b| if pick(popular::far_kills_pct(b.id), popular::far_kills_pct(a.id)) { b } else { a }).unwrap();
    let (close, far) = (by_distance(|b, a| b < a), by_distance(|b, a| b > a));
    let gain = |hero: &str, name: &str| {
        let b = BuildInput { hero: hero.into(), souls: Some(20_000), ability_tiers: vec![1, 1, 1, 1], ..Default::default() };
        suggest::gains(&d, &b, "gun", &[named(&d, name).class_name.clone()])[0].gain
    };
    for (hero, right, wrong) in [(close, "Close Quarters", "Long Range"), (far, "Long Range", "Close Quarters")] {
        let (right, wrong) = (gain(&hero.class_name, right) / named(&d, right).cost as f64, gain(&hero.class_name, wrong) / named(&d, wrong).cost as f64);
        println!("{}: {:.1}% for 1,000 souls against {:.1}%", hero.name, right * 1e5, wrong * 1e5);
        assert!(right > wrong);
    }
    // Fists only reach up close, and the notes say what was counted.
    let b = BuildInput { hero: far.class_name.clone(), souls: Some(30_000), ability_tiers: vec![1, 1, 1, 1], ..Default::default() };
    let melee = &suggest::suggest(&d, &b, &["melee".to_string()], None).unwrap().builds[0];
    println!("{}", melee.items.iter().map(|i| format!("{} {:?}", i.name, i.conditional)).collect::<Vec<_>>().join(", "));
    for i in &melee.items {
        let item = d.item(&i.item).unwrap();
        assert!(!combo::works_far(item), "{}", i.name);
        let counted = suggest::holds_for(item, far.id, true) * 100.0;
        assert_eq!(i.conditional, (combo::has_condition(item) && counted < 100.0).then_some(counted), "{}", i.name);
    }
}

#[test]
fn the_advisor_buys_upgrades_and_swaps() {
    let d = data();
    let names = [
        "Extra Health", "Extra Regen", "Extra Stamina", "Sprint Boots", "Melee Lifesteal", "Rebuttal",
        "Close Quarters", "Headshot Booster", "High-Velocity Rounds", "Extra Charge", "Extra Spirit", "Mystic Burst",
    ];
    let purchases: Vec<String> = names.iter().map(|n| d.items.iter().find(|i| i.name == *n).unwrap_or_else(|| panic!("{n}")).class_name.clone()).collect();
    let b = BuildInput { hero: "hero_haze".into(), purchases, souls: Some(20_000), ability_tiers: vec![1, 1, 1, 1], ..Default::default() };
    let started = std::time::Instant::now();
    let a = engine::advisor::advise(&d, &b, "hybrid").unwrap();
    println!("{:.1}s free {} slots {}/{}", started.elapsed().as_secs_f64(), a.free_souls, a.slots_used, a.slot_limit);
    for m in a.upgrades.iter().chain(&a.swaps).chain(&a.buys) {
        println!("{} {:?} -> {} paid {} net {} gain {:.3}", m.kind, m.sell_name, m.buy_name, m.paid, m.net_cost, m.gain);
    }
    println!("worst: {:?}", a.worth.iter().map(|w| (&w.name, (w.loss * 1000.0).round())).collect::<Vec<_>>());
    assert_eq!(a.slots_used, 12);
    // The slots are full: nothing new fits without selling, but an owned item can be upgraded.
    assert!(a.buys.is_empty());
    assert!(!a.swaps.is_empty() && !a.upgrades.is_empty());
    for m in &a.swaps {
        assert!(m.sell.is_some() && m.paid <= a.free_souls + m.refund && m.gain > 0.0);
    }
    assert_eq!(a.worth.len(), 12);
    assert!(a.worth.windows(2).all(|w| w[0].loss <= w[1].loss));
}

#[test]
fn the_ability_order_spends_every_point_and_follows_the_levels() {
    let d = data();
    for hero in ["hero_gigawatt", "hero_haze"] {
        let b = BuildInput { hero: hero.into(), souls: Some(25_000), ..Default::default() };
        let order = engine::order::ability_order(&d, &b).unwrap();
        println!("{hero}: {}", order.steps.iter().map(|s| format!("{} {} ({:.1}%)", s.ability, s.tier, s.gain_pct)).collect::<Vec<_>>().join(" > "));
        assert_eq!(order.steps.len(), 12);
        assert_eq!(order.steps.last().unwrap().total_ap, 4 * (1 + 2 + 5));
        assert!(order.steps.windows(2).all(|w| w[0].level <= w[1].level && w[0].total_ap < w[1].total_ap));
        // Each ability's tiers come in order.
        for i in 0..4 {
            let tiers: Vec<u8> = order.steps.iter().filter(|s| s.index == i).map(|s| s.tier).collect();
            assert_eq!(tiers, vec![1, 2, 3]);
        }
    }
}
