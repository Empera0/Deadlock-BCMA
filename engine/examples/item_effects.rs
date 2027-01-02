//! Measures what each item does for its buyers in a match and writes engine/data/item-effects.json: for everyone
//! together and for each hero with enough buyers, in 6v6 and in Street Brawl, over matches of every rank.
//!
//! - Healing and the damage an item deals itself are in the game's records by the item's name.
//! - What an item blocks and how long it holds enemies is recorded for the player as a whole. It comes from comparing
//!   players with and without the item, hero by hero: least squares over the damage a player took while holding each
//!   item, or over the minutes.
//! - What an item's stats add to its owner's damage comes from the engine: the owner's fight as it stood in the middle
//!   of the time the item was held, with and without the item, times the damage the owner really dealt meanwhile.
//!
//! Run it about once a month: `cargo run --release -p engine --example item_effects -- <cache dir>`. It asks the
//! service for fifteen lists of matches and keeps them packed in the cache directory, so a second run asks for nothing.

use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap};
use std::process::Command;
use std::sync::mpsc;

use engine::build::{BuildInput, Target};
use engine::combo::{self, Action, ComboResult, Kind};
use engine::data::GameData;
use engine::item_effects::{can, protects_allies, Unnamed, COLUMNS, EVERYONE};
use engine::{deaths, parallel, suggest};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// One mode's lists: how the service and the file name it, the days ago they end, and what to hold them to.
struct Plan {
    mode: &'static str,
    days_ago: &'static [u64],
    /// Shorter matches are left out, seconds.
    min_duration_s: u32,
    /// Matches of each list whose fights are played out.
    fights: usize,
    /// A hero's row for an item needs this many buyers.
    min_buyers: f64,
}
const PLANS: [Plan; 2] = [
    Plan { mode: "normal", days_ago: &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10], min_duration_s: 900, fights: 300, min_buyers: 100.0 },
    Plan { mode: "street_brawl", days_ago: &[1, 3, 5, 7, 9], min_duration_s: 300, fights: 200, min_buyers: 60.0 },
];
const MATCHES: u32 = 1_000;
/// A mode with fewer matches than this is not worth measuring by.
const MIN_MATCHES: usize = 2_000;
/// An item with fewer buyers than this is left out.
const MIN_BUYERS: f64 = 200.0;
/// How long the owner shoots in a fight, seconds: one of these for each player. With them, the items that only raise
/// what the gun does (magazine, fire rate, damage) add about what the players with them really deal more; with longer
/// ones, a big magazine is worth twice that.
const SHOOTING: [f64; 4] = [1.5, 2.0, 2.5, 3.0];
/// An item held for less than this is not tried in a fight, seconds.
const MIN_HELD_S: f64 = 60.0;
/// What is worked out by comparing players counts when it is this many times as much as it can be off.
const SURE: f64 = 3.0;
/// How far what an item blocks on one hero is from what it blocks on all, as a share of it: a guess the hero's own
/// players then correct.
const SPREAD: f64 = 0.4;
/// Players of the item are counted as this many more with the average of all heroes, in what its stats add.
const PRIOR: f64 = 5.0;

// ---------- The lists ----------

#[derive(Deserialize)]
struct Match<'a> {
    #[serde(borrow)]
    start_time: Cow<'a, str>,
    duration_s: u32,
    #[serde(borrow)]
    players: Vec<Player<'a>>,
}

#[derive(Deserialize)]
struct Player<'a> {
    hero_id: u64,
    player_slot: u32,
    #[serde(borrow)]
    team: Cow<'a, str>,
    items: Vec<Bought>,
    #[serde(borrow)]
    damage_matrix: Vec<Record<'a>>,
    stats_time_stamp_s: Vec<f64>,
    stats_player_damage: Vec<f64>,
    stats_player_damage_taken: Vec<f64>,
    stats_level: Vec<f64>,
}

#[derive(Deserialize, Serialize)]
struct Bought {
    game_time_s: u32,
    item_id: u64,
    upgrade_id: u64,
    sold_time_s: u32,
    flags: u64,
    imbued_ability_id: u64,
}

#[derive(Deserialize)]
struct Record<'a> {
    #[serde(borrow)]
    stat_type: Cow<'a, str>,
    #[serde(borrow)]
    source: Cow<'a, str>,
    dealer_slot: u32,
    target_slot: u32,
    value: f64,
    lethal: f64,
}

