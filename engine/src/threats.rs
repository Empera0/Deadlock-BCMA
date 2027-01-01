//! Who kills a build: every hero as it usually is at minutes 10, 20 and 30 of a match, with the build it usually has by
//! then, going all in on the player alone, and the item that keeps the player alive.
//!
//! All of it hits, with the pauses a person makes between two casts. What the player would do about it, their abilities,
//! their healing and their own damage, is not in it.

use std::sync::OnceLock;

use serde::Serialize;

use crate::build::{self, BuildInput, MapBuffs, SLOT_LIMIT};
use crate::combo::{self, Action, ComboInput, ComboResult, TargetInfo};
use crate::data::{GameData, Item};
use crate::deaths::{Hit, SHOOTING};
use crate::kills::{at_souls, measured, NOT_IN_SHOP};
use crate::{parallel, suggest};

/// A hero that needs longer than this leaves the player time to get away: only a kill within it counts, seconds.
pub const IN_TIME: f64 = 6.0;
/// The pause between two ability casts, seconds. With it, no hero kills quicker than the quickest hundredth of its real
/// kills (129,000 kills of minutes 15 to 30, December 2026).
const BEAT: f64 = 0.5;
/// An ability channelled for this long or longer may be better kept for after the shooting, seconds.
const LONG_CHANNEL: f64 = 1.0;
/// Vitality items that do something of their own when the player is hit.
const TRIGGERED: [&str; 3] = ["Weapon Shielding", "Spirit Shielding", "Cheat Death"];
/// How far a kill time worked out without running the fight may be off, seconds.
const ROUGH: f64 = 0.4;
/// The most items tried against one hero for the cheapest that helps, and the most counted against all of them.
const TRIED: usize = 8;
const COUNTED: usize = 8;
/// Items listed per minute, next to the build's own active ones.
const LISTED: usize = 3;
/// What does the damage: this many of the biggest.
const HITS: usize = 5;

/// An item that keeps the player alive.
#[derive(Debug, Clone, Serialize)]
pub struct Saver {
    pub item: String,
    pub name: String,
    pub icon: String,
    pub category: String,
    /// Paid after the component discount; nothing for an active item of the build itself, used as the fight starts.
    pub paid: u32,
    pub owned: bool,
    /// How many heroes no longer kill the player in time.
    pub saves: usize,
}

/// The player's side at a minute.
#[derive(Debug, Clone, Serialize)]
pub struct Stage {
    pub minute: u32,
    pub souls: u32,
    /// The build's items held by then.
    pub items: Vec<String>,
    pub tiers: Vec<u8>,
    pub health: f64,
    pub bullet_resist: f64,
    pub spirit_resist: f64,
    /// How many heroes kill the player in time.
    pub killers: usize,
    /// The build's own active items, then the ones to buy that stop the most heroes for their price.
    pub savers: Vec<Saver>,
}

/// A hero at a minute and what its all-in does to the player.
#[derive(Debug, Clone, Serialize)]
pub struct Cell {
    pub souls: u32,
    /// The items it usually has by then, as `class_name`s.
    pub items: Vec<String>,
    pub kill_time: Option<f64>,
    pub in_time: bool,
    /// The health the player keeps.
    pub left: f64,
    pub hits: Vec<Hit>,
    /// Share of the damage that is bullets and melee, 0 to 1.
    pub gun_share: f64,
    /// For a hero that kills in time, the cheapest item that stops it.
    pub saver: Option<Saver>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Row {
    pub hero_id: u64,
    pub hero: String,
    pub name: String,
    pub icon: String,
    /// One per stage.
    pub cells: Vec<Cell>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Threats {
    /// Matches the heroes were measured in.
    pub matches: u32,
    /// A kill counts within this many seconds.
    pub seconds: f64,
    pub stages: Vec<Stage>,
    pub heroes: Vec<Row>,
}

/// A hero at a minute, and its all-in: what it channels before the shooting, or after it.
struct Attacker {
    build: BuildInput,
    orders: Vec<ComboInput>,
}

impl Attacker {
    fn new(data: &GameData, build: BuildInput, target: &TargetInfo) -> Option<Attacker> {
        let input = ComboInput { beat: BEAT, ..suggest::all_in(data, &build, SHOOTING)? };
        let abilities = combo::simulate_on(data, &build, &input, target.clone()).ok()?.abilities;
        let long = |a: &Action| matches!(a, Action::Ability { index, .. } if abilities.get(*index).is_some_and(|a| a.castable && a.channel >= LONG_CHANNEL));
        let (after, before): (Vec<Action>, Vec<Action>) = input.actions.iter().cloned().partition(long);
        let later = (!after.is_empty()).then(|| ComboInput { actions: before.into_iter().chain(after).collect(), ..input.clone() });
        Some(Attacker { build, orders: std::iter::once(input).chain(later).collect() })
    }

    /// The fight against the player, who uses the given active items as it starts, in the order that kills first, or
    /// that hurts the most when none of them kills.
    fn hit(&self, data: &GameData, target: &TargetInfo, actives: &[Action]) -> Option<ComboResult> {
        let fights = self.orders.iter().filter_map(|input| {
            let mut input = input.clone();
            input.actions.splice(0..0, actives.iter().cloned());
            combo::simulate_on(data, &self.build, &input, target.clone()).ok()
        });
        fights.min_by(|a, b| {
            let (a, b) = ((a.kill_time.unwrap_or(f64::INFINITY), -a.total), (b.kill_time.unwrap_or(f64::INFINITY), -b.total));
            a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1))
        })
    }
}

