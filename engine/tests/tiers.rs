use engine::brawl::Mode;
use engine::data::GameData;
use engine::tiers::{tiers, HeroRow};

#[test]
fn heroes_are_ranked_by_a_pulled_win_rate() {
    let d: GameData = serde_json::from_str(include_str!("data/snapshot.json")).unwrap();
    let ids: Vec<u64> = d.heroes.iter().take(3).map(|h| h.id).collect();
    let row = |hero_id, wins, matches| HeroRow { hero_id, wins, matches, total_kills: matches * 5, ..Default::default() };
    // A lucky hero with few matches, a strong one with many, and an even one; a hero's buckets are added up.
    let rows = vec![row(ids[0], 9, 10), row(ids[1], 3_000, 5_000), row(ids[1], 3_000, 5_000), row(ids[2], 6_000, 12_000)];
    let t = tiers(&d, Mode::Normal, &rows, &[(ids[1], 3), (ids[2], 1)]);
    assert_eq!(t.len(), 3);
    assert_eq!(t[0].hero_id, ids[1]);
    assert_eq!(t[0].matches, 10_000);
    assert_eq!(t[0].tier, "S");
    let lucky = t.iter().find(|x| x.hero_id == ids[0]).unwrap();
    assert!((lucky.win_rate - 90.0).abs() < 1e-9);
    assert!(lucky.ranked_rate < t[0].ranked_rate);
    assert!((t[0].ban_share - 75.0).abs() < 1e-9);
    assert!((t[0].kills - 5.0).abs() < 1e-9);
    // Twelve heroes to a match: the pick rate is the share of matches a hero is in.
    assert!((t[0].pick_rate - 10_000.0 / (22_010.0 / 12.0) * 100.0).abs() < 1e-6);
    // Street Brawl has eight.
    let t = tiers(&d, Mode::StreetBrawl, &rows, &[]);
    assert!((t[0].pick_rate - 10_000.0 / (22_010.0 / 8.0) * 100.0).abs() < 1e-6);
}

#[test]
fn items_are_ranked_against_their_own_cost() {
    use engine::popular::ItemStat;
    let d: GameData = serde_json::from_str(include_str!("data/snapshot.json")).unwrap();
    let cheap: Vec<&engine::data::Item> = d.items.iter().filter(|i| i.cost == 800).take(2).collect();
    let dear = d.items.iter().find(|i| i.cost == 6400).unwrap();
    let row = |item_id, wins, matches| -> ItemStat {
        serde_json::from_value(serde_json::json!({ "item_id": item_id, "wins": wins, "matches": matches, "avg_buy_time_s": 300.0 })).unwrap()
    };
    // The expensive item wins 65% but is alone at its cost: average there, not above.
    let rows = vec![row(cheap[0].id, 6_000, 10_000), row(cheap[1].id, 4_000, 10_000), row(dear.id, 6_500, 10_000)];
    let t = engine::tiers::item_tiers(&d, &rows, 40_000);
    assert_eq!(t.len(), 3);
    assert_eq!(t[0].item, cheap[0].class_name);
    assert_eq!(t[0].tier, "S");
    assert_eq!(t[1].tier, "D");
    assert_eq!(t[2].tier, "B");
    // 60% against the cost's 50%, pulled toward it by 1,000 matches.
    assert!((t[0].edge - 10.0 * 10.0 / 11.0).abs() < 1e-9 && t[2].edge.abs() < 1e-9);
    assert!((t[0].pick_rate - 25.0).abs() < 1e-9);
    assert!((t[0].buy_minute - 5.0).abs() < 1e-9);
}

#[test]
fn a_players_heroes_stand_beside_the_average_player() {
    use engine::tiers::{mastery, MyHeroRow};
    let d: GameData = serde_json::from_str(include_str!("data/snapshot.json")).unwrap();
    let (a, b) = (d.heroes[0].id, d.heroes[1].id);
    // Ten matches of 30 minutes: 600 souls a minute is 18,000 a match.
    let mine = vec![
        MyHeroRow { hero_id: a, matches_played: 10, time_played: 18_000, wins: 6, kills: 50, deaths: 80, assists: 90, total_player_damage: 200_000, networth_per_min: 600.0, last_hits_per_min: 5.0, accuracy: 0.5 },
        MyHeroRow { hero_id: b, matches_played: 2, ..Default::default() },
    ];
    let average = vec![HeroRow {
        hero_id: a,
        matches: 1_000,
        wins: 500,
        total_kills: 6_000,
        total_deaths: 6_000,
        total_assists: 9_000,
        total_net_worth: 20_000_000,
        total_player_damage: 25_000_000,
        total_last_hits: 150_000,
        total_shots_hit: 40,
        total_shots_missed: 60,
        ..Default::default()
    }];
    let m = mastery(&d, &mine, &average);
    // The hero with no average at these ranks is left out.
    assert_eq!(m.len(), 1);
    let x = &m[0];
    assert_eq!((x.win_rate.mine, x.win_rate.average), (60.0, 50.0));
    assert_eq!((x.deaths.mine, x.deaths.average), (8.0, 6.0));
    assert!((x.souls.mine - 18_000.0).abs() < 1e-6 && (x.souls.average - 20_000.0).abs() < 1e-6);
    assert!((x.last_hits.mine - 150.0).abs() < 1e-6);
    let acc = x.accuracy.unwrap();
    assert_eq!((acc.mine, acc.average), (50.0, 40.0));
}

#[test]
fn answers_to_an_enemy_are_measured_against_the_median_item_against_it() {
    use engine::popular::Lift;
    let d: GameData = serde_json::from_str(include_str!("data/snapshot.json")).unwrap();
    let ids: Vec<u64> = d.items.iter().take(5).map(|i| i.id).collect();
    // A strong enemy: everything wins about 2 points less against it; one item loses less and is bought more.
    let lifts = vec![
        Lift { item_id: ids[0], bought: 1.5, win_pp: 0.0 },
        Lift { item_id: ids[1], bought: 1.0, win_pp: -2.0 },
        Lift { item_id: ids[2], bought: 1.0, win_pp: -2.1 },
        Lift { item_id: ids[3], bought: 1.0, win_pp: -1.9 },
        Lift { item_id: ids[4], bought: 1.5, win_pp: -2.0 },
    ];
    let c = engine::tiers::counter_items(&d, &lifts);
    assert_eq!(c.len(), 1);
    assert_eq!(c[0].item, d.items[0].class_name);
    assert!((c[0].win_pp - 2.0).abs() < 1e-9);
}
