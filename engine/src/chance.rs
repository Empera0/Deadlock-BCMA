//! How likely each team was to win at any moment of a match, and which fights, kills, bosses and buildings moved that
//! the most.
//!
//! The chance is read off the board: the soul lead, the buildings each team had lost, who was dead and who held the
//! rejuvenator. How much each of them counts was measured on thousands of matches of every rank
//! (`examples/win_chance.rs` writes `data/win-chance.json`). The heroes and the players are not in it: two teams with
//! the same board have the same chance.

use crate::fights::Fight;
use crate::matches::{int, list, num};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::LazyLock;

/// What the chance is made of, in the order of the weights. The soul lead is in tenths of all souls on the map. What
/// ends in `_later` is that number times the minutes played, in twenties, and in `_late` times the minutes past the
/// thirtieth, in twenties: a lead counts for more and more until about then, and for less again once the builds fill up.
pub const FACTORS: [&str; 12] =
    ["lead", "lead_later", "lead_late", "guardians", "walkers", "base_guardians", "lanes_late", "shrines", "shrines_late", "patron", "dead_later", "rejuvenator"];
/// Past this minute the weights stay as they are: too few matches get there.
const LAST_MINUTE: f64 = 60.0;

/// How long a rejuvenator counts for the team that took it, seconds.
const REJUVENATOR_S: u32 = 240;
/// The chance is worked out this often, seconds.
const STEP_S: u32 = 10;
/// Kills, buildings and bosses this close to each other are one moment of the match, seconds.
const TOGETHER_S: u32 = 12;
/// A building or a boss that falls this long after a team fight is what the fight was turned into, seconds.
const AFTER_S: u32 = 45;
/// This close to the end of the record the match is over, seconds.
const OVER_S: u32 = 3;
/// A moment that moved the chance by less than this is left out, percentage points.
const NOTABLE: f64 = 3.0;

/// The measured weights.
#[derive(Debug, Clone, Deserialize)]
pub struct Model {
    pub matches: u32,
    /// By the names of `FACTORS`.
    weights: std::collections::BTreeMap<String, f64>,
}

impl Model {
    pub fn weight(&self, factor: &str) -> f64 {
        self.weights.get(factor).copied().unwrap_or(0.0)
    }
}

pub fn model() -> &'static Model {
    static MODEL: LazyLock<Model> = LazyLock::new(|| serde_json::from_str(include_str!("../data/win-chance.json")).expect("win-chance.json"));
    &MODEL
}

#[derive(Debug, Clone, Copy, Default)]
struct Souls {
    all: f64,
    /// Out of those, what came with kills and with buildings: the souls that come all at once.
    kills: f64,
    buildings: f64,
}

/// What a match's chances are read off.
#[derive(Debug, Clone)]
pub struct Course {
    duration: u32,
    /// The times of the game's snapshots, from 0 on.
    times: Vec<u32>,
    /// By team: its souls at those times.
    souls: [Vec<Souls>; 2],
    /// By team: when its players died and how long each was dead, in order.
    deaths: [Vec<(u32, u32)>; 2],
    /// Buildings that fell: when, whose, and which of `BUILDINGS`.
    fallen: Vec<(u32, usize, usize)>,
    /// When a rejuvenator was taken, and by which team.
    rejuvenators: Vec<(u32, usize)>,
}

/// The place of a building among the factors: guardians, walkers, base guardians, shrines, the patron's first form.
fn building(id: u64) -> Option<usize> {
    match id {
        1..=4 => Some(0),
        5..=8 => Some(1),
        12..=15 => Some(2),
        10 | 11 => Some(3),
        9 => Some(4),
        _ => None,
    }
}