/// A list of matches, one to a line, from the cache directory or from the service.
fn list(dir: &str, plan: &Plan, days_ago: u64, now: u64) -> String {
    let path = format!("{dir}/{}-{days_ago}.ndjson.gz", plan.mode);
    if !std::path::Path::new(&path).exists() {
        // At another hour each day, so that every part of the world is in it.
        let to = now - days_ago * 86_400 - (days_ago * 5 % 24) * 3_600;
        let url = format!(
            "https://api.deadlock-api.com/v1/matches/metadata?min_duration_s={}&game_mode={}&min_unix_timestamp={}\
             &max_unix_timestamp={to}&order_by=match_id&order_direction=desc&limit={MATCHES}&format=ndjson\
             &include_info=true&include_player_items=true&include_player_damage_matrix=true\
             &extra_player_columns=team,player_slot,hero_id,stats.time_stamp_s,stats.player_damage,stats.player_damage_taken,stats.level",
            plan.min_duration_s,
            plan.mode,
            to - 86_400
        );
        let fetch = format!("set -o pipefail; curl -sf --compressed --max-time 180 '{url}' | gzip -1 > '{path}.part' && mv '{path}.part' '{path}'");
        let done = Command::new("bash").args(["-c", &fetch]).status().expect("bash");
        assert!(done.success(), "the service gave no list for {path}");
    }
    let out = Command::new("gzip").args(["-dc", &path]).output().expect("gzip");
    String::from_utf8(out.stdout).expect("text")
}

// ---------- What the records say ----------

/// What an item can be compared over: the damage its owner took while holding it, by kind and in all, in thousands, and
/// the minutes it was held.
const MEASURES: usize = 5;
const TAKEN: usize = 3;
const MINUTES: usize = 4;

/// What each unnamed outcome goes by: what stops a kind of damage by the damage of that kind, the rest of what blocks
/// by all damage, and what holds enemies by time.
fn measure(what: Unnamed) -> usize {
    match what {
        Unnamed::Bullets => 0,
        Unnamed::Spirit => 1,
        Unnamed::Melee => 2,
        Unnamed::Barrier | Unnamed::Immune | Unnamed::Saved | Unnamed::Evaded => TAKEN,
        Unnamed::Stun | Unnamed::Silence | Unnamed::Disarm | Unnamed::Root | Unnamed::Slow => MINUTES,
    }
}

/// What is added up for an item from the matches.
#[derive(Clone, Copy, Default)]
struct Recorded {
    buyers: f64,
    /// Those of them who built it into a bigger item, and who sold it.
    built: f64,
    sold: f64,
    /// By the measures: of the buyers themselves, and of their teammates meanwhile.
    held: [f64; MEASURES],
    near: [f64; MEASURES],
    healing: f64,
    healing_allies: f64,
    healing_cut: f64,
    damage: f64,
    damage_kills: f64,
    damage_other: f64,
}

impl Recorded {
    fn add(&mut self, o: &Recorded) {
        self.buyers += o.buyers;
        self.built += o.built;
        self.sold += o.sold;
        (0..MEASURES).for_each(|m| self.held[m] += o.held[m]);
        (0..MEASURES).for_each(|m| self.near[m] += o.near[m]);
        self.healing += o.healing;
        self.healing_allies += o.healing_allies;
        self.healing_cut += o.healing_cut;
        self.damage += o.damage;
        self.damage_kills += o.damage_kills;
        self.damage_other += o.damage_other;
    }
}

/// What the items' stats add, added up over the fights played out.
#[derive(Clone, Copy, Default)]
struct Added {
    players: f64,
    by_kind: [f64; 3],
}

/// The kinds of damage that stats raise, as the records group them. The first three measures are of the same kinds.
const KINDS: [&str; 3] = ["Bullet", "Ability", "Melee"];
const OUTCOMES: usize = Unnamed::ALL.len();

/// The sums least squares needs for one hero's players, one set of them for each measure. A player's line has what the
/// whole match was by that measure, then that while each item was held, and while teammates held each item that can
/// protect others.
struct Fit {
    size: usize,
    players: f64,
    xx: Vec<f64>,
    xy: Vec<[f64; OUTCOMES]>,
    yy: [f64; OUTCOMES],
}
/// How the records mark an item that went into a bigger one. It has the time of that where others have the time they were
/// sold.
const BUILT_IN: u64 = 1;
/// The columns of a line before the items: the minutes of the match, the measure, and the two multiplied.
const MATCH: usize = 3;

impl Fit {
    fn new(size: usize) -> Fit {
        Fit { size, players: 0.0, xx: vec![0.0; size * size], xy: vec![[0.0; OUTCOMES]; size], yy: [0.0; OUTCOMES] }
    }

    fn player(&mut self, line: &[(usize, f64)], y: &[f64; OUTCOMES]) {
        self.players += 1.0;
        for (i, a) in line {
            for (j, b) in line {
                self.xx[i * self.size + j] += a * b;
            }
            for k in 0..OUTCOMES {
                self.xy[*i][k] += a * y[k];
            }
        }
        for k in 0..OUTCOMES {
            self.yy[k] += y[k] * y[k];
        }
    }

    fn add(&mut self, o: &Fit) {
        self.players += o.players;
        self.xx.iter_mut().zip(&o.xx).for_each(|(a, b)| *a += b);
        for (a, b) in self.xy.iter_mut().zip(&o.xy) {
            (0..OUTCOMES).for_each(|k| a[k] += b[k]);
        }
        (0..OUTCOMES).for_each(|k| self.yy[k] += o.yy[k]);
    }
}

