//! A player's year from their match history.

use engine::data::GameData;
use engine::year::{year, Year};
use serde_json::{json, Value};

const DAY: u64 = 86_400;
/// 2026-01-01 and 2027-01-01, 0:00 UTC.
const Y2026: u64 = 1_767_225_600;
const Y2027: u64 = 1_798_761_600;
const ABRAMS: u64 = 6;
const HAZE: u64 = 13;
const SEVEN: u64 = 2;

fn data() -> GameData {
    serde_json::from_str(include_str!("data/snapshot.json")).unwrap()
}

/// A 35 minute match with 8 deaths, as the service gives it, with some of it changed.
fn played(start: u64, hero: u64, won: bool, change: Value) -> Value {
    let mut row = json!({ "match_id": start, "start_time": start, "hero_id": hero, "game_mode": 1, "match_mode": 1, "abandoned_time_s": 0, "match_duration_s": 2_100,
        "player_team": 0, "match_result": if won { 0 } else { 1 }, "player_match_outcome": if won { 1 } else { 2 },
        "player_kills": 5, "player_deaths": 8, "player_assists": 11, "net_worth": 42_000, "last_hits": 140, "ranked_display_badge": null });
    row.as_object_mut().unwrap().extend(change.as_object().unwrap().clone());
    row
}

fn read(rows: &[Value], picked: Option<i64>, offset: i64) -> Year {
    year(&data(), &Value::from(rows.to_vec()).to_string(), picked, offset).unwrap()
}

#[test]
fn a_year_month_by_month() {
    // A match a day at noon from January on: 31, 28 and 1 day.
    let mut rows: Vec<Value> = (0..60).map(|d| played(Y2026 + d * DAY + DAY / 2, if d % 3 == 0 { HAZE } else { ABRAMS }, d % 2 == 0, json!({}))).collect();
    // None of these is a match of the year: left early, Street Brawl, the same match again, and the year after.
    rows.push(played(Y2026 + 70 * DAY, HAZE, true, json!({ "abandoned_time_s": 900 })));
    rows.push(played(Y2026 + 71 * DAY, HAZE, true, json!({ "game_mode": 4 })));
    rows.push(rows[0].clone());
    rows.extend((0..3).map(|d| played(Y2027 + d * DAY, SEVEN, true, json!({}))));
    let y = read(&rows, None, 0);
    assert_eq!((y.year, y.years.clone()), (2026, vec![(2027, 3), (2026, 60)]), "three matches are too few for a year to start with");
    assert_eq!((y.matches, y.brawl, y.win_pct, y.hours), (60, 1, 50.0, 35.0));
    assert_eq!(y.months.iter().map(|m| (m.matches, m.wins)).take(4).collect::<Vec<_>>(), [(31, 16), (28, 14), (1, 0), (0, 0)]);
    assert_eq!(y.heroes.iter().map(|h| (h.group.label.as_str(), h.group.matches)).collect::<Vec<_>>(), [("Abrams", 40), ("Haze", 20)]);
    assert_eq!((y.heroes[0].souls_min, y.heroes[0].kda), (1_200.0, 2.0));
    assert_eq!((y.other_heroes, y.others.matches, y.ranks.is_none(), y.before), (0, 0, true, None));
    let later = read(&rows, Some(2027), 0);
    assert_eq!((later.year, later.matches, later.before), (2027, 3, Some((60, 50.0))));
    assert_eq!((later.other_heroes, later.others.matches, later.halves.is_none()), (1, 3, true));
    // The days are the player's own: this one starts in 2027 three hours east.
    rows.push(played(Y2027 - 1_800, SEVEN, true, json!({})));
    assert_eq!((read(&rows, Some(2027), 0).matches, read(&rows, Some(2027), 3 * 3_600).matches), (3, 4));
}

