//! How a player does over a sitting: their matches grouped into sessions (no more than an hour between the end of
//! one and the start of the next), and the win rate by the match's place in the session, after wins and losses in
//! a row, and by the hour of the day. Read from the player's match history alone.

use serde::Serialize;
use serde_json::Value;

/// More than this between the end of a match and the start of the next starts a new session.
const SESSION_GAP_S: u64 = 3600;
/// Matches looked at: the newest, within this many days.
const DAYS: u64 = 180;
/// A group needs this many matches to be compared, and is called clearly different past this many standard errors.
const MIN_MATCHES: u32 = 15;
const CLEAR_SE: f64 = 1.5;
/// The game modes counted: the normal 6 against 6 (Street Brawl plays differently).
const NORMAL_MODE: u64 = 1;

#[derive(Debug, Clone, Serialize)]
pub struct Group {
    pub label: String,
    pub matches: u32,
    pub wins: u32,
    pub win_pct: f64,
    /// Deaths a match, on average.
    pub deaths: f64,
    /// Points from the overall win rate, and whether that is beyond chance.
    pub diff: f64,
    pub clear: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct SessionReport {
    pub matches: u32,
    pub sessions: u32,
    pub win_pct: f64,
    /// Matches a session on average.
    pub per_session: f64,
    /// By the match's place in its session: 1st, 2nd, 3rd, 4th, 5th and later.
    pub by_place: Vec<Group>,
    /// After a win, two wins in a row, a loss, two losses in a row (in the same session).
    pub by_streak: Vec<Group>,
    /// By the time of day the match started: night, morning, afternoon, evening (local time).
    pub by_hour: Vec<Group>,
    /// The clear differences, worst first, in words.
    pub notes: Vec<String>,
}

struct Row {
    start: u64,
    end: u64,
    won: bool,
    deaths: u32,
}

/// The sessions of a player's match history (deadlock-api `/v1/players/{id}/match-history`); `utc_offset_s` is the
/// player's time zone, seconds east of UTC, for the hours; `now` the current Unix time.
pub fn sessions(json: &str, utc_offset_s: i64, now: u64) -> Result<SessionReport, String> {
    let rows: Vec<Value> = serde_json::from_str(json).map_err(|e| format!("Unreadable match history: {e}"))?;
    let num = |r: &Value, k: &str| r.get(k).and_then(Value::as_u64).unwrap_or(0);
    let mut list: Vec<Row> = rows
        .iter()
        .filter(|r| num(r, "game_mode") == NORMAL_MODE && num(r, "abandoned_time_s") == 0)
        .filter(|r| num(r, "start_time") + DAYS * 86_400 >= now)
        .map(|r| Row {
            start: num(r, "start_time"),
            end: num(r, "start_time") + num(r, "match_duration_s"),
            won: match num(r, "player_match_outcome") {
                0 => r.get("match_result").and_then(Value::as_u64) == r.get("player_team").and_then(Value::as_u64),
                outcome => outcome == 1,
            },
            deaths: num(r, "player_deaths") as u32,
        })
        .collect();
    list.sort_by_key(|r| r.start);
    let total = list.len() as u32;
    if total == 0 {
        return Err("No normal matches in the last half year.".into());
    }
    let wins = list.iter().filter(|r| r.won).count() as u32;
    let overall = wins as f64 / total as f64 * 100.0;

    // Each match with its place in its session and the results before it in the same session.
    let mut place = vec![0usize; list.len()];
    let mut sessions = 0;
    for i in 0..list.len() {
        if i == 0 || list[i].start > list[i - 1].end + SESSION_GAP_S {
            sessions += 1;
            place[i] = 1;
        } else {
            place[i] = place[i - 1] + 1;
        }
    }
    let group = |label: &str, members: &[usize]| -> Group {
        let n = members.len() as u32;
        let w = members.iter().filter(|i| list[**i].won).count() as u32;
        let pct = if n > 0 { w as f64 / n as f64 * 100.0 } else { 0.0 };
        let p = overall / 100.0;
        let se = if n > 0 { (p * (1.0 - p) / n as f64).sqrt() * 100.0 } else { f64::INFINITY };
        Group {
            label: label.into(),
            matches: n,
            wins: w,
            win_pct: pct,
            deaths: if n > 0 { members.iter().map(|i| list[*i].deaths as f64).sum::<f64>() / n as f64 } else { 0.0 },
            diff: pct - overall,
            clear: n >= MIN_MATCHES && (pct - overall).abs() > CLEAR_SE * se,
        }
    };
    let indices = |keep: &dyn Fn(usize) -> bool| -> Vec<usize> { (0..list.len()).filter(|i| keep(*i)).collect() };
    let by_place = vec![
        group("1st match", &indices(&|i| place[i] == 1)),
        group("2nd match", &indices(&|i| place[i] == 2)),
        group("3rd match", &indices(&|i| place[i] == 3)),
        group("4th match", &indices(&|i| place[i] == 4)),
        group("5th match or later", &indices(&|i| place[i] >= 5)),
    ];
    let before = |i: usize, back: usize, won: bool| place[i] > back && (1..=back).all(|k| list[i - k].won == won);
    let by_streak = vec![
        group("After a win", &indices(&|i| before(i, 1, true))),
        group("After two wins in a row", &indices(&|i| before(i, 2, true))),
        group("After a loss", &indices(&|i| before(i, 1, false))),
        group("After two losses in a row", &indices(&|i| before(i, 2, false))),
    ];
    let hour = |i: usize| ((list[i].start as i64 + utc_offset_s).rem_euclid(86_400) / 3600) as u32;
    let by_hour = vec![
        group("Night (0–6)", &indices(&|i| hour(i) < 6)),
        group("Morning (6–12)", &indices(&|i| (6..12).contains(&hour(i)))),
        group("Afternoon (12–18)", &indices(&|i| (12..18).contains(&hour(i)))),
        group("Evening (18–24)", &indices(&|i| hour(i) >= 18)),
    ];
    let mut clear: Vec<&Group> = by_place.iter().chain(&by_streak).chain(&by_hour).filter(|g| g.clear).collect();
    clear.sort_by(|a, b| a.diff.total_cmp(&b.diff));
    let notes = clear
        .iter()
        .map(|g| {
            format!(
                "{}: {}% won in {} matches, {} points {} your {}%.",
                g.label,
                g.win_pct.round(),
                g.matches,
                g.diff.abs().round(),
                if g.diff < 0.0 { "below" } else { "above" },
                overall.round()
            )
        })
        .collect();
    Ok(SessionReport { matches: total, sessions, win_pct: overall, per_session: total as f64 / sessions.max(1) as f64, by_place, by_streak, by_hour, notes })
}