/// Everything read from some matches.
#[derive(Default)]
struct Part {
    matches: usize,
    days: Vec<String>,
    players: BTreeMap<u64, f64>,
    recorded: BTreeMap<(u64, usize), Recorded>,
    /// By measure and hero.
    fits: BTreeMap<(usize, u64), Fit>,
    added: BTreeMap<(u64, usize), Added>,
}

impl Part {
    fn add(&mut self, o: Part) {
        self.matches += o.matches;
        self.days.extend(o.days);
        for (hero, n) in o.players {
            *self.players.entry(hero).or_default() += n;
        }
        for (key, r) in o.recorded {
            self.recorded.entry(key).or_default().add(&r);
        }
        for (key, f) in o.fits {
            self.fits.entry(key).or_insert_with(|| Fit::new(f.size)).add(&f);
        }
        for (key, a) in o.added {
            let to = self.added.entry(key).or_default();
            to.players += a.players;
            (0..3).for_each(|i| to.by_kind[i] += a.by_kind[i]);
        }
    }
}

/// What the matches are read with.
struct Reader {
    data: GameData,
    /// Where each item is in the list, by its id.
    by_id: HashMap<u64, usize>,
    /// The items by the length of their class names, the longest first: one name can start another.
    by_name: Vec<(String, usize)>,
    /// The items that can protect teammates.
    allies: Vec<usize>,
    /// Health and resists of the average hero by minute.
    enemy: Vec<(f64, Target)>,
}

impl Reader {
    fn new() -> Reader {
        let data: GameData = serde_json::from_str(include_str!("../../src-tauri/data/snapshot.json")).unwrap();
        let by_id = data.items.iter().enumerate().map(|(i, item)| (item.id, i)).collect();
        let mut by_name: Vec<(String, usize)> = data.items.iter().enumerate().map(|(i, item)| (item.class_name.clone(), i)).collect();
        by_name.sort_by_key(|(name, _)| std::cmp::Reverse(name.len()));
        let allies = (0..data.items.len()).filter(|i| protects_allies(&data.items[*i])).collect();
        let typical: Value = serde_json::from_str(include_str!("../data/typical-heroes.json")).unwrap();
        let mut sums: BTreeMap<u64, (f64, [f64; 3])> = BTreeMap::new();
        for row in typical["heroes"].as_object().unwrap().values().flat_map(|rows| rows.as_array().unwrap()) {
            let sum = sums.entry(row["minute"].as_u64().unwrap()).or_default();
            sum.0 += 1.0;
            ["health", "bullet_resist", "spirit_resist"].iter().enumerate().for_each(|(i, key)| sum.1[i] += row[key].as_f64().unwrap());
        }
        let enemy = sums
            .into_iter()
            .map(|(minute, (n, s))| (minute as f64, Target { health: s[0] / n, bullet_resist: s[1] / n, spirit_resist: s[2] / n }))
            .collect();
        Reader { data, by_id, by_name, allies, enemy }
    }

    /// The item a record's source belongs to: the source is its class name, or starts with it.
    fn item_of(&self, source: &str) -> Option<usize> {
        let rest = |name: &str| source.strip_prefix(name).is_some_and(|r| r.is_empty() || r.starts_with(['_', '/']));
        self.by_name.iter().find(|(name, _)| rest(name)).map(|(_, i)| *i)
    }

    /// The average hero at a minute, to fight against.
    fn enemy_at(&self, minute: f64) -> Target {
        let after = self.enemy.iter().position(|(m, _)| *m >= minute).unwrap_or(self.enemy.len() - 1).max(1);
        let ((from, a), (to, b)) = (&self.enemy[after - 1], &self.enemy[after]);
        let way = ((minute - from) / (to - from)).clamp(0.0, 1.0);
        let between = |a: f64, b: f64| a + (b - a) * way;
        Target {
            health: between(a.health, b.health),
            bullet_resist: between(a.bullet_resist, b.bullet_resist),
            spirit_resist: between(a.spirit_resist, b.spirit_resist),
        }
    }

