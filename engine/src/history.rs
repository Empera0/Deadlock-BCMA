//! A player's match history as the statistics service keeps it (deadlock-api `/v1/players/{id}/match-history`), and
//! how to tell a difference between two sets of matches from luck.

use serde_json::Value;

/// The game's numbers for a normal 6 against 6 and for Street Brawl, which plays differently.
pub const NORMAL: u64 = 1;
pub const STREET_BRAWL: u64 = 4;
/// The game's number for the ranked queue.
const RANKED: u64 = 4;

/// A difference this many standard errors wide is called clear. A screen puts some twenty five sets of a player's
/// matches side by side. With the results of four players' years shuffled, 1.5 still named three of them every time,
/// and 2.5 one in every third.
pub const CLEAR_SE: f64 = 2.5;

/// A match of the history.
#[derive(Debug, Clone)]
pub struct Match {
    pub id: u64,
    pub hero_id: u64,
    pub start: u64,
    pub duration_s: u64,
    pub won: bool,
    pub team: u64,
    pub ranked: bool,
    /// The rank badge the match showed for the player, 0 when it showed none.
    pub badge: u32,
    pub kills: u32,
    pub deaths: u32,
    pub assists: u32,
    pub net_worth: u32,
    pub last_hits: u32,
}

impl Match {
    pub fn end(&self) -> u64 {
        self.start + self.duration_s
    }

    fn minutes(&self) -> f64 {
        self.duration_s as f64 / 60.0
    }

    pub fn souls_min(&self) -> f64 {
        self.net_worth as f64 / self.minutes()
    }

    /// Deaths per 10 minutes.
    pub fn deaths_10(&self) -> f64 {
        self.deaths as f64 / self.minutes() * 10.0
    }

    /// Kills and assists per death (per one death when there were none).
    pub fn kda(&self) -> f64 {
        (self.kills + self.assists) as f64 / self.deaths.max(1) as f64
    }

    pub fn last_hits_min(&self) -> f64 {
        self.last_hits as f64 / self.minutes()
    }
}

fn num(row: &Value, key: &str) -> u64 {
    row.get(key).and_then(Value::as_u64).unwrap_or(0)
}

/// Whether the player won. Older matches have no outcome for the player, only the team that won.
pub fn won(row: &Value) -> bool {
    match num(row, "player_match_outcome") {
        0 => row.get("match_result").and_then(Value::as_u64) == row.get("player_team").and_then(Value::as_u64),
        outcome => outcome == 1,
    }
}

/// The matches of one of the game's modes that the player did not leave, oldest first.
pub fn matches(json: &str, game_mode: u64) -> Result<Vec<Match>, String> {
    let rows: Vec<Value> = serde_json::from_str(json).map_err(|e| format!("Unreadable match history: {e}"))?;
    let mut all: Vec<Match> = rows
        .iter()
        .filter(|r| num(r, "game_mode") == game_mode && num(r, "abandoned_time_s") == 0 && num(r, "match_id") > 0)
        .map(|r| {
            let count = |key: &str| num(r, key) as u32;
            Match {
                id: num(r, "match_id"),
                hero_id: num(r, "hero_id"),
                start: num(r, "start_time"),
                duration_s: num(r, "match_duration_s"),
                won: won(r),
                team: num(r, "player_team"),
                ranked: num(r, "match_mode") == RANKED,
                badge: count("ranked_display_badge"),
                kills: count("player_kills"),
                deaths: count("player_deaths"),
                assists: count("player_assists"),
                net_worth: count("net_worth"),
                last_hits: count("last_hits"),
            }
        })
        .collect();
    all.sort_by_key(|m| (m.start, m.id));
    all.dedup_by_key(|m| m.id);
    Ok(all)
}

/// How far the win rate of some matches is from that of the others, in standard errors: `some` and `all` are wins and
/// matches, the first a part of the second.
pub fn wins_apart(some: (u32, u32), all: (u32, u32)) -> f64 {
    let rest = (all.0 - some.0, all.1 - some.1);
    if some.1 == 0 || rest.1 == 0 {
        return 0.0;
    }
    let rate = |(wins, matches): (u32, u32)| wins as f64 / matches as f64;
    let p = rate(all);
    let se = (p * (1.0 - p) * (1.0 / some.1 as f64 + 1.0 / rest.1 as f64)).sqrt();
    if se > 0.0 { (rate(some) - rate(rest)) / se } else { 0.0 }
}