#[test]
fn ranks_sides_and_lengths() {
    let rows: Vec<Value> = (0..40)
        .map(|d| {
            let badge = [0, 61, 64, 63][d as usize / 10];
            played(Y2026 + d * DAY, if d < 12 { HAZE } else { d + 50 }, d % 2 == 0, json!({ "match_mode": if d < 30 { 4 } else { 1 }, "ranked_display_badge": badge, "player_team": d % 4 / 2, "match_duration_s": 1_500 + d * 60 }))
        })
        .collect();
    let y = read(&rows, None, 0);
    let ranks = y.ranks.unwrap();
    // The last ten weren't ranked.
    assert_eq!((ranks.first, ranks.last, ranks.best), (61, 64, 64));
    let counts = |groups: &[engine::sessions::Group]| groups.iter().map(|g| (g.label.clone(), g.matches)).collect::<Vec<_>>();
    assert_eq!(counts(&y.by_kind.concat()), [("Ranked matches", 30), ("Matches that aren't ranked", 10), ("Hidden King", 20), ("Archmother", 20), ("Monday to Friday", 28), ("Saturday and Sunday", 12)].map(|(a, b)| (a.to_string(), b)));
    // 25 minutes and a minute longer every time.
    assert_eq!(y.by_length.iter().map(|g| g.matches).collect::<Vec<_>>(), [5, 10, 25]);
    assert_eq!(y.by_hero.iter().map(|g| g.matches).collect::<Vec<_>>(), [12, 0, 28]);
}

#[test]
fn the_halves_are_compared_on_the_same_heroes() {
    // Haze dies less in the second half. Seven makes far more souls, and is played in the second half alone.
    let mut rows: Vec<Value> = (0..40).map(|d| played(Y2026 + d * DAY, HAZE, d % 2 == 0, json!({ "player_deaths": if d < 40 { 9 - d % 3 } else { 0 }, "net_worth": 42_000 + d % 5 * 100 }))).collect();
    rows.extend((40..60).map(|d| played(Y2026 + d * DAY, HAZE, d % 2 == 0, json!({ "player_deaths": 5 - d % 3, "net_worth": 42_000 + d % 5 * 100 }))));
    rows.extend((60..80).map(|d| played(Y2026 + d * DAY, SEVEN, d % 2 == 0, json!({ "net_worth": 90_000 }))));
    let halves = read(&rows, None, 0).halves.unwrap();
    assert_eq!((halves.at, halves.matches, halves.heroes), (Y2026 + 40 * DAY, 60, 1));
    let of = |stat: &str| halves.changes.iter().find(|c| c.stat == stat).unwrap();
    assert!(of("deaths_10").clear && of("deaths_10").better && of("deaths_10").after < of("deaths_10").before);
    assert!(!of("souls_min").clear && (of("souls_min").after - of("souls_min").before).abs() < 5.0);
    assert!(!of("win_rate").clear);
}

#[test]
fn luck_alone_is_seldom_called_clear() {
    let mut seed = 7u64;
    let mut dice = |sides: u64| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (seed >> 33) % sides
    };
    let (players, mut named) = (60, 0);
    for _ in 0..players {
        let mut at = Y2026;
        let rows: Vec<Value> = (0..300)
            .map(|_| {
                at += [2_400, 2_400, 30_000, 100_000][dice(4) as usize];
                let hero = [HAZE, HAZE, ABRAMS, SEVEN, 1, 3, 4, 7, 8, 10][dice(10) as usize];
                played(at, hero, dice(2) == 0, json!({ "match_duration_s": 1_500 + dice(1_500), "player_team": dice(2) }))
            })
            .collect();
        let y = read(&rows, Some(2026), 0);
        let s = &y.sittings;
        // Of a pair, one says what the other does.
        let groups = y.heroes.iter().map(|h| &h.group).chain(&y.by_hero).chain(&y.by_length).chain(y.by_kind.iter().map(|p| &p[0])).chain(&s.by_place).chain(&s.by_streak).chain(&s.by_hour);
        named += groups.filter(|g| g.clear).count();
    }
    assert!(named * 2 <= players, "{named} clear differences for {players} players who win and lose by chance");
}
