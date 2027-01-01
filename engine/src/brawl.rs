//! Street Brawl, the game's four-a-side mode: the best of five rounds on one lane, with nothing to farm and no shop.
//! Before each round a player takes three items out of those offered, and gets as many ability points as everyone else.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::data::GameData;
use crate::matches::{int, list};
use crate::order::AP_COST;

/// The modes whose statistics are read.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    #[default]
    Normal,
    StreetBrawl,
}

impl Mode {
    /// A match's mode by the game's number for it.
    pub fn of(game_mode: u64) -> Mode {
        if game_mode == 4 {
            Mode::StreetBrawl
        } else {
            Mode::Normal
        }
    }

    /// Players in a full match.
    pub fn players(self) -> usize {
        match self {
            Mode::Normal => 12,
            Mode::StreetBrawl => 8,
        }
    }
}

/// The ability points a player has had in all by the start of each round. Every ability is unlocked from the start.
const POINTS: [u32; 5] = [6, 12, 17, 22, 32];
/// Matches of an average record pulled into a choice before it is compared.
const PRIOR: f64 = 1_000.0;
/// A choice is compared when it has this many matches, and this share of those at hand: before the first round, where
/// there are many ways to spend the points, and before the later ones.
const MIN_MATCHES: f64 = 300.0;
const MIN_SHARE_FIRST: f64 = 0.02;
const MIN_SHARE: f64 = 0.05;
/// Openings listed.
const OPENINGS: usize = 4;

/// An upgrade: the ability's slot (0 to 3) and the tier it reaches (1 to 3).
pub type Step = (usize, u8);
/// The tier of each of the four abilities.
type Tiers = [u8; 4];

/// A way to spend the first round's points.
#[derive(Debug, Clone, Serialize)]
pub struct Opening {
    pub steps: Vec<Step>,
    pub matches: u64,
    /// Percent of its matches won.
    pub win_rate: f64,
    /// Win rate points above the hero's other openings, pulled toward none when it has few matches.
    pub edge: f64,
    /// More players open this way than any other.
    pub usual: bool,
}

/// Where a hero's ability points do the most in Street Brawl.
#[derive(Debug, Clone, Serialize)]
pub struct Points {
    /// What to take before each round, given what was taken before.
    pub rounds: Vec<Vec<Step>>,
    /// The openings that win the most, the best first, and the usual one.
    pub openings: Vec<Opening>,
}

/// An order players took, with the record of its matches.
struct Order {
    /// Each upgrade with the round it was taken before.
    steps: Vec<(usize, Step)>,
    /// The tiers at the start of each round.
    at: Vec<Tiers>,
    wins: u64,
    matches: u64,
}

impl Order {
    fn read(row: &Value, slots: &[u64]) -> Option<Order> {
        let count = |key: &str| row.get(key).and_then(Value::as_u64);
        let (mut steps, mut tiers, mut spent) = (vec![], Tiers::default(), 0);
        for id in row.get("abilities")?.as_array()? {
            let slot = slots.iter().position(|a| Some(*a) == id.as_u64())?;
            spent += AP_COST.get(tiers[slot] as usize)?;
            tiers[slot] += 1;
            // Everyone has the same points, so the round is the first one this many were there for.
            let round = POINTS.iter().position(|p| spent <= *p)?;
            steps.push((round, (slot, tiers[slot])));
        }
        let rounds = steps.last()?.0 + 1;
        let at = (0..rounds)
            .map(|round| {
                let mut tiers = Tiers::default();
                for (_, (slot, tier)) in steps.iter().filter(|(r, _)| *r <= round) {
                    tiers[*slot] = *tier;
                }
                tiers
            })
            .collect();
        Some(Order { steps, at, wins: count("wins")?, matches: count("matches").filter(|m| *m > 0)? })
    }

    fn taken_before(&self, round: usize) -> Vec<Step> {
        self.steps.iter().filter(|(r, _)| *r == round).map(|(_, step)| *step).collect()
    }
}