impl Course {
    /// Reads a match's record; `None` without two full teams and the game's snapshots of them.
    pub fn read(info: &Value) -> Option<Course> {
        let players = list(info, "players");
        let times: Vec<u32> = list(players.first()?, "stats").iter().map(|s| int(s, "time_stamp_s")).collect();
        let full = |team: u32| players.iter().filter(|p| int(p, "team") == team).count() == 6;
        if times.is_empty() || players.len() != 12 || !full(0) || !full(1) {
            return None;
        }
        let mut souls = [vec![Souls::default(); times.len() + 1], vec![Souls::default(); times.len() + 1]];
        let mut deaths = [vec![], vec![]];
        for p in players {
            let team = int(p, "team") as usize;
            let stats = list(p, "stats");
            if stats.len() != times.len() || stats.iter().zip(&times).any(|(s, t)| int(s, "time_stamp_s") != *t) {
                return None;
            }
            for (sum, s) in souls[team][1..].iter_mut().zip(stats) {
                sum.all += num(s, "net_worth");
                sum.kills += num(s, "gold_player") + num(s, "gold_player_orbs");
                sum.buildings += num(s, "gold_boss") + num(s, "gold_boss_orb");
            }
            deaths[team].extend(list(p, "death_details").iter().map(|d| (int(d, "game_time_s"), int(d, "death_duration_s"))));
        }
        for d in &mut deaths {
            d.sort_unstable();
        }
        let fallen = list(info, "objectives")
            .iter()
            .filter(|o| int(o, "destroyed_time_s") > 0)
            .filter_map(|o| Some((int(o, "destroyed_time_s"), int(o, "team").min(1) as usize, building(o.get("team_objective_id")?.as_u64()?)?)))
            .collect();
        let rejuvenators = list(info, "mid_boss").iter().filter(|b| int(b, "destroyed_time_s") > 0).map(|b| (int(b, "destroyed_time_s"), int(b, "team_claimed").min(1) as usize)).collect();
        Some(Course { duration: int(info, "duration_s"), times: std::iter::once(0).chain(times).collect(), souls, deaths, fallen, rejuvenators })
    }

    pub fn duration(&self) -> u32 {
        self.duration
    }

    /// A team's souls at a moment. Between two snapshots, what came with kills and with buildings is put where the kills
    /// and the buildings were, and the rest is spread evenly.
    fn souls_at(&self, team: usize, time: u32) -> f64 {
        let i = self.times.partition_point(|t| *t < time).clamp(1, self.times.len() - 1);
        let (from, to) = (self.times[i - 1], self.times[i]);
        let (a, b) = (self.souls[team][i - 1], self.souls[team][i]);
        let even = (time.saturating_sub(from) as f64 / (to - from).max(1) as f64).min(1.0);
        let share = |moments: &mut dyn Iterator<Item = u32>| {
            let (mut so_far, mut all) = (0, 0);
            for t in moments.filter(|t| *t > from && *t <= to) {
                all += 1;
                so_far += (t <= time) as u32;
            }
            if all == 0 { even } else { so_far as f64 / all as f64 }
        };
        let (kills, buildings) = (b.kills - a.kills, b.buildings - a.buildings);
        a.all
            + (b.all - a.all - kills - buildings) * even
            + kills * share(&mut self.deaths[1 - team].iter().map(|d| d.0))
            + buildings * share(&mut self.fallen.iter().filter(|f| f.1 != team).map(|f| f.0))
    }

    /// The factors at a moment, each from the first team's side.
    pub fn factors(&self, time: u32) -> [f64; FACTORS.len()] {
        let minute = (time as f64 / 60.0).min(LAST_MINUTE);
        let (later, late) = (minute / 20.0, (minute - 30.0).max(0.0) / 20.0);
        let (own, other) = (self.souls_at(0, time), self.souls_at(1, time));
        // Before the first snapshot there are so few souls that a single kill would look like a big lead.
        let first = self.times[1];
        let total = own + other + if time < first { self.souls_at(0, first) + self.souls_at(1, first) - own - other } else { 0.0 };
        let lead = 10.0 * (own - other) / total.max(1.0);
        let side = |team: usize| if team == 0 { 1.0 } else { -1.0 };
        let mut buildings = [0.0; 5];
        for (_, owner, which) in self.fallen.iter().filter(|f| f.0 <= time) {
            buildings[*which] -= side(*owner);
        }
        let dead = |team: usize| self.deaths[team].iter().filter(|(at, seconds)| *at <= time && time < at + seconds).count() as f64;
        let down = dead(1) - dead(0);
        let held: f64 = self.rejuvenators.iter().filter(|r| r.0 <= time && time < r.0 + REJUVENATOR_S).map(|r| side(r.1)).sum();
        let [guardians, walkers, base, shrines, patron] = buildings;
        [lead, lead * later, lead * late, guardians, walkers, base, (walkers + base) * late, shrines, shrines * late, patron, down * later, held]
    }

    /// The first team's chance to win at a moment, percent.
    fn chance(&self, model: &Model, time: u32) -> f64 {
        let sum: f64 = FACTORS.iter().zip(self.factors(time)).map(|(name, x)| model.weight(name) * x).sum();
        100.0 / (1.0 + (-sum).exp())
    }
}

