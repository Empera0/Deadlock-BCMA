//! Two public Infernus builds as the statistics service gives them, the records of the hero's builds in high-rank
//! matches, and what the players of the first one bought.

use engine::build::{resolve, SLOT_LIMIT};
use engine::data::GameData;
use engine::game_builds::{self, GameBuild, PickStat};
use engine::popular::{HeroStat, ItemStat};
use engine::{calc, tiers};

fn data() -> GameData {
    serde_json::from_str(include_str!("../../src-tauri/data/snapshot.json")).unwrap()
}

fn builds(d: &GameData) -> Vec<GameBuild> {
    game_builds::read(d, include_str!("game-builds/builds.json")).unwrap()
}

fn picks() -> Vec<PickStat> {
    serde_json::from_str(include_str!("game-builds/stats.json")).unwrap()
}

fn bought() -> Vec<ItemStat> {
    serde_json::from_str(include_str!("game-builds/items.json")).unwrap()
}

fn infernus_tiers(d: &GameData) -> Vec<tiers::ItemTier> {
    let rows: Vec<ItemStat> = serde_json::from_str(include_str!("popular/items-infernus.json")).unwrap();
    let heroes: Vec<HeroStat> = serde_json::from_str(include_str!("popular/hero-stats.json")).unwrap();
    tiers::item_tiers(d, engine::brawl::Mode::Normal, &rows, heroes.iter().filter(|h| h.hero_id == 1).map(|h| h.matches).sum())
}

fn name<'a>(d: &'a GameData, class: &str) -> &'a str {
    &d.item(class).unwrap().name
}

#[test]
fn a_build_is_read_as_its_author_made_it() {
    let d = data();
    let all = builds(&d);
    assert_eq!(all.iter().map(|b| b.id).collect::<Vec<_>>(), [256053, 1029105]);
    let b = &all[0];
    assert_eq!((b.hero_id, b.written.as_str()), (1, "SN|P3R : Molten Fury"));
    assert_eq!(b.groups[0].written, "1. Early");
    assert!(!b.groups[0].optional && b.groups[1].optional);
    assert!(b.groups[0].items.iter().any(|i| name(&d, &i.item) == "Toxic Bullets"));
    // Duration Extender goes into Afterburn, the third ability.
    let imbued = b.groups.iter().flat_map(|g| &g.items).find(|i| name(&d, &i.item) == "Duration Extender").unwrap();
    assert_eq!(d.heroes.iter().find(|h| h.id == 1).unwrap().abilities[imbued.imbue.unwrap()].name, "Afterburn");
    // All twelve upgrades, each tier after the one before it.
    assert_eq!(b.order.len(), 12);
    for ability in 0..4 {
        assert_eq!(b.order.iter().filter(|s| s.0 == ability).map(|s| s.1).collect::<Vec<_>>(), [1, 2, 3]);
    }
}

#[test]
fn headings_of_the_game_are_known_and_unknown_ones_are_left_out() {
    let d = data();
    let item = d.items[0].id;
    let group = |name: &str| format!(r#"{{"name":"{name}","mods":[{{"ability_id":{item}}},{{"ability_id":5}}]}}"#);
    let json = format!(
        r##"[{{"hero_build":{{"hero_id":1,"hero_build_id":7,"version":1,"name":null,"details":{{"mod_categories":[{},{},{},{{"name":"empty","mods":[]}}]}}}}}},
            {{"hero_build":{{"hero_id":999999,"hero_build_id":8,"name":"no such hero","details":{{}}}}}}]"##,
        group("#Citadel_HeroBuilds_EarlyGame"),
        group("#Citadel_SomethingNew"),
        group(" mine ")
    );
    let all = game_builds::read(&d, &json).unwrap();
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].groups.iter().map(|g| (g.heading.as_str(), g.written.as_str())).collect::<Vec<_>>(), [("early", ""), ("", ""), ("", "mine")]);
    assert_eq!(all[0].gone, 3);
    assert!(all[0].order.is_empty());
}

#[test]
fn a_build_few_people_play_is_pulled_toward_the_average() {
    let r = game_builds::records(&picks());
    assert!((45.0..52.0).contains(&r.average), "{}", r.average);
    let most = &r.by_build[&256053];
    assert_eq!((most.matches, most.players), (3379, 1064));
    assert!((most.edge - (most.win_rate - r.average)).abs() < 0.1);
    // 57.2% of 159 matches isn't nine points above the others.
    let few = &r.by_build[&1030878];
    assert!(few.win_rate - r.average > 9.0 && few.edge > 2.0 && few.edge < 4.0, "{few:?}");
    let first = r.leading();
    assert_eq!(first[0], 256053);
    assert!(first.contains(&1030878), "the winning ones are there too");
    assert!(first.len() <= 20 && first.iter().collect::<std::collections::BTreeSet<_>>().len() == first.len());
    assert!(first.iter().skip(12).all(|id| r.by_build[id].players >= 30));
}