/// A choice at the start of a round.
struct Choice {
    tiers: Tiers,
    wins: u64,
    matches: u64,
    edge: f64,
}

/// The choices players made at the start of a round, the best first. Only matches of the same length are compared: an
/// order few players took is mostly seen in short matches, where the better team wins more often than usual.
fn choices(orders: &[&Order], round: usize) -> Vec<Choice> {
    let mut lengths: BTreeMap<usize, (u64, u64)> = BTreeMap::new();
    let mut by_choice: BTreeMap<Tiers, BTreeMap<usize, (u64, u64)>> = BTreeMap::new();
    for o in orders {
        for record in [lengths.entry(o.at.len()).or_default(), by_choice.entry(o.at[round]).or_default().entry(o.at.len()).or_default()] {
            record.0 += o.wins;
            record.1 += o.matches;
        }
    }
    let all: u64 = lengths.values().map(|(_, matches)| matches).sum();
    let mut out: Vec<Choice> = by_choice
        .into_iter()
        .map(|(tiers, records)| {
            let edge = lengths.iter().map(|(length, (wins, matches))| {
                let (average, share) = (*wins as f64 / *matches as f64, *matches as f64 / all as f64);
                let (won, played) = records.get(length).copied().unwrap_or_default();
                let prior = PRIOR * share;
                share * ((won as f64 + prior * average) / (played as f64 + prior) - average)
            });
            Choice { tiers, edge: edge.sum::<f64>() * 100.0, wins: records.values().map(|r| r.0).sum(), matches: records.values().map(|r| r.1).sum() }
        })
        .collect();
    out.sort_by(|a, b| b.edge.total_cmp(&a.edge));
    out
}

/// The upgrades of a choice in the order most of its players took them.
fn steps(orders: &[&Order], round: usize, tiers: Tiers) -> Vec<Step> {
    orders.iter().filter(|o| o.at[round] == tiers).max_by_key(|o| o.matches).map(|o| o.taken_before(round)).unwrap_or_default()
}

/// Where a hero's points win the most, from the API's ability orders in Street Brawl (its rows name the upgrades
/// alone, as nothing is unlocked there); `None` when there are none.
pub fn points(data: &GameData, hero_id: u64, json: &str) -> Result<Option<Points>, String> {
    let hero = data.heroes.iter().find(|h| h.id == hero_id).ok_or("Unknown hero")?;
    let slots: Vec<u64> = hero.abilities.iter().take(4).map(|a| a.id).collect();
    let rows: Vec<Value> = serde_json::from_str(json).map_err(|e| format!("The statistics service answered in an unexpected form: {e}"))?;
    let orders: Vec<Order> = rows.iter().filter_map(|row| Order::read(row, &slots)).collect();
    let mut left: Vec<&Order> = orders.iter().collect();
    let (mut rounds, mut openings) = (vec![], vec![]);
    for round in 0..POINTS.len() {
        left.retain(|o| o.at.len() > round);
        let found = choices(&left, round);
        let Some(usual) = found.iter().max_by_key(|c| c.matches).map(|c| c.tiers) else { break };
        let all: u64 = found.iter().map(|c| c.matches).sum();
        let enough = (all as f64 * if round == 0 { MIN_SHARE_FIRST } else { MIN_SHARE }).max(MIN_MATCHES);
        let known: Vec<&Choice> = found.iter().filter(|c| c.matches as f64 >= enough).collect();
        if round == 0 {
            let listed = known.iter().enumerate().filter(|(i, c)| *i < OPENINGS || c.tiers == usual);
            openings = listed
                .map(|(_, c)| Opening {
                    steps: steps(&left, 0, c.tiers),
                    matches: c.matches,
                    win_rate: c.wins as f64 / c.matches as f64 * 100.0,
                    edge: c.edge,
                    usual: c.tiers == usual,
                })
                .collect();
        }
        let best = known.first().map(|c| c.tiers).unwrap_or(usual);
        rounds.push(steps(&left, round, best));
        left.retain(|o| o.at[round] == best);
    }
    Ok((!rounds.is_empty()).then_some(Points { rounds, openings }))
}

