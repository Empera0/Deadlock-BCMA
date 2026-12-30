use engine::{data::GameData, matches, recent};

fn data() -> GameData {
    serde_json::from_str(include_str!("data/snapshot.json")).unwrap()
}

const SAMPLE: &str = include_str!("sample-match.json");

/// A player of the sample match: slot 3, with 7 deaths.
fn player(data: &GameData) -> u64 {
    matches::parse(data, SAMPLE).unwrap().players.iter().find(|p| p.slot == 3).unwrap().account_id
}

/// Haze is hero 13, Apollo 77.
const HISTORY: &str = r#"[
    {"match_id": 1, "start_time": 100, "game_mode": 1, "abandoned_time_s": 0, "hero_id": 77},
    {"match_id": 2, "start_time": 300, "game_mode": 4, "abandoned_time_s": 0, "hero_id": 13},
    {"match_id": 3, "start_time": 200, "game_mode": 1, "abandoned_time_s": 0, "hero_id": 13},
    {"match_id": 4, "start_time": 400, "game_mode": 1, "abandoned_time_s": 600, "hero_id": 13},
    {"match_id": 5, "start_time": 500, "game_mode": 1, "hero_id": 77},
    {"match_id": 6, "start_time": 600, "game_mode": 1, "hero_id": 77}
]"#;

#[test]
fn picks_the_newest_normal_matches() {
    assert_eq!(recent::pick(HISTORY, 10, None).unwrap(), vec![6, 5, 3, 1]);
    assert_eq!(recent::pick(HISTORY, 2, None).unwrap(), vec![6, 5]);
}

#[test]
fn picks_the_matches_of_one_hero() {
    assert_eq!(recent::pick(HISTORY, 10, Some(77)).unwrap(), vec![6, 5, 1]);
    assert_eq!(recent::pick(HISTORY, 10, Some(13)).unwrap(), vec![3], "neither the other mode nor the match left");
    assert!(recent::pick(HISTORY, 10, Some(1)).unwrap().is_empty());
    // Only a hero with three normal matches is offered on its own.
    let played = recent::played(&data(), HISTORY).unwrap();
    assert_eq!(played.iter().map(|p| (p.hero_id, p.matches)).collect::<Vec<_>>(), vec![(77, 3)]);
    assert_eq!(played[0].name, "Apollo");
}

#[test]
fn the_note_for_a_hero_names_what_keeps_going_wrong() {
    let data = data();
    let one = recent::read(&data, SAMPLE, player(&data)).unwrap();
    assert!(recent::hero_note(&data, &[], vec![]).is_none());
    let note = recent::hero_note(&data, &[one.clone(), one.clone()], vec![]).unwrap();
    assert_eq!((note.matches, note.wins), (2, if one.won { 2 } else { 0 }));
    let lesson = note.lesson.expect("the same match twice repeats its lessons");
    assert_eq!((lesson.count, lesson.of), (2, 2));
    assert!(note.items.is_empty(), "no statistics, no timing");
    assert!(recent::hero_note(&data, &[one], vec![]).unwrap().lesson.is_none(), "once is not a habit");
}

#[test]
fn reads_the_players_part_of_a_match() {
    let data = data();
    let r = recent::read(&data, SAMPLE, player(&data)).expect("the player is in the match");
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
    let one = recent::read(&data, SAMPLE, player(&data)).unwrap();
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