/// One hero with its build going all in on the player, who uses the given active items as it starts.
pub fn all_in(data: &GameData, hero: BuildInput, me: &BuildInput, actives: &[String]) -> Option<ComboResult> {
    let target = as_target(data, me).ok()?;
    let actives: Vec<Action> = actives.iter().map(|item| Action::EnemyItem { item: item.clone() }).collect();
    Attacker::new(data, hero, &target)?.hit(data, &target, &actives)
}

fn in_time(kill: Option<f64>) -> bool {
    kill.is_some_and(|t| t <= IN_TIME)
}

/// The player as a target.
fn as_target(data: &GameData, me: &BuildInput) -> Result<TargetInfo, String> {
    combo::resolve_target(data, me, &ComboInput { enemy: Some(me.clone()), ..Default::default() })
}

/// The player with one more item, or with an active item of the build in use.
struct Trial<'a> {
    item: &'a Item,
    paid: u32,
    owned: bool,
    target: TargetInfo,
    actives: Vec<Action>,
    /// It does more than add health and resists, so only the fight itself tells what it is worth.
    special: bool,
}

impl Trial<'_> {
    fn saver(&self, saves: usize) -> Saver {
        let i = self.item;
        Saver { item: i.class_name.clone(), name: i.name.clone(), icon: i.icon.clone(), category: i.category.clone(), paid: self.paid, owned: self.owned, saves }
    }

    /// Whether it could stop a hero, by the fight it won without it.
    fn may_stop(&self, without: &ComboResult) -> bool {
        self.special || without.kill_time_on(self.target.health, self.target.bullet_resist, self.target.spirit_resist).is_none_or(|t| t > IN_TIME - ROUGH)
    }

    fn stops(&self, data: &GameData, a: &Attacker) -> bool {
        a.hit(data, &self.target, &self.actives).is_some_and(|r| !in_time(r.kill_time))
    }
}

/// The build's own defensive active items, then everything in the shop that makes the player harder to kill, by price.
fn trials<'a>(data: &'a GameData, me: &BuildInput, target: &TargetInfo) -> Vec<Trial<'a>> {
    let now = build::resolve(data, me);
    let active = |i: &Item| i.active && suggest::DEFENSIVE_ACTIVES.contains(&i.name.as_str());
    let using = |i: &Item| if active(i) { vec![Action::EnemyItem { item: i.class_name.clone() }] } else { vec![] };
    let own = now.owned.iter().filter(|i| active(i)).map(|i| Trial { item: i, paid: 0, owned: true, target: target.clone(), actives: using(i), special: true });
    let inside: Vec<&String> = now.owned.iter().flat_map(|i| &i.components).collect();
    let shop: Vec<&Item> = data
        .items
        .iter()
        .filter(|i| i.cost < NOT_IN_SHOP && !now.owned.iter().any(|o| o.class_name == i.class_name) && !inside.contains(&&i.class_name))
        .collect();
    let mut bought: Vec<Trial> = parallel::map(&shop, |item| {
        let mut build = me.clone();
        build.purchases.push(item.class_name.clone());
        let then = build::resolve(data, &build);
        if then.owned.len() > SLOT_LIMIT {
            return None;
        }
        let with = as_target(data, &build).ok()?;
        let special = active(item) || TRIGGERED.contains(&item.name.as_str());
        let harder = with.health > target.health || with.bullet_resist > target.bullet_resist || with.spirit_resist > target.spirit_resist;
        (special || harder).then(|| Trial { item, paid: then.spent - now.spent, owned: false, target: with, actives: using(item), special })
    })
    .into_iter()
    .flatten()
    .filter(|t| t.paid > 0)
    .collect();
    bought.sort_by_key(|t| t.paid);
    own.chain(bought).collect()
}

