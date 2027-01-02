//! How a player does over a sitting: their matches grouped into sessions (no more than an hour between the end of
//! one and the start of the next), and the win rate by the match's place in the session, after wins and losses in
//! a row, and by the hour of the day. Read from the player's match history alone.

use serde::Serialize;

use crate::history::{self, wins_apart, Match, CLEAR_SE};

/// More than this between the end of a match and the start of the next starts a new session.
const SESSION_GAP_S: u64 = 3600;
/// Matches looked at: the newest, within this many days.
const DAYS: u64 = 180;
/// A group is compared with the other matches when both have this many.
const MIN_MATCHES: u32 = 15;

#[derive(Debug, Clone, Serialize)]
pub struct Group {
    pub label: String,
    pub matches: u32,
    pub wins: u32,
    pub win_pct: f64,
    /// Deaths a match, on average.
    pub deaths: f64,
    /// Points from the overall win rate, and whether these matches differ from the others by more than luck.
    pub diff: f64,
    pub clear: bool,
}

impl Group {
    /// The matches whose place in `all` is kept.
    pub fn of(label: &str, all: &[Match], keep: impl Fn(usize) -> bool) -> Group {
        let count = |list: &[&Match]| (list.iter().filter(|m| m.won).count() as u32, list.len() as u32);
        let every: Vec<&Match> = all.iter().collect();
        let members: Vec<&Match> = every.iter().enumerate().filter(|(i, _)| keep(*i)).map(|(_, m)| *m).collect();
        let (some, all) = (count(&members), count(&every));
        let pct = |(wins, matches): (u32, u32)| wins as f64 / matches.max(1) as f64 * 100.0;
        Group {
            label: label.into(),
            matches: some.1,
            wins: some.0,
            win_pct: pct(some),
            deaths: members.iter().map(|m| m.deaths as f64).sum::<f64>() / some.1.max(1) as f64,
            diff: if some.1 > 0 { pct(some) - pct(all) } else { 0.0 },
            clear: some.1.min(all.1 - some.1) >= MIN_MATCHES && wins_apart(some, all).abs() >= CLEAR_SE,
        }
    }
}

/// Some matches as sittings.
#[derive(Debug, Clone, Serialize)]
pub struct Sittings {
    pub sessions: u32,
    /// By the match's place in its session: 1st, 2nd, 3rd, 4th, 5th and later.
    pub by_place: Vec<Group>,
    /// After a win, two wins in a row, a loss, two losses in a row (in the same session).
    pub by_streak: Vec<Group>,
    /// By the time of day the match started: night, morning, afternoon, evening (local time).
    pub by_hour: Vec<Group>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SessionReport {
    pub matches: u32,
    pub win_pct: f64,
    /// Matches a session on average.
    pub per_session: f64,
    #[serde(flatten)]
    pub sittings: Sittings,
}

/// The sessions of some matches, oldest first; `utc_offset_s` is the player's time zone, seconds east of UTC, for
/// the hours.
pub fn sittings(list: &[Match], utc_offset_s: i64) -> Sittings {
    // Each match with its place in its session.
    let mut place = vec![0usize; list.len()];
    let mut sessions = 0;
    for i in 0..list.len() {
        if i == 0 || list[i].start > list[i - 1].end() + SESSION_GAP_S {
            sessions += 1;
            place[i] = 1;
        } else {
            place[i] = place[i - 1] + 1;
        }
    }
    let before = |i: usize, back: usize, won: bool| place[i] > back && (1..=back).all(|k| list[i - k].won == won);
    let hour = |i: usize| (list[i].start as i64 + utc_offset_s).rem_euclid(86_400) / 3600;
    Sittings {
        sessions,
        by_place: vec![
            Group::of("1st match", list, |i| place[i] == 1),
            Group::of("2nd match", list, |i| place[i] == 2),
            Group::of("3rd match", list, |i| place[i] == 3),
            Group::of("4th match", list, |i| place[i] == 4),
            Group::of("5th match or later", list, |i| place[i] >= 5),
        ],
        by_streak: vec![
            Group::of("After a win", list, |i| before(i, 1, true)),
            Group::of("After two wins in a row", list, |i| before(i, 2, true)),
            Group::of("After a loss", list, |i| before(i, 1, false)),
            Group::of("After two losses in a row", list, |i| before(i, 2, false)),
        ],
        by_hour: vec![
            Group::of("Night (0–6)", list, |i| hour(i) < 6),
            Group::of("Morning (6–12)", list, |i| (6..12).contains(&hour(i))),
            Group::of("Afternoon (12–18)", list, |i| (12..18).contains(&hour(i))),
            Group::of("Evening (18–24)", list, |i| hour(i) >= 18),
        ],
    }
}

/// The sessions of the last half year of a player's match history; `now` is the current Unix time.
pub fn sessions(json: &str, utc_offset_s: i64, now: u64) -> Result<SessionReport, String> {
    let mut list = history::matches(json, history::NORMAL)?;
    list.retain(|m| m.start + DAYS * 86_400 >= now);
    if list.is_empty() {
        return Err("No normal matches in the last half year.".into());
    }
    let sittings = sittings(&list, utc_offset_s);
    let all = Group::of("", &list, |_| true);
    Ok(SessionReport { matches: all.matches, win_pct: all.win_pct, per_session: all.matches as f64 / sittings.sessions as f64, sittings })
}
