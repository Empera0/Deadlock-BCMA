use engine::sessions;

fn m(start: u64, dur: u64, won: bool) -> String {
    format!(r#"{{"match_id": {start}, "start_time": {start}, "match_duration_s": {dur}, "game_mode": 1, "abandoned_time_s": 0, "player_match_outcome": {}, "player_deaths": 5}}"#, if won { 1 } else { 2 })
}

#[test]
fn sessions_split_on_an_hour_apart() {
    let day = 1_790_000_000u64;
    // Session one: win, win, loss. Session two (two hours later): loss, loss, win.
    let rows = [
        m(day, 1800, true),
        m(day + 1900, 1800, true),
        m(day + 3800, 1800, false),
        m(day + 5600 + 7200, 1800, false),
        m(day + 5600 + 7200 + 1900, 1800, false),
        m(day + 5600 + 7200 + 3800, 1800, true),
    ];
    let json = format!("[{}]", rows.join(","));
    let r = sessions::sessions(&json, 0, day + 86_400).unwrap();
    let s = &r.sittings;
    assert_eq!((r.matches, s.sessions), (6, 2));
    assert_eq!(s.by_place[0].matches, 2);
    assert_eq!(s.by_place[2].matches, 2);
    // After two wins in a row: one match (the loss); after two losses: one (the win).
    assert_eq!((s.by_streak[1].matches, s.by_streak[1].wins), (1, 0));
    assert_eq!((s.by_streak[3].matches, s.by_streak[3].wins), (1, 1));
    // Too few matches for anything to be clear.
    assert!(s.by_place.iter().chain(&s.by_streak).chain(&s.by_hour).all(|g| !g.clear));
}

#[test]
fn street_brawl_and_old_matches_are_left_out() {
    let now = 1_800_000_000u64;
    let brawl = r#"{"match_id": 1, "start_time": 1799990000, "match_duration_s": 900, "game_mode": 4, "abandoned_time_s": 0, "player_match_outcome": 1}"#;
    let old = r#"{"match_id": 2, "start_time": 1700000000, "match_duration_s": 900, "game_mode": 1, "abandoned_time_s": 0, "player_match_outcome": 1}"#;
    let json = format!("[{brawl},{old},{}]", m(now - 5000, 1800, true));
    assert_eq!(sessions::sessions(&json, 0, now).unwrap().matches, 1);
}
