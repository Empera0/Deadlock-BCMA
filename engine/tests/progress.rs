use engine::{data::GameData, progress, tiers};

fn data() -> GameData {
    serde_json::from_str(include_str!("../../src-tauri/data/snapshot.json")).unwrap()
}

fn mastery(data: &GameData, id: u64, matches: u64, win: f64, avg_win: f64, stat: f64) -> tiers::Mastery {
    let h = data.heroes.iter().find(|h| h.id == id).unwrap();
    let vs = |mine: f64, average: f64| tiers::Versus { mine, average };
    tiers::Mastery {
        hero_id: id,
        hero: h.class_name.clone(),
        name: h.name.clone(),
        icon: h.icon.clone(),
        matches,
        win_rate: vs(win, avg_win),
        kills: vs(5.0 * stat, 5.0),
        deaths: vs(6.0 / stat, 6.0),
        assists: vs(10.0 * stat, 10.0),
        souls: vs(30_000.0 * stat, 30_000.0),
        damage: vs(25_000.0 * stat, 25_000.0),
        last_hits: vs(150.0 * stat, 150.0),
        accuracy: None,
    }
}

#[test]
fn names_the_heroes_played_better_and_worse_than_the_rank() {
    let data = data();
    // Abrams (1) played well, Bebop (15) badly, Haze (13) too few times to judge.
    let rows = vec![
        mastery(&data, 1, 30, 60.0, 50.0, 1.2),
        mastery(&data, 15, 20, 40.0, 50.0, 0.8),
        mastery(&data, 13, 3, 90.0, 50.0, 1.5),
    ];
    // Dynamo (11) wins often at the rank and deals about as much of its damage with the gun as Abrams.
    let average = vec![
        tiers::HeroRow { hero_id: 11, matches: 10_000, wins: 5_400, ..Default::default() },
        tiers::HeroRow { hero_id: 1, matches: 10_000, wins: 5_000, ..Default::default() },
    ];
    let f = progress::fits(&data, &rows, &average);
    assert_eq!(f.best.iter().map(|x| x.hero_id).collect::<Vec<_>>(), vec![1]);
    assert_eq!(f.weak.iter().map(|x| x.hero_id).collect::<Vec<_>>(), vec![15]);
    let best = &f.best[0];
    assert!(best.score > 0.0);
    assert_eq!(best.reasons[0].stat, "win_rate");
    assert!(best.reasons.iter().skip(1).all(|r| r.good), "the reasons of a best hero are its strengths");
    let deaths = best.reasons.iter().find(|r| r.stat == "deaths");
    assert!(deaths.is_none_or(|d| d.value < 0.0 && d.good), "fewer deaths reads as a negative share and good");
    assert!(f.weak[0].reasons.iter().skip(1).all(|r| !r.good));
    let like = |a: u64, b: u64| (engine::popular::measured_gun_pct(a).unwrap() - engine::popular::measured_gun_pct(b).unwrap()).abs();
    if like(11, 1) <= 10.0 {
        assert_eq!(f.try_next.iter().map(|t| t.hero_id).collect::<Vec<_>>(), vec![11]);
        assert_eq!(f.try_next[0].like, best.name);
    } else {
        assert!(f.try_next.is_empty());
    }
}

#[test]
fn tells_how_a_heros_numbers_moved() {
    let data = data();
    let now = 1_800_000_000u64;
    let mut rows = vec![];
    for i in 0..10u64 {
        let newer = i >= 5;
        rows.push(serde_json::json!({
            "match_id": 1000 + i,
            "hero_id": 1,
            "start_time": now - 100_000 + i * 3_600,
            "game_mode": 1,
            "abandoned_time_s": 0,
            "match_duration_s": 1800,
            "player_kills": 5,
            "player_deaths": if newer { 3 } else { 9 },
            "player_assists": 10,
            "net_worth": if newer { 39_000 + i * 100 } else { 30_000 + i * 100 },
            "last_hits": 150,
            "player_match_outcome": if newer { 1 } else { 2 },
        }));
    }
    // Too few matches of another hero, and an old one of the same hero.
    rows.push(serde_json::json!({"match_id": 1, "hero_id": 15, "start_time": now - 1000, "game_mode": 1, "match_duration_s": 1800}));
    rows.push(serde_json::json!({"match_id": 2, "hero_id": 1, "start_time": now - 400 * 86_400, "game_mode": 1, "match_duration_s": 1800}));
    let g = progress::growth(&data, &serde_json::to_string(&rows).unwrap(), now).unwrap();
    assert_eq!(g.heroes.len(), 1);
    let h = &g.heroes[0];
    assert_eq!(h.points.len(), 10);
    assert!(h.points.windows(2).all(|w| w[0].start_time <= w[1].start_time), "oldest first");
    let trend = |stat: &str| h.trend.iter().find(|t| t.stat == stat).unwrap();
    assert!(trend("win_rate").better && trend("win_rate").clear);
    assert_eq!((trend("win_rate").before, trend("win_rate").after), (0.0, 100.0));
    assert!(trend("souls_min").better && trend("souls_min").clear);
    assert!(trend("deaths_10").better && trend("deaths_10").after < trend("deaths_10").before);
    assert!((trend("deaths_10").after - 1.0).abs() < 1e-9, "3 deaths in 30 minutes is 1 per 10 minutes");
}