/// The first team's chance to win at a moment.
#[derive(Debug, Clone, Serialize)]
pub struct Point {
    pub time: u32,
    /// Percent.
    pub chance: f64,
}

/// A moment that moved the chance: a team fight with what it was turned into, a pick, a boss, a building.
#[derive(Debug, Clone, Serialize)]
pub struct Moment {
    pub start: u32,
    pub end: u32,
    /// Which of the match's team fights it was.
    pub fight: Option<usize>,
    /// Which of the match's mid bosses fell in it.
    pub boss: Option<usize>,
    /// By team: the slots of the players who died in it.
    pub deaths: [Vec<u32>; 2],
    /// Which of the match's objectives fell in it, by their place in the report.
    pub objectives: Vec<usize>,
    /// The first team's chance just before it and right after it, percent.
    pub before: f64,
    pub after: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct WinChance {
    /// The matches the weights were measured on.
    pub matches: u32,
    pub points: Vec<Point>,
    /// From the one that moved the chance the most to the one that moved it the least.
    pub moments: Vec<Moment>,
}

/// What happened in a match, as the report has it.
pub struct Happened<'a> {
    pub fights: &'a [Fight],
    /// Times of the mid bosses.
    pub bosses: Vec<u32>,
    /// Times of the objectives, `None` for the ones still standing.
    pub objectives: Vec<Option<u32>>,
    /// Every death: when, the slot, and the team.
    pub deaths: Vec<(u32, u32, usize)>,
    pub winner: usize,
}

/// The chance through the match and the moments that moved it.
pub fn of(course: &Course, happened: &Happened) -> WinChance {
    let model = model();
    let end = course.duration;
    // The match itself says who won it: the patron falls a second or two before the record ends.
    let result = if happened.winner == 0 { 100.0 } else { 0.0 };
    let at = |time: u32| if time + OVER_S >= end { result } else { course.chance(model, time) };
    let points = (0..end).step_by(STEP_S as usize).chain([end]).map(|time| Point { time, chance: at(time) }).collect();

    // Everything that happened, in order. Whatever happens while a team fight is on belongs to that moment too.
    enum What {
        Fight(usize),
        Death(u32, usize),
        Objective(usize),
        Boss(usize),
    }
    let mut events: Vec<(u32, What)> = vec![];
    events.extend(happened.fights.iter().enumerate().map(|(i, f)| (f.start, What::Fight(i))));
    events.extend(happened.deaths.iter().map(|d| (d.0, What::Death(d.1, d.2))));
    events.extend(happened.objectives.iter().enumerate().filter_map(|(i, t)| t.map(|t| (t, What::Objective(i)))));
    events.extend(happened.bosses.iter().enumerate().map(|(i, t)| (*t, What::Boss(i))));
    events.sort_by_key(|e| e.0);
    let mut moments: Vec<Moment> = vec![];
    for (time, what) in events {
        let fell = matches!(what, What::Objective(_) | What::Boss(_));
        let near = |m: &Moment| time <= m.end + if fell && m.fight.is_some() { AFTER_S } else if m.fight.is_some() { 0 } else { TOGETHER_S };
        if !moments.last().is_some_and(near) {
            moments.push(Moment { start: time, end: time, fight: None, boss: None, deaths: [vec![], vec![]], objectives: vec![], before: 0.0, after: 0.0 });
        }
        let m = moments.last_mut().unwrap();
        m.end = m.end.max(time);
        match what {
            What::Fight(i) => {
                let size = |i: usize| happened.fights[i].sides.iter().map(|s| s.present.len()).sum::<usize>();
                m.end = m.end.max(happened.fights[i].end);
                // Of two fights at once, the bigger one gives the moment its name.
                m.fight = m.fight.filter(|other| size(*other) >= size(i)).or(Some(i));
            }
            What::Death(slot, team) => m.deaths[team.min(1)].push(slot),
            What::Objective(i) => m.objectives.push(i),
            What::Boss(i) => m.boss = Some(i),
        }
    }
    for m in &mut moments {
        m.before = at(m.start.saturating_sub(1));
        m.after = at(m.end);
    }
    moments.retain(|m| (m.after - m.before).abs() >= NOTABLE);
    moments.sort_by(|a, b| (b.after - b.before).abs().total_cmp(&(a.after - a.before).abs()));
    WinChance { matches: model.matches, points, moments }
}
