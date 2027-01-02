use engine::chance::{self, Course, Happened, WinChance};
use engine::{data::GameData, matches};
use serde_json::{json, Value};

fn report(sample: &str) -> matches::MatchReport {
    let data: GameData = serde_json::from_str(include_str!("../../src-tauri/data/snapshot.json")).unwrap();
    matches::parse(&data, sample).unwrap()
}

#[test]
fn a_match_starts_even_and_ends_with_its_result() {
    for sample in [include_str!("sample-match.json"), include_str!("sample-match-2.json")] {
        let r = report(sample);
        let c = r.chance.as_ref().unwrap();
        let (first, last) = (c.points.first().unwrap(), c.points.last().unwrap());
        assert_eq!((first.time, first.chance), (0, 50.0));
        assert_eq!((last.time, last.chance), (r.duration_s, if r.winning_team == 0 { 100.0 } else { 0.0 }));
        assert!(c.points.windows(2).all(|w| w[0].time < w[1].time));
        assert!(c.points.iter().all(|p| (0.0..=100.0).contains(&p.chance)));
        // A single kill in the first minutes is no landslide.
        assert!(c.points.iter().filter(|p| p.time < 180).all(|p| (p.chance - 50.0).abs() < 10.0));
    }
}

#[test]
fn every_second_belongs_to_one_moment_and_every_moment_says_what_happened() {
    let r = report(include_str!("sample-match-2.json"));
    let c = r.chance.as_ref().unwrap();
    assert!(c.moments.windows(2).all(|w| (w[0].after - w[0].before).abs() >= (w[1].after - w[1].before).abs()));
    let mut in_time = c.moments.clone();
    in_time.sort_by_key(|m| m.start);
    assert!(in_time.windows(2).all(|w| w[0].end < w[1].start), "two moments at once");
    for m in &c.moments {
        let died = m.deaths[0].len() + m.deaths[1].len();
        println!("{}-{} fight {:?} boss {:?}, {died} died, {} fell: {:.0} -> {:.0}", m.start, m.end, m.fight, m.boss, m.objectives.len(), m.before, m.after);
        assert!(m.fight.is_some() || m.boss.is_some() || died > 0 || !m.objectives.is_empty());
        for i in &m.objectives {
            let at = r.objectives[*i].destroyed_at.unwrap();
            assert!(at >= m.start && at <= m.end);
        }
        for (team, slots) in m.deaths.iter().enumerate() {
            for slot in slots {
                let p = r.players.iter().find(|p| p.slot == *slot).unwrap();
                assert!(p.team as usize == team && p.deaths_at.iter().any(|d| d.time >= m.start && d.time <= m.end));
            }
        }
    }
}

/// A match of 30 minutes in which both teams have the same, but for what `change` does to it.
fn even_match(change: impl Fn(&mut Value)) -> WinChance {
    let snapshot = |time: u32| json!({ "time_stamp_s": time, "net_worth": time * 15, "gold_player": 0, "gold_boss": 0 });
    let stats: Vec<Value> = [180, 360, 540, 720, 900, 1200, 1500, 1800].into_iter().map(snapshot).collect();
    let players: Vec<Value> = (0..12).map(|slot| json!({ "player_slot": slot, "team": slot / 6, "stats": stats, "death_details": [] })).collect();
    let mut info = json!({ "duration_s": 1800, "players": players, "objectives": [], "mid_boss": [] });
    change(&mut info);
    let course = Course::read(&info).unwrap();
    chance::of(&course, &Happened { fights: &[], bosses: vec![], objectives: vec![], deaths: vec![], winner: 0 })
}

fn at(c: &WinChance, time: u32) -> f64 {
    c.points.iter().find(|p| p.time == time).unwrap().chance
}

#[test]
fn what_the_board_shows_moves_the_chance_the_right_way() {
    let even = even_match(|_| {});
    assert!(even.points.iter().filter(|p| p.time < 1800).all(|p| p.chance == 50.0));

    // A walker of the second team falls at 15:00, and its souls come with it.
    let walker = even_match(|m| m["objectives"] = json!([{ "team": 1, "team_objective_id": 6, "destroyed_time_s": 900 }]));
    assert_eq!(at(&walker, 890), 50.0);
    assert!(at(&walker, 900) > 52.0 && at(&walker, 1500) > 52.0);

    // Three of the first team are dead for half a minute.
    let dead = even_match(|m| {
        for slot in 0..3 {
            m["players"][slot]["death_details"] = json!([{ "game_time_s": 1500, "death_duration_s": 30 }]);
        }
    });
    assert!(at(&dead, 1510) < 48.0);
    assert_eq!(at(&dead, 1530), 50.0);

    // The same lead in souls counts for more at 25:00 than at 10:00.
    let richer = even_match(|m| {
        for slot in 0..6 {
            for s in m["players"][slot]["stats"].as_array_mut().unwrap() {
                s["net_worth"] = json!(s["net_worth"].as_f64().unwrap() * 1.1);
            }
        }
    });
    assert!(at(&richer, 600) > 55.0 && at(&richer, 1500) > at(&richer, 600) + 3.0, "{} and {}", at(&richer, 600), at(&richer, 1500));

    // Souls that came with a kill are there from the kill on, not spread over the minutes around it.
    let kill = even_match(|m| {
        m["players"][0]["stats"].as_array_mut().unwrap().iter_mut().skip(5).for_each(|s| {
            s["net_worth"] = json!(s["net_worth"].as_f64().unwrap() + 3000.0);
            s["gold_player"] = json!(3000);
        });
        m["players"][7]["death_details"] = json!([{ "game_time_s": 1100, "death_duration_s": 20 }]);
    });
    assert_eq!(at(&kill, 1090), 50.0);
    assert!(at(&kill, 1100) > 53.0);
}

#[test]
fn a_record_with_gaps_has_no_chance() {
    let mut info = json!({ "duration_s": 1800, "players": [] });
    assert!(Course::read(&info).is_none());
    info["players"] = json!([{ "team": 0, "stats": [{ "time_stamp_s": 180, "net_worth": 1 }] }]);
    assert!(Course::read(&info).is_none());
}

#[test]
fn every_factor_was_measured() {
    assert!(chance::model().matches >= 2000);
    for name in chance::FACTORS {
        assert!(chance::model().weight(name) != 0.0, "{name}");
    }
}