    fn read(&self, plan: &Plan, lines: &[(usize, &str)]) -> Part {
        let items = self.data.items.len();
        let size = MATCH + items + self.allies.len();
        let mut out = Part::default();
        let mut sources: HashMap<String, Option<usize>> = HashMap::new();
        let unnamed: HashMap<&str, usize> = Unnamed::ALL.iter().enumerate().map(|(k, u)| (u.recorded(), k)).collect();
        for (number, line) in lines {
            let m: Match = match serde_json::from_str(line) {
                Ok(m) => m,
                Err(e) => panic!("a match that can't be read: {e}"),
            };
            let end = m.duration_s;
            out.matches += 1;
            out.days.push(m.start_time.chars().take(10).collect());
            let team: HashMap<u32, &str> = m.players.iter().map(|p| (p.player_slot, p.team.as_ref())).collect();
            // The times each player held each item, seconds.
            let held: Vec<BTreeMap<usize, Vec<(u32, u32)>>> = m
                .players
                .iter()
                .map(|p| {
                    let mut all: BTreeMap<usize, Vec<(u32, u32)>> = BTreeMap::new();
                    for b in &p.items {
                        if let Some(i) = self.by_id.get(&b.item_id) {
                            let until = if b.sold_time_s > 0 { b.sold_time_s } else { end };
                            all.entry(*i).or_default().push((b.game_time_s, until.max(b.game_time_s)));
                        }
                    }
                    all
                })
                .collect();
            // The damage each player took from enemy heroes by kind, and the share of all its damage taken in some time.
            let mut taken: HashMap<u32, [f64; 3]> = HashMap::new();
            for p in &m.players {
                for r in p.damage_matrix.iter().filter(|r| r.dealer_slot == p.player_slot && r.stat_type == "damage") {
                    if let Some(k) = KINDS.iter().position(|k| *k == r.source).filter(|_| team.get(&r.target_slot).is_some_and(|t| *t != p.team.as_ref())) {
                        taken.entry(r.target_slot).or_default()[k] += r.value / 1_000.0;
                    }
                }
            }
            let measured = |p: &Player, times: &[(u32, u32)]| -> [f64; MEASURES] {
                let at = |time: f64| at(&p.stats_time_stamp_s, &p.stats_player_damage_taken, time);
                let share = times.iter().map(|(a, b)| at(*b as f64) - at(*a as f64)).sum::<f64>() / at(f64::MAX).max(1.0);
                let [bullets, spirit, melee] = taken.get(&p.player_slot).copied().unwrap_or_default().map(|x| x * share);
                [bullets, spirit, melee, bullets + spirit + melee, times.iter().map(|(a, b)| (b - a) as f64).sum::<f64>() / 60.0]
            };
            for (p, mine) in m.players.iter().zip(&held) {
                *out.players.entry(p.hero_id).or_default() += 1.0;
                let mates: Vec<(&Player, &BTreeMap<usize, Vec<(u32, u32)>>)> = m.players.iter().zip(&held).filter(|(o, _)| o.team == p.team && o.player_slot != p.player_slot).collect();
                let sum = |all: Vec<[f64; MEASURES]>| all.iter().fold([0.0; MEASURES], |a, b| std::array::from_fn(|i| a[i] + b[i]));
                let mut named: BTreeMap<usize, Recorded> = mine
                    .iter()
                    .map(|(i, t)| {
                        let near = if self.allies.contains(i) { sum(mates.iter().map(|(o, _)| measured(o, t)).collect()) } else { [0.0; MEASURES] };
                        let gone = p.items.iter().find(|b| b.item_id == self.data.items[*i].id && b.sold_time_s > 0).map(|b| b.flags & BUILT_IN == BUILT_IN);
                        let ended = |way: bool| (gone == Some(way)) as u32 as f64;
                        (*i, Recorded { buyers: 1.0, built: ended(true), sold: ended(false), held: measured(p, t), near, ..Default::default() })
                    })
                    .collect();
                let mut y = [0.0; OUTCOMES];
                let mut by_kind = [0.0; 3];
                for r in p.damage_matrix.iter().filter(|r| r.dealer_slot == p.player_slot) {
                    let other = team.get(&r.target_slot).is_none_or(|t| *t != p.team.as_ref());
                    let (source, to_hero) = (r.source.as_ref(), team.contains_key(&r.target_slot));
                    if matches!(r.stat_type.as_ref(), "mitigated_by_source" | "crowd_control") {
                        if let Some(k) = unnamed.get(source) {
                            y[*k] += if r.stat_type == "crowd_control" { r.value / 1_000.0 } else { r.value };
                        }
                        continue;
                    }
                    if r.stat_type == "damage" && to_hero && other {
                        if let Some(k) = KINDS.iter().position(|k| *k == source) {
                            by_kind[k] += r.value;
                            continue;
                        }
                    }
                    if !source.starts_with("upgrade") {
                        continue;
                    }
                    let item = *sources.entry(source.to_string()).or_insert_with(|| self.item_of(source));
                    // An item the player never had came from somewhere else, like an enemy's item thrown back.
                    let Some(of) = item.and_then(|i| named.get_mut(&i)) else { continue };
                    match r.stat_type.as_ref() {
                        "healing" | "regen" if !other => {
                            of.healing += r.value;
                            if r.target_slot != p.player_slot {
                                of.healing_allies += r.value;
                            }
                        }
                        "heal_prevented" if other && to_hero => of.healing_cut += r.value,
                        "damage" if other && to_hero => {
                            of.damage += r.value;
                            of.damage_kills += r.lethal;
                        }
                        "damage" if !to_hero => of.damage_other += r.value,
                        _ => {}
                    }
                }
                let whole = measured(p, &[(0, end)]);
                let near: Vec<[f64; MEASURES]> = self.allies.iter().map(|i| sum(mates.iter().filter_map(|(_, h)| h.get(i)).map(|t| measured(p, t)).collect())).collect();
                for measure in 0..MEASURES {
                    let mut line = vec![(0, whole[MINUTES])];
                    if measure != MINUTES {
                        line.extend([(1, whole[measure]), (2, whole[measure] * whole[MINUTES])]);
                    }
                    line.extend(named.iter().map(|(i, r)| (MATCH + i, r.held[measure])));
                    line.extend(near.iter().enumerate().filter(|(_, n)| n[measure] > 0.0).map(|(k, n)| (MATCH + items + k, n[measure])));
                    out.fits.entry((measure, p.hero_id)).or_insert_with(|| Fit::new(size)).player(&line, &y);
                }
                for (i, r) in &named {
                    out.recorded.entry((p.hero_id, *i)).or_default().add(r);
                }
                if *number < plan.fights {
                    for (i, added) in self.added(p, mine, by_kind) {
                        let to = out.added.entry((p.hero_id, i)).or_default();
                        to.players += 1.0;
                        (0..3).for_each(|k| to.by_kind[k] += added[k]);
                    }
                }
            }
        }
        out
    }