/// For each hero that kills in time, the cheapest item that stops it; and the items that stop the most for their price.
fn save(data: &GameData, me: &BuildInput, target: &TargetInfo, killers: &[(&Attacker, &ComboResult)]) -> (Vec<Option<Saver>>, Vec<Saver>) {
    if killers.is_empty() {
        return (vec![], vec![]);
    }
    let trials = trials(data, me, target);
    let cheapest = parallel::map(killers, |(a, without)| {
        trials.iter().filter(|t| t.may_stop(without)).take(TRIED).find(|t| t.stops(data, a)).map(|t| t.saver(1))
    });
    // The ones worth counting: by how many they could stop for their price, and those that do something of their own.
    let mut promising: Vec<(f64, &Trial)> =
        trials.iter().filter(|t| !t.special).map(|t| (killers.iter().filter(|(_, r)| t.may_stop(r)).count() as f64 / t.paid as f64, t)).filter(|x| x.0 > 0.0).collect();
    promising.sort_by(|a, b| b.0.total_cmp(&a.0));
    let counted: Vec<&Trial> = trials.iter().filter(|t| t.special).chain(promising.into_iter().take(COUNTED).map(|x| x.1)).collect();
    let mut best: Vec<Saver> = parallel::map(&counted, |t| t.saver(killers.iter().filter(|(a, without)| t.may_stop(without) && t.stops(data, a)).count()));
    best.retain(|s| s.saves > 0);
    let worth = |s: &Saver| s.saves as f64 / s.paid.max(1) as f64;
    best.sort_by(|a, b| b.owned.cmp(&a.owned).then(worth(b).total_cmp(&worth(a))).then(b.saves.cmp(&a.saves)));
    best.truncate(LISTED + best.iter().filter(|s| s.owned).count());
    (cheapest, best)
}

/// Every hero against the player's build at each minute. With `savers`, also the items that keep the player alive.
pub fn chart(data: &GameData, b: &BuildInput, savers: bool) -> Result<Threats, String> {
    let me = data.hero(&b.hero).ok_or_else(|| format!("Unknown hero: {}", b.hero))?;
    let measured = measured();
    let mut heroes = measured.everyone(data);
    // No hero is in a match twice.
    heroes.retain(|(h, t)| h.id != me.id && t.iter().all(|t| t.build(h).is_some()));
    let minutes: Vec<u32> = heroes.first().map(|(_, t)| t.iter().map(|x| x.minute).collect()).unwrap_or_default();
    let order = OnceLock::new();
    let mut out = Threats {
        matches: measured.matches,
        seconds: IN_TIME,
        stages: vec![],
        heroes: heroes
            .iter()
            .map(|(h, _)| Row { hero_id: h.id, hero: h.class_name.clone(), name: h.name.clone(), icon: h.icon.clone(), cells: vec![] })
            .collect(),
    };
    for (i, minute) in minutes.iter().enumerate() {
        let souls = measured.souls(me.id, i);
        // Statue buffs are as strong as they are by then.
        let b = BuildInput { map: MapBuffs { minute: *minute as f64, ..b.map.clone() }, ..b.clone() };
        let now = at_souls(data, &b, souls, &order)?;
        let target = as_target(data, &now)?;
        let fights: Vec<(Attacker, ComboResult)> = parallel::map(&heroes, |(h, t)| {
            let a = Attacker::new(data, t[i].build(h)?, &target)?;
            let r = a.hit(data, &target, &[])?;
            Some((a, r))
        })
        .into_iter()
        .zip(&heroes)
        .map(|(fight, (h, _))| fight.ok_or_else(|| format!("{} can't be worked out", h.name)))
        .collect::<Result<_, _>>()?;
        let killers: Vec<usize> = (0..fights.len()).filter(|n| in_time(fights[*n].1.kill_time)).collect();
        let (mut found, best) = if savers { save(data, &now, &target, &killers.iter().map(|n| (&fights[*n].0, &fights[*n].1)).collect::<Vec<_>>()) } else { (vec![], vec![]) };
        found.resize(killers.len(), None);
        out.stages.push(Stage {
            minute: *minute,
            souls,
            items: build::resolve(data, &now).owned.iter().map(|i| i.name.clone()).collect(),
            tiers: now.ability_tiers.clone(),
            health: target.health,
            bullet_resist: target.bullet_resist,
            spirit_resist: target.spirit_resist,
            killers: killers.len(),
            savers: best,
        });
        let mut saver_of: Vec<Option<Saver>> = vec![None; fights.len()];
        for (n, saver) in killers.into_iter().zip(found) {
            saver_of[n] = saver;
        }
        for ((row, (a, r)), saver) in out.heroes.iter_mut().zip(fights).zip(saver_of) {
            let mut hits: Vec<Hit> = vec![];
            for s in &r.sources {
                match hits.iter_mut().find(|h| h.name == s.source) {
                    Some(h) => h.amount += s.damage,
                    None => hits.push(Hit { name: s.source.clone(), amount: s.damage }),
                }
            }
            hits.sort_by(|a, b| b.amount.total_cmp(&a.amount));
            hits.truncate(HITS);
            row.cells.push(Cell {
                souls: a.build.souls.unwrap_or(0),
                items: build::resolve(data, &a.build).owned.iter().map(|i| i.class_name.clone()).collect(),
                kill_time: r.kill_time,
                in_time: in_time(r.kill_time),
                left: if r.kill_time.is_some() { 0.0 } else { (target.health - (r.total - r.absorbed)).max(1.0) },
                hits,
                gun_share: r.gun_share(),
                saver,
            });
        }
    }
    Ok(out)
}