/// An item taken before a round.
#[derive(Debug, Clone, Serialize)]
pub struct Pick {
    pub item: String,
    pub name: String,
    pub icon: String,
    pub category: String,
    pub cost: u32,
    /// It was offered in its stronger version.
    pub enhanced: bool,
    /// Not picked: the game gives an item of the same cost for one that a pick was built from.
    pub given: bool,
}

/// What a player took before a round.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Taken {
    pub picks: Vec<Pick>,
    pub points: Vec<Step>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Round {
    pub duration_s: u32,
    pub winning_team: u32,
}

/// A Street Brawl match, round by round.
#[derive(Debug, Clone, Serialize)]
pub struct Rounds {
    pub rounds: Vec<Round>,
    /// What each player took before each round, by their slot.
    pub taken: Vec<(u32, Vec<Taken>)>,
}

/// Reads the rounds of a match; `None` when it isn't a Street Brawl one.
pub fn rounds(data: &GameData, info: &Value) -> Option<Rounds> {
    if Mode::of(int(info, "game_mode") as u64) != Mode::StreetBrawl {
        return None;
    }
    let rounds: Vec<Round> =
        list(info, "street_brawl_rounds").iter().map(|r| Round { duration_s: int(r, "round_duration_s"), winning_team: int(r, "winning_team") }).collect();
    // Items and points are taken in the break before a round. The breaks share the time the rounds leave, so the middle
    // of each round is known closely enough to tell one break from the next.
    let fought: u32 = rounds.iter().map(|r| r.duration_s).sum();
    let pause = int(info, "duration_s").saturating_sub(fought) / rounds.len().max(1) as u32;
    let middles: Vec<u32> = rounds
        .iter()
        .scan(0, |start, r| {
            let middle = *start + pause + r.duration_s / 2;
            *start += pause + r.duration_s;
            Some(middle)
        })
        .collect();
    let round_at = |time: u32| middles.iter().filter(|m| **m <= time).count().min(rounds.len().saturating_sub(1));
    let taken = list(info, "players")
        .iter()
        .map(|p| {
            let hero = data.heroes.iter().find(|h| h.id == int(p, "hero_id") as u64);
            let mut out = vec![Taken::default(); rounds.len()];
            let mut tiers = Tiers::default();
            let events = list(p, "items");
            let bought: Vec<(&crate::data::Item, &Value)> =
                events.iter().filter_map(|e| data.items.iter().find(|i| i.id == int(e, "item_id") as u64).map(|i| (i, e))).collect();
            for (item, e) in &bought {
                let time = int(e, "game_time_s");
                let used_up = bought.iter().any(|(other, o)| int(o, "sold_time_s") == time && int(o, "flags") & 1 == 1 && other.cost == item.cost);
                let built = bought.iter().any(|(other, o)| int(o, "game_time_s") == time && other.cost > item.cost);
                if let Some(round) = out.get_mut(round_at(time)) {
                    round.picks.push(Pick {
                        item: item.class_name.clone(),
                        name: item.name.clone(),
                        icon: item.icon.clone(),
                        category: item.category.clone(),
                        cost: item.cost,
                        // The upgrades the item has, as bits: the first is the item itself.
                        enhanced: int(e, "upgrade_info") >> 16 & 2 == 2,
                        given: used_up && built,
                    });
                }
            }
            for e in events {
                let Some(slot) = hero.and_then(|h| h.abilities.iter().take(4).position(|a| a.id == int(e, "item_id") as u64)) else { continue };
                tiers[slot] += 1;
                if let Some(round) = out.get_mut(round_at(int(e, "game_time_s"))) {
                    round.points.push((slot, tiers[slot]));
                }
            }
            (int(p, "player_slot"), out)
        })
        .collect();
    Some(Rounds { rounds, taken })
}