    /// What the stats of each item added to the player's damage to heroes in this match.
    fn added(&self, p: &Player, mine: &BTreeMap<usize, Vec<(u32, u32)>>, by_kind: [f64; 3]) -> Vec<(usize, [f64; 3])> {
        let stats: Vec<Value> = p.stats_time_stamp_s.iter().zip(&p.stats_level).map(|(t, l)| json!({ "time_stamp_s": t, "level": l })).collect();
        let root = json!({ "match_info": { "players": [{ "player_slot": p.player_slot, "hero_id": p.hero_id, "items": p.items, "stats": stats }] } });
        let dealt = |time: f64| at(&p.stats_time_stamp_s, &p.stats_player_damage, time);
        let whole = dealt(f64::MAX).max(1.0);
        let seconds = SHOOTING[p.player_slot as usize % SHOOTING.len()];
        let mut out = vec![];
        for (i, times) in mine {
            let (from, to) = *times.iter().max_by_key(|(a, b)| b - a).unwrap();
            if ((to - from) as f64) < MIN_HELD_S {
                out.push((*i, [0.0; 3]));
                continue;
            }
            let item = &self.data.items[*i];
            let middle = (from + to) / 2;
            let Some(mut build) = deaths::build_in_match(&self.data, &root, p.player_slot, middle) else { continue };
            if !build.purchases.contains(&item.class_name) {
                continue;
            }
            build.target = self.enemy_at(middle as f64 / 60.0);
            let mut without = build.clone();
            without.purchases.retain(|c| c != &item.class_name);
            let (Some(with), Some(without)) = (fight(&self.data, &build, seconds, &item.name), fight(&self.data, &without, seconds, &item.name)) else { continue };
            let share: f64 = times.iter().map(|(a, b)| dealt(*b as f64) - dealt(*a as f64)).sum::<f64>() / whole;
            out.push((*i, [0, 1, 2].map(|k| if with[k] > 0.0 { (1.0 - without[k] / with[k]).max(-1.0) * by_kind[k] * share } else { 0.0 })));
        }
        out
    }
}

/// A value of the player's snapshots at a time, between the two around it.
fn at(times: &[f64], values: &[f64], time: f64) -> f64 {
    let Some(after) = times.iter().position(|t| *t >= time) else { return values.last().copied().unwrap_or(0.0) };
    let (t0, v0) = if after == 0 { (0.0, 0.0) } else { (times[after - 1], values[after - 1]) };
    v0 + (values[after] - v0) * (time - t0) / (times[after] - t0).max(1.0)
}

/// Gun, spirit and melee damage of a build's fight, without what the item in question deals itself. Bonuses that need
/// something to happen first count for half: the fight is played with all of them off and with all of them on.
fn fight(data: &GameData, b: &BuildInput, seconds: f64, except: &str) -> Option<[f64; 3]> {
    let by_kind = |r: &ComboResult| [Kind::Bullet, Kind::Spirit, Kind::Melee].map(|kind| r.sources.iter().filter(|s| s.kind == kind && s.source != except).map(|s| s.damage).sum::<f64>());
    let mut input = suggest::all_in(data, b, seconds)?;
    let off = combo::simulate(data, b, &input).ok()?;
    let conditions: Vec<Action> =
        off.usable_items.iter().filter(|i| i.condition && !i.item.starts_with("hero:")).map(|i| Action::Condition { item: i.item.clone(), count: i.max_count }).collect();
    let off = by_kind(&off);
    if conditions.is_empty() {
        return Some(off);
    }
    input.actions.splice(0..0, conditions);
    let on = by_kind(&combo::simulate(data, b, &input).ok()?);
    Some([0, 1, 2].map(|k| (off[k] + on[k]) / 2.0))
}

// ---------- Comparing players ----------

