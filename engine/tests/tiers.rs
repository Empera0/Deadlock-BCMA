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
    let t = engine::tiers::item_tiers(&d, Mode::Normal, &rows, 40_000);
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
fn legendary_items_are_only_listed_in_street_brawl() {
    let d: GameData = serde_json::from_str(include_str!("data/snapshot.json")).unwrap();
    let (gift, sold) = (d.items.iter().find(|i| i.name == "Eternal Gift").unwrap(), d.items.iter().find(|i| i.cost == 800).unwrap());
    let rows: Vec<engine::popular::ItemStat> =
        [gift, sold].iter().map(|i| serde_json::from_value(serde_json::json!({ "item_id": i.id, "wins": 600, "matches": 1_000, "avg_buy_time_s": 300.0 })).unwrap()).collect();
    let listed = |mode| engine::tiers::item_tiers(&d, mode, &rows, 4_000).into_iter().map(|t| t.item).collect::<Vec<_>>();
    assert_eq!(listed(Mode::Normal), [sold.class_name.clone()]);
    assert_eq!(listed(Mode::StreetBrawl), [sold.class_name.clone(), gift.class_name.clone()]);
}

#[test]
fn an_items_tier_is_what_it_does_to_the_chance_to_win() {
    use engine::tiers::{item_worth, WorthRow};
    let d: GameData = serde_json::from_str(include_str!("data/snapshot.json")).unwrap();
    let ids: Vec<u64> = d.items.iter().take(5).map(|i| i.id).collect();
    let row = |item_id, wpa, standard_error| WorthRow { item_id, wpa, standard_error, purchases: 1_000 };
    // The last one is not in the game data.
    let rows = [row(ids[0], -2.0, 0.05), row(ids[1], 0.2, 0.05), row(ids[2], 2.0, 0.05), row(ids[3], 6.0, 6.0), row(ids[4], 0.6, 0.05), row(1, 9.0, 0.05)];
    let worth = item_worth(&d, &rows);
    assert_eq!(worth.iter().map(|w| w.tier.as_str()).collect::<Vec<_>>(), ["S", "A", "A", "B", "D"]);
    assert_eq!(worth[0].item, d.items[2].class_name);
    // Six points from a handful of purchases say less than two from thousands.
    let few = worth.iter().find(|w| w.item == d.items[3].class_name).unwrap();
    assert!(few.wins > 0.0 && few.wins < worth[0].wins);
}

#[test]
fn what_items_do_for_everyone_is_known_without_asking() {
    let d: GameData = serde_json::from_str(include_str!("data/snapshot.json")).unwrap();
    let worth = engine::tiers::everyones_worth(&d);
    // Most of the shop, with an item in each tier and none that decides matches by itself.
    assert!(worth.len() > 120, "{} items", worth.len());
    for tier in ["S", "A", "B", "C", "D"] {
        assert!(worth.iter().any(|w| w.tier == tier), "no item in {tier}");
    }
    assert!(worth.iter().all(|w| w.wins.abs() < 15.0 && w.purchases > 0));
    assert!(worth.iter().filter(|w| w.purchases > 100_000).count() > 100);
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
fn an_answer_to_an_enemy_wins_more_than_others_of_its_price() {
    use engine::popular::{lifts, ItemStat};
    let d: GameData = serde_json::from_str(include_str!("data/snapshot.json")).unwrap();
    let of = |cost: u32, count: usize| -> Vec<&engine::data::Item> { d.items.iter().filter(|i| i.cost == cost).take(count).collect() };
    let (cheap, dear) = (of(1_600, 5), of(6_400, 5));
    let stat = |item_id: u64, matches: u64, rate: f64| ItemStat { item_id, matches, wins: (matches as f64 * rate) as u64, losses: matches - (matches as f64 * rate) as u64, ..Default::default() };
    // Everybody wins half the matches, and the enemy hero itself buys one of the cheap items a lot and loses with it.
    let own = vec![stat(cheap[4].id, 100_000, 0.40)];
    let general: Vec<ItemStat> = cheap.iter().chain(&dear).map(|i| if i.id == cheap[4].id { stat(i.id, 500_000, 0.48) } else { stat(i.id, 400_000, 0.50) }).collect();
    // A strong enemy: a cheap item wins 4 points less against it, an expensive one 2, as those matches are longer. One
    // cheap item loses nothing and is bought twice as often.
    let against: Vec<ItemStat> = cheap
        .iter()
        .map(|i| if i.id == cheap[0].id { stat(i.id, 100_000, 0.50) } else { stat(i.id, 50_000, 0.46) })
        .chain(dear.iter().map(|i| stat(i.id, 50_000, 0.48)))
        .collect();
    let all = lifts(&d, &general, &own, &against);
    let items = engine::tiers::counter_items(&d, &all);
    assert_eq!(items.iter().map(|i| &i.item).collect::<Vec<_>>(), [&cheap[0].class_name], "{items:?}");
    assert!((items[0].bought - 2.0).abs() < 0.01, "{}", items[0].bought);
    // 4 points seen in 100,000 matches, and about 1 that being bought twice as often says.
    assert!((items[0].win_pp - 3.4).abs() < 0.05, "{}", items[0].win_pp);
    // Something the shop doesn't sell is no answer to a hero, however well it did.
    let legendary = d.items.iter().find(|i| !i.in_shop()).unwrap();
    let won = engine::popular::Lift { item_id: legendary.id, bought: 2.0, win_pp: 5.0 };
    assert!(engine::tiers::counter_items(&d, &[won]).is_empty());
    // The item the enemy itself buys is like any other once its own purchases are out.
    let usual = all.iter().find(|l| l.item_id == cheap[4].id).unwrap();
    assert!((usual.bought - 1.0).abs() < 0.01 && usual.win_pp.abs() < 0.05, "{usual:?}");
    // The same difference in few matches says little.
    let few: Vec<ItemStat> = against.iter().map(|r| ItemStat { wins: r.wins / 100, losses: r.losses / 100, matches: r.matches / 100, ..r.clone() }).collect();
    let sure = lifts(&d, &general, &own, &few).into_iter().find(|l| l.item_id == cheap[0].id).unwrap();
    assert!(sure.win_pp < 1.3, "{sure:?}");
}

#[test]
fn metal_skin_is_what_works_against_haze() {
    use engine::popular::{lifts, ItemStat};
    let d: GameData = serde_json::from_str(include_str!("data/snapshot.json")).unwrap();
    let stats = |json: &str| -> Vec<ItemStat> { serde_json::from_str(json).unwrap() };
    let items = engine::tiers::counter_items(
        &d,
        &lifts(&d, &stats(include_str!("popular/items-all.json")), &stats(include_str!("popular/items-haze.json")), &stats(include_str!("popular/items-vs-haze.json"))),
    );
    for i in &items {
        println!("{:<24} {:>5} {:.2}x {:+.2}", i.name, i.cost, i.bought, i.win_pp);
    }
    assert_eq!(items[0].name, "Metal Skin");
    assert!(items.windows(2).all(|w| w[0].win_pp >= w[1].win_pp));
    // For the lane note: one for each stage of the match, the cheapest first, each the best of its price.
    let stages = engine::tiers::by_stage(&items);
    assert!(stages.len() <= 3 && stages.iter().any(|i| i.name == "Metal Skin"));
    assert!(stages.windows(2).all(|w| w[0].cost < w[1].cost));
}