#[test]
fn it_opens_with_what_its_players_keep() {
    let d = data();
    let b = &builds(&d)[0];
    let tiers = infernus_tiers(&d);
    let s = game_builds::study(&d, b, &bought(), 3379, &tiers).unwrap();
    let names: Vec<&str> = s.build.purchases.iter().map(|c| name(&d, c)).collect();
    println!("{names:?}\nsold {:?}", s.sold.iter().map(|c| name(&d, c)).collect::<Vec<_>>());
    println!("tiers {:?}, imbues {:?}", s.build.ability_tiers, s.build.imbues);
    let r = resolve(&d, &s.build);
    assert!(r.errors.is_empty(), "{:?}", r.errors);
    assert!(r.owned.len() <= SLOT_LIMIT && r.owned.len() >= 10, "{}", r.owned.len());
    // What nearly everyone buys is there or said to be sold, and what hardly anyone buys isn't.
    for u in s.used.iter().filter(|u| u.bought > 60.0) {
        let inside = |c: &String| d.item(c).unwrap().components.contains(&u.item);
        assert!(s.build.purchases.contains(&u.item) || s.sold.contains(&u.item) || s.build.purchases.iter().any(inside), "{}", u.item);
    }
    assert!(!names.contains(&"Crippling Headshot"));
    assert_eq!(s.used.iter().find(|u| name(&d, &u.item) == "Improved Spirit").map(|u| u.bought.round()), Some(100.0));
    // Duration Extender is bought on the way to Superior Duration, before it.
    let at = |n: &str| names.iter().position(|x| *x == n);
    assert!(at("Duration Extender").unwrap() < at("Superior Duration").unwrap());
    // The author's order, no more points than a player with these souls has.
    let sheet = calc::compute(&d, &s.build).unwrap();
    assert!(sheet.ability_points_used > 0 && sheet.ability_points_used <= sheet.ability_points);
    // What is said to do badly does, next to something of its kind that does well.
    for x in &s.swaps {
        let (a, o) = (d.item(&x.item).unwrap(), d.item(&x.other).unwrap());
        println!("swap {} {:.1} for {} {:.1} listed {}", a.name, x.edge, o.name, x.other_edge, x.listed);
        assert_eq!((a.cost, &a.category), (o.cost, &o.category));
        assert!(x.edge <= -1.0 && x.other_edge >= 1.0 && s.build.purchases.contains(&x.item) && !s.build.purchases.contains(&x.other));
    }
}

#[test]
fn without_known_matches_it_opens_with_the_authors_list() {
    let d = data();
    let all = builds(&d);
    for b in &all {
        let s = game_builds::study(&d, b, &[], 0, &[]).unwrap();
        assert!(s.used.is_empty() && s.edges.is_empty() && s.swaps.is_empty());
        let r = resolve(&d, &s.build);
        println!("{}: {:?}\n  sold {:?}", b.written, s.build.purchases.iter().map(|c| name(&d, c)).collect::<Vec<_>>(), s.sold.iter().map(|c| name(&d, c)).collect::<Vec<_>>());
        assert!(r.errors.is_empty(), "{:?}", r.errors);
        assert!(r.owned.len() <= SLOT_LIMIT);
        // Everything the author always buys is in it, in an item of it, or said to be sold.
        for l in b.groups.iter().filter(|g| !g.optional).flat_map(|g| &g.items) {
            let inside = s.build.purchases.iter().any(|c| d.item(c).unwrap().components.contains(&l.item));
            assert!(s.build.purchases.contains(&l.item) || s.sold.contains(&l.item) || inside, "{}", l.item);
        }
    }
    // Everything of the first one turns into twelve items. The second author says what to sell first.
    assert!(game_builds::study(&d, &all[0], &[], 0, &[]).unwrap().sold.is_empty());
    let b = &all[1];
    let s = game_builds::study(&d, b, &[], 0, &[]).unwrap();
    let marked = |class: &String| b.groups.iter().flat_map(|g| &g.items).any(|l| &l.item == class && l.sell > 0);
    assert!(!s.sold.is_empty() && s.sold.iter().all(marked), "{:?}", s.sold);
}