/// The inverse of a symmetric matrix.
fn invert(mut a: Vec<Vec<f64>>) -> Vec<Vec<f64>> {
    let n = a.len();
    let mut out: Vec<Vec<f64>> = (0..n).map(|i| (0..n).map(|j| (i == j) as u32 as f64).collect()).collect();
    for i in 0..n {
        let top = (i..n).max_by(|p, q| a[*p][i].abs().total_cmp(&a[*q][i].abs())).unwrap();
        a.swap(i, top);
        out.swap(i, top);
        let by = a[i][i];
        a[i].iter_mut().for_each(|x| *x /= by);
        out[i].iter_mut().for_each(|x| *x /= by);
        let (row, inverse) = (a[i].clone(), out[i].clone());
        for r in (0..n).filter(|r| *r != i) {
            let f = a[r][i];
            if f != 0.0 {
                a[r].iter_mut().zip(&row).for_each(|(x, y)| *x -= f * y);
                out[r].iter_mut().zip(&inverse).for_each(|(x, y)| *x -= f * y);
            }
        }
    }
    out
}

/// What each item brings of one measure's outcomes, worked out from the players with and without it.
struct Worked {
    /// By column of a player's line: what one of the measure brings, and the standard error of that.
    everyone: Vec<[(f64, f64); OUTCOMES]>,
    /// What to add to a column for a hero's own players.
    heroes: BTreeMap<(u64, usize, usize), f64>,
}

fn work_out(reader: &Reader, fits: &[(u64, &Fit)], measured: usize) -> Worked {
    let size = fits[0].1.size;
    // Each hero has matches of its own; the items are everyone's. The heroes come after the columns of a line, whose
    // first ones are left empty.
    let n = size + fits.len() * MATCH;
    let place = |h: usize, c: usize| if c < MATCH { size + h * MATCH + c } else { c };
    let (mut xx, mut xy, mut yy, mut players) = (vec![vec![0.0; n]; n], vec![[0.0; OUTCOMES]; n], [0.0; OUTCOMES], 0.0);
    for (h, (_, f)) in fits.iter().enumerate() {
        players += f.players;
        for i in 0..size {
            for j in 0..size {
                xx[place(h, i)][place(h, j)] += f.xx[i * size + j];
            }
            (0..OUTCOMES).for_each(|k| xy[place(h, i)][k] += f.xy[i][k]);
        }
        (0..OUTCOMES).for_each(|k| yy[k] += f.yy[k]);
    }
    (0..n).for_each(|i| xx[i][i] += 1e-3);
    let inverse = invert(xx);
    let w: Vec<[f64; OUTCOMES]> = inverse.iter().map(|row| std::array::from_fn(|k| row.iter().zip(&xy).map(|(a, b)| a * b[k]).sum())).collect();
    let left: [f64; OUTCOMES] = std::array::from_fn(|k| (yy[k] - w.iter().zip(&xy).map(|(a, b)| a[k] * b[k]).sum::<f64>()) / (players - n as f64));

    // A hero's own players move it from what the item does for everyone, the more of them the further.
    let numbered: Vec<(usize, &(u64, &Fit))> = fits.iter().enumerate().collect();
    let heroes = parallel::map(&numbered, |(h, (hero, f))| {
        let mut moved = vec![];
        for (k, what) in Unnamed::ALL.iter().enumerate().filter(|(_, what)| measure(**what) == measured) {
            let usual: Vec<f64> = (0..size).map(|c| w[place(*h, c)][k]).collect();
            let through: Vec<f64> = (0..size).map(|i| (0..size).map(|j| f.xx[i * size + j] * usual[j]).sum()).collect();
            let noise = ((f.yy[k] - (0..size).map(|i| usual[i] * (2.0 * f.xy[i][k] - through[i])).sum::<f64>()) / f.players).max(1e-9);
            let gives = |c: usize| c >= MATCH && usual[c] > 0.0 && reader.data.items.get(c - MATCH).is_some_and(|i| can(i, *what));
            let free: Vec<usize> = (0..size).filter(|c| f.xx[c * size + c] > 0.0 && (*c < MATCH || gives(*c))).collect();
            let mut a: Vec<Vec<f64>> = free.iter().map(|i| free.iter().map(|j| f.xx[i * size + j] / noise).collect()).collect();
            for (i, c) in free.iter().enumerate() {
                a[i][i] += if *c < MATCH { 1e-9 } else { 1.0 / (SPREAD * usual[*c]).powi(2) };
            }
            let b: Vec<f64> = free.iter().map(|i| (f.xy[*i][k] - through[*i]) / noise).collect();
            moved.extend(free.iter().zip(invert(a)).filter(|(c, _)| **c >= MATCH).map(|(c, row)| ((*hero, k, *c), row.iter().zip(&b).map(|(x, y)| x * y).sum::<f64>())));
        }
        moved
    });
    let everyone = (0..size).map(|i| std::array::from_fn(|k| (w[i][k], (inverse[i][i] * left[k]).max(0.0).sqrt()))).collect();
    Worked { everyone, heroes: heroes.into_iter().flatten().collect() }
}

