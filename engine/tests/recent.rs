use engine::{data::GameData, recent};

fn data() -> GameData {
    serde_json::from_str(include_str!("../../src-tauri/data/snapshot.json")).unwrap()
}

const SAMPLE: &str = include_str!("sample-match.json");
/// A player of the sample match: slot 3 of team 0, with 7 deaths.
const PLAYER: u64 = 412715305;

#[test]
fn picks_the_newest_normal_matches() {
    let history = r#"[
        {"match_id": 1, "start_time": 100, "game_mode": 1, "abandoned_time_s": 0},
        {"match_id": 2, "start_time": 300, "game_mode": 4, "abandoned_time_s": 0},
        {"match_id": 3, "start_time": 200, "game_mode": 1, "abandoned_time_s": 0},
        {"match_id": 4, "start_time": 400, "game_mode": 1, "abandoned_time_s": 600},
        {"match_id": 5, "start_time": 500, "game_mode": 1}
    ]"#;
    assert_eq!(recent::pick(history, 10).unwrap(), vec![5, 3, 1]);
    assert_eq!(recent::pick(history, 2).unwrap(), vec![5, 3]);
}

#[test]
fn reads_the_players_part_of_a_match() {
    let data = data();
    let r = recent::read(&data, SAMPLE, PLAYER).expect("the player is in the match");
    assert_eq!(r.hero_id, 77);
    assert_eq!(r.minutes.len(), 1917usize.div_ceil(60));
    for m in &r.minutes {
        assert!((m.iter().sum::<f64>() - 1.0).abs() < 1e-9, "a minute's shares add up to the whole minute");
    }
    assert!(!r.deaths.is_empty() && r.deaths.len() <= 7);
    assert!(r.deaths.iter().all(|d| (0.0..=1.0).contains(&d.left) && (0.0..=1.0).contains(&d.top)));
    assert!(r.summary.is_some());
    assert!(recent::read(&data, SAMPLE, 1).is_none(), "a player not in the match");
}

#[test]
fn puts_the_matches_together() {
    let data = data();
    let one = recent::read(&data, SAMPLE, PLAYER).unwrap();
    let reads = vec![one.clone(), one.clone(), one];
    let top = recent::TopMinutes { minutes: vec![[0.2, 0.1, 0.1, 0.4, 0.1, 0.05, 0.05]; 40], players: 12, matches: 1 };
    let r = recent::report(&data, &reads, 1, Some(&top), &[]);
    assert_eq!((r.matches, r.skipped, r.rows.len()), (3, 1, 3));
    // Every lesson of the match comes up in all three.
    assert!(!r.lessons.is_empty());
    for l in &r.lessons {
        assert_eq!((l.count, l.of, l.newer + l.older, l.seen.len()), (3, 3, 3, 3));
    }
    assert_eq!(r.timeline.mine.len(), reads_minutes(&reads));
    assert_eq!(r.timeline.mine_matches[0], 3);
    assert!(r.timeline.notes.len() <= 5);
    assert!(r.timeline.notes.iter().all(|n| (n.mine - n.top).abs() >= 4.0));
    let d = &r.deaths;
    let total = d.deaths.len() as u32;
    assert_eq!(total, 3 * reads[0].deaths.len() as u32);
    for counts in [d.by_phase, d.by_half, d.by_side] {
        assert_eq!(counts.iter().sum::<u32>(), total);
    }
    // No item statistics: no item timing.
    assert!(r.timing.is_empty());
    assert_eq!(recent::timed_heroes(&reads), vec![77]);
}

fn reads_minutes(reads: &[recent::Read]) -> usize {
    reads[0].minutes.len().min(45)
}

#[test]
fn averages_minutes_over_the_matches_that_lasted() {
    let a = vec![[1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]; 3];
    let b = vec![[0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0]; 1];
    let (avg, counts) = recent::average_minutes(&[&a, &b]);
    assert_eq!(counts, vec![2, 1, 1]);
    assert_eq!(avg[0][0], 0.5);
    assert_eq!(avg[0][1], 0.5);
    assert_eq!(avg[2][0], 1.0);
}
