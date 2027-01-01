use engine::brawl::{points, rounds, Step};
use engine::data::GameData;
use serde_json::{json, Value};

const INFERNUS: u64 = 1;

fn data() -> GameData {
    serde_json::from_str(include_str!("data/snapshot.json")).unwrap()
}

/// A row of the service's ability orders: the slots upgraded in turn.
fn order(data: &GameData, slots: &[usize], matches: u64, wins: u64) -> Value {
    let hero = data.heroes.iter().find(|h| h.id == INFERNUS).unwrap();
    json!({ "abilities": slots.iter().map(|s| hero.abilities[*s].id).collect::<Vec<_>>(), "matches": matches, "wins": wins })
}

#[test]
fn points_go_where_they_win_the_most() {
    let d = data();
    // Six points before the first round, six more before the second: the third tier costs five of them.
    let rows = json!([
        order(&d, &[0, 0, 1, 1, 0, 2], 6_000, 3_000),
        order(&d, &[0, 0, 1, 1, 1, 2], 4_000, 2_400),
        order(&d, &[2, 2, 3, 3, 2, 0], 10_000, 4_800),
    ]);
    let p = points(&d, INFERNUS, &rows.to_string()).unwrap().unwrap();
    assert_eq!(p.rounds, [vec![(0, 1), (0, 2), (1, 1), (1, 2)], vec![(1, 3), (2, 1)]]);
    assert_eq!(p.openings.len(), 2);
    assert_eq!(p.openings[0].steps, [(0, 1), (0, 2), (1, 1), (1, 2)]);
    assert!((p.openings[0].win_rate - 54.0).abs() < 1e-9);
    // 54% against 51% over all, pulled toward it by 1,000 matches.
    assert!((p.openings[0].edge - 3.0 * 10.0 / 11.0).abs() < 1e-9);
    assert!(p.openings[1].edge < 0.0);
}

#[test]
fn an_opening_seen_in_short_matches_only_is_not_put_first() {
    let d = data();
    // The hero wins 60% of the matches over in three rounds and 50% of the long ones, however it starts. The rare
    // opening is only seen in the short ones.
    let short = |a: usize, b: usize| [a, a, b, b, a, 2, b];
    let long = [0, 0, 1, 1, 0, 2, 1, 2, 3, 3, 2, 3];
    let rows = json!([order(&d, &short(0, 1), 10_000, 6_000), order(&d, &long, 10_000, 5_000), order(&d, &short(3, 1), 1_000, 600)]);
    let p = points(&d, INFERNUS, &rows.to_string()).unwrap().unwrap();
    assert!(p.openings.iter().all(|o| o.edge.abs() < 1e-9), "{:?}", p.openings);
    assert!(p.openings.iter().find(|o| o.steps[0].0 == 0).unwrap().usual);
}

#[test]
fn a_real_heros_points() {
    let d = data();
    let p = points(&d, INFERNUS, include_str!("brawl/orders.json")).unwrap().unwrap();
    // All five rounds, and all twelve upgrades by the last.
    assert_eq!(p.rounds.len(), 5);
    let mut all: Vec<Step> = p.rounds.concat();
    all.sort_unstable();
    assert_eq!(all, (0..4).flat_map(|slot| (1..=3).map(move |tier| (slot, tier))).collect::<Vec<_>>());
    assert!(p.openings.len() >= 4 && p.openings.windows(2).all(|w| w[0].edge >= w[1].edge));
    assert_eq!(p.openings.iter().filter(|o| o.usual).count(), 1);
    assert!(p.openings[0].edge > 1.0);
    // No rows, no points.
    assert!(points(&d, INFERNUS, "[]").unwrap().is_none());
}

#[test]
fn a_match_is_read_round_by_round() {
    let d = data();
    let root: Value = serde_json::from_str(include_str!("brawl/match.json")).unwrap();
    let m = rounds(&d, &root["match_info"]).unwrap();
    assert_eq!(m.rounds.iter().map(|r| r.winning_team).collect::<Vec<_>>(), [1, 1, 0, 0, 1]);
    assert_eq!(m.taken.len(), 8);
    for (slot, taken) in &m.taken {
        assert_eq!(taken.len(), 5);
        // Three picks a round, whatever was given for used-up items.
        for (i, t) in taken.iter().enumerate() {
            let picked = t.picks.iter().filter(|p| !p.given).count();
            assert_eq!(picked, 3, "slot {slot}, round {}: {:?}", i + 1, t.picks);
        }
        assert_eq!(taken.iter().map(|t| t.points.len()).sum::<usize>(), 12, "slot {slot}");
    }
    let (_, seven) = m.taken.iter().find(|(slot, _)| *slot == 7).unwrap();
    // Rapid Recharge was built from Extra Charge, and Extra Health came in its place.
    let third: Vec<(&str, bool)> = seven[2].picks.iter().map(|p| (p.name.as_str(), p.given)).collect();
    assert_eq!(third, [("Compress Cooldown", false), ("Extra Health", true), ("Rapid Recharge", false), ("Spirit Burn", false)]);
    assert!(m.taken.iter().any(|(_, t)| t.iter().any(|t| t.picks.iter().any(|p| p.enhanced))));
    // A normal match has no rounds.
    assert!(rounds(&d, &json!({ "game_mode": 1, "players": [] })).is_none());
}