/// How far off what is worked out can be for a match, by outcome: what it says of the items that do nothing of the
/// kind.
fn off(reader: &Reader, worked: &[Worked], items: &BTreeMap<usize, (Recorded, Added)>) -> [f64; OUTCOMES] {
    std::array::from_fn(|k| {
        let m = measure(Unnamed::ALL[k]);
        let (mut buyers, mut sum) = (0.0, 0.0);
        for (i, (r, _)) in items.iter().filter(|(i, (r, _))| r.buyers >= MIN_BUYERS && !can(&reader.data.items[**i], Unnamed::ALL[k])) {
            buyers += r.buyers;
            sum += r.buyers * (worked[m].everyone[MATCH + i][k].0 * r.held[m] / r.buyers).powi(2);
        }
        (sum / f64::max(buyers, 1.0)).sqrt()
    })
}

/// How well the comparing does, on the items that always give a resist: what they block goes with their own number and
/// the damage that came through, so the two should be the same way apart for all of them.
fn check(reader: &Reader, worked: &[Worked], items: &BTreeMap<usize, (Recorded, Added)>) {
    for (what, modifier) in [(Unnamed::Bullets, "MODIFIER_VALUE_BULLET_ARMOR_DAMAGE_RESIST"), (Unnamed::Spirit, "MODIFIER_VALUE_TECH_RESIST"), (Unnamed::Melee, "MODIFIER_VALUE_MELEE_RESIST")] {
        let (k, m) = (Unnamed::ALL.iter().position(|u| *u == what).unwrap(), measure(what));
        let mut ratios: Vec<f64> = items
            .iter()
            .filter(|(_, (r, _))| r.buyers >= 5.0 * MIN_BUYERS)
            .filter_map(|(i, _)| {
                let resist = reader.data.items[*i].props.iter().filter(|p| p.section == "innate" && p.modifier.as_deref() == Some(modifier)).map(|p| p.value / 100.0).sum::<f64>();
                (resist > 0.0).then(|| worked[m].everyone[MATCH + i][k].0 / (1_000.0 * resist / (1.0 - resist)))
            })
            .collect();
        ratios.sort_by(f64::total_cmp);
        let at = |p: f64| ratios[((ratios.len() - 1) as f64 * p).round() as usize];
        println!("  {what:?}: {} items block {:.2} times what their number says of the damage from heroes alone, half of them {:.2} to {:.2}, all {:.2} to {:.2}", ratios.len(), at(0.5), at(0.25), at(0.75), at(0.0), at(1.0));
    }
}

// ---------- The file ----------

fn rounded(name: &str, x: f64) -> f64 {
    if matches!(name, "minutes" | "built" | "sold" | "stun" | "silence" | "disarm" | "root" | "slow") { (x * 10.0).round() / 10.0 } else { x.round() }
}

/// What a mode's lists hold, in the file's shape.
fn mode(reader: &Reader, plan: &Plan, dir: &str, now: u64) -> String {
    let begun = std::time::Instant::now();
    let mut all = Part::default();
    std::thread::scope(|scope| {
        // The next list is unpacked while this one is read.
        let (send, lists) = mpsc::sync_channel(1);
        scope.spawn(move || plan.days_ago.iter().for_each(|d| send.send(list(dir, plan, *d, now)).unwrap()));
        for text in lists {
            let lines: Vec<(usize, &str)> = text.lines().filter(|l| !l.trim().is_empty()).enumerate().collect();
            let parts: Vec<&[(usize, &str)]> = lines.chunks(lines.len().div_ceil(16).max(1)).collect();
            parallel::map(&parts, |lines| reader.read(plan, lines)).into_iter().for_each(|p| all.add(p));
        }
    });
    println!("{}: {} matches read in {:.0} s", plan.mode, all.matches, begun.elapsed().as_secs_f64());
    assert!(all.matches >= MIN_MATCHES, "too few matches to measure by");

    let items = &reader.data.items;
    let mut everyone: BTreeMap<usize, (Recorded, Added)> = BTreeMap::new();
    for ((_, i), r) in &all.recorded {
        everyone.entry(*i).or_default().0.add(r);
    }
    for ((_, i), a) in &all.added {
        let to = &mut everyone.entry(*i).or_default().1;
        to.players += a.players;
        (0..3).for_each(|k| to.by_kind[k] += a.by_kind[k]);
    }
    let worked: Vec<Worked> = parallel::map(&(0..MEASURES).collect::<Vec<_>>(), |m| {
        let fits: Vec<(u64, &Fit)> = all.fits.iter().filter(|((measure, _), _)| measure == m).map(|((_, hero), f)| (*hero, f)).collect();
        work_out(reader, &fits, *m)
    });
    let off = off(reader, &worked, &everyone);
    println!("  what the comparing says of items that do nothing of the kind: {}", Unnamed::ALL.iter().zip(off).map(|(u, x)| format!("{u:?} {x:.1}")).collect::<Vec<_>>().join(", "));
    check(reader, &worked, &everyone);

    let row = |i: usize, hero: u64, r: &Recorded, a: &Added| -> Vec<f64> {
        let item = &items[i];
        let of = |x: f64| x / r.buyers;
        let usual = &everyone[&i];
        let per_fight = |k: usize| {
            let all = if usual.1.players > 0.0 { usual.1.by_kind[k] / usual.1.players } else { 0.0 };
            if hero == EVERYONE { all } else { (a.by_kind[k] + PRIOR * all) / (a.players + PRIOR) }.max(0.0)
        };
        let mut unnamed: BTreeMap<&str, f64> = BTreeMap::new();
        for (k, what) in Unnamed::ALL.iter().enumerate().filter(|(_, what)| can(item, **what)) {
            let m = measure(*what);
            // What the nth thing of the lines does for everyone counts when it is clearly more than nothing.
            let sure = |n: usize, held: f64| {
                let (value, error) = worked[m].everyone[n][k];
                value * held > SURE * ((error * held).powi(2) + off[k].powi(2)).sqrt()
            };
            let (own, usual) = (MATCH + i, &usual.0);
            if sure(own, usual.held[m] / usual.buyers) {
                let value = worked[m].everyone[own][k].0 + worked[m].heroes.get(&(hero, k, own)).copied().unwrap_or(0.0);
                *unnamed.entry(what.column()).or_default() += value.max(0.0) * of(r.held[m]);
            }
            if let Some(near) = reader.allies.iter().position(|a| *a == i).map(|a| MATCH + items.len() + a).filter(|n| sure(*n, usual.near[m] / usual.buyers)) {
                let value = worked[m].everyone[near][k].0 * of(r.near[m]);
                *unnamed.entry(what.column()).or_default() += value;
                *unnamed.entry("blocked_allies").or_default() += value;
            }
        }
        let values = COLUMNS.map(|name| match name {
            "buyers" => r.buyers,
            "minutes" => of(r.held[MINUTES]),
            "built" => 100.0 * of(r.built),
            "sold" => 100.0 * of(r.sold),
            "healing" => of(r.healing),
            "healing_allies" => of(r.healing_allies),
            "healing_cut" => of(r.healing_cut),
            "damage" => of(r.damage),
            "damage_kills" => of(r.damage_kills),
            "damage_other" => of(r.damage_other),
            "stats_gun" => per_fight(0),
            "stats_spirit" => per_fight(1),
            "stats_melee" => per_fight(2),
            _ => unnamed.get(name).copied().unwrap_or(0.0),
        });
        let mut values: Vec<f64> = COLUMNS.iter().zip(values).map(|(name, x)| rounded(name, x)).collect();
        while values.last() == Some(&0.0) {
            values.pop();
        }
        values
    };
    let text = |row: &[f64]| format!("[{}]", row.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(","));
    let mut lines = vec![];
    let mut rows = 0;
    for (i, (r, a)) in everyone.iter().filter(|(_, (r, _))| r.buyers >= MIN_BUYERS) {
        let mut of = vec![format!("\"{EVERYONE}\":{}", text(&row(*i, EVERYONE, r, a)))];
        for ((hero, _), r) in all.recorded.iter().filter(|((_, item), r)| item == i && r.buyers >= plan.min_buyers) {
            let a = all.added.get(&(*hero, *i)).copied().unwrap_or_default();
            of.push(format!("\"{hero}\":{}", text(&row(*i, *hero, r, &a))));
        }
        rows += of.len();
        lines.push(format!("      \"{}\": {{{}}}", items[*i].class_name, of.join(",")));
    }
    println!("{} items, {rows} rows, {:.0} s", lines.len(), begun.elapsed().as_secs_f64());
    let players: Vec<String> = all.players.iter().map(|(hero, n)| format!("\"{hero}\":{n}")).collect();
    format!(
        "{{\n    \"matches\": {},\n    \"from\": \"{}\",\n    \"to\": \"{}\",\n    \"players\": {{{}}},\n    \"items\": {{\n{}\n    }}\n  }}",
        all.matches,
        all.days.iter().min().unwrap(),
        all.days.iter().max().unwrap(),
        players.join(","),
        lines.join(",\n")
    )
}

fn main() {
    let dir = std::env::args().nth(1).expect("a cache directory");
    std::fs::create_dir_all(&dir).unwrap();
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    let reader = Reader::new();
    let about = "What each item does for a buyer in a match, on average, by item and hero id (0 is everyone together), in the order of `columns`. Trailing zeros are left out. Written by examples/item_effects.rs.";
    let modes: Vec<String> = PLANS.iter().map(|plan| format!("  \"{}\": {}", plan.mode, mode(&reader, plan, &dir, now))).collect();
    let text = format!("{{\n  \"about\": {},\n  \"columns\": {},\n{}\n}}\n", json!(about), json!(COLUMNS), modes.join(",\n"));
    std::fs::write(concat!(env!("CARGO_MANIFEST_DIR"), "/data/item-effects.json"), &text).unwrap();
    println!("{} KB written", text.len() / 1_000);
}
