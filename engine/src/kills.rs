//! Who a combo kills: every hero as it usually stands at minutes 10, 20 and 30 of a match, against the player's build
//! as far as the souls of that minute carry it, and the item that would finish those who live through the combo.
//!
//! The heroes' souls, health and resists are measured from high-rank matches (examples/typical_heroes.rs). Their
//! shields, heals and active items are not in it.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use crate::build::{self, BuildInput, MapBuffs, Target, SLOT_LIMIT};
use crate::combo::{self, Action, ComboInput};
use crate::data::{GameData, Hero, Item};
use crate::order::{self, AP_COST};
use crate::{calc, parallel};

/// Items of this cost are only in Street Brawl.
pub(crate) const NOT_IN_SHOP: u32 = 9_999;
/// An item can do this much more to a hero than to the one it was tried on first, who may resist it better.
const SPREAD: f64 = 1.6;
/// The most items tried on one hero, and the most counted over all of them, per minute.
const TRIED: usize = 8;
const COUNTED: usize = 10;
/// Items listed per minute.
const LISTED: usize = 3;

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct Typical {
    pub minute: u32,
    pub souls: f64,
    pub health: f64,
    pub bullet_resist: f64,
    pub spirit_resist: f64,
    build: Option<Usual>,
}

/// The build a hero usually has by a minute.
#[derive(Debug, Clone, Deserialize)]
struct Usual {
    souls: f64,
    items: Vec<String>,
    tiers: Vec<u8>,
    #[serde(default)]
    imbues: BTreeMap<String, usize>,
}

impl Typical {
    pub fn build(&self, hero: &Hero) -> Option<BuildInput> {
        let b = self.build.as_ref()?;
        Some(BuildInput {
            hero: hero.class_name.clone(),
            purchases: b.items.clone(),
            souls: Some(b.souls as u32),
            ability_tiers: b.tiers.clone(),
            imbues: b.imbues.clone(),
            map: MapBuffs { minute: self.minute as f64, ..Default::default() },
            ..Default::default()
        })
    }
}

#[derive(Debug, Default, Deserialize)]
pub(crate) struct Measured {
    pub matches: u32,
    heroes: BTreeMap<u64, Vec<Typical>>,
}

impl Measured {
    /// The heroes measured at every minute, and no others: the columns of a table then count the same ones.
    pub fn everyone<'a>(&'a self, data: &'a GameData) -> Vec<(&'a Hero, &'a Vec<Typical>)> {
        let minutes = self.heroes.values().map(Vec::len).max().unwrap_or(0);
        data.heroes.iter().filter_map(|h| Some((h, self.heroes.get(&h.id).filter(|t| t.len() == minutes)?))).collect()
    }

    /// The souls a hero usually has at the minute of an index. One too new to be measured has those of the middle hero.
    pub fn souls(&self, hero: u64, i: usize) -> u32 {
        let mut all: Vec<f64> = self.heroes.values().filter_map(|t| t.get(i)).map(|t| t.souls).collect();
        all.sort_by(f64::total_cmp);
        self.heroes.get(&hero).and_then(|t| t.get(i)).map(|t| t.souls).or(all.get(all.len() / 2).copied()).unwrap_or(0.0) as u32
    }
}

pub(crate) fn measured() -> &'static Measured {
    static MEASURED: OnceLock<Measured> = OnceLock::new();
    MEASURED.get_or_init(|| serde_json::from_str(include_str!("../data/typical-heroes.json")).unwrap_or_default())
}

/// An item that finishes heroes the combo leaves alive.
#[derive(Debug, Clone, Serialize)]
pub struct Closer {
    pub item: String,
    pub name: String,
    pub icon: String,
    pub category: String,
    /// Paid after the component discount.
    pub paid: u32,
    /// How many more heroes die with it.
    pub kills: usize,
}

/// The player's side at a minute.
#[derive(Debug, Clone, Serialize)]
pub struct Stage {
    pub minute: u32,
    pub souls: u32,
    /// The build's items held by then.
    pub items: Vec<String>,
    pub tiers: Vec<u8>,
    pub kills: usize,
    /// The items that kill the most more heroes for their price, the best first.
    pub closers: Vec<Closer>,
}

/// What the combo does to a hero at a minute.
#[derive(Debug, Clone, Serialize)]
pub struct Cell {
    pub health: f64,
    pub bullet_resist: f64,
    pub spirit_resist: f64,
    pub left: f64,
    pub kill_time: Option<f64>,
    /// The cheapest item that finishes the hero.
    pub closer: Option<Closer>,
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
pub struct KillChart {
    /// Matches the heroes were measured in.
    pub matches: u32,
    pub stages: Vec<Stage>,
    pub heroes: Vec<Row>,
}

fn cost(tiers: &[u8]) -> u32 {
    tiers.iter().map(|t| AP_COST.iter().take(*t as usize).sum::<u32>()).sum()
}

/// The build as far as some souls carry it: its items in order while they can be paid, and the ability tiers its
/// points pay for. With no tiers set, or not enough points for them yet, the points go in the order that helps the
/// build most.
pub(crate) fn at_souls(data: &GameData, b: &BuildInput, souls: u32, order: &OnceLock<Vec<order::OrderStep>>) -> Result<BuildInput, String> {
    let whole = BuildInput { upto: None, active: vec![], souls: Some(souls), ..b.clone() };
    let purchases = build::resolve(data, &whole).steps.into_iter().take_while(|s| s.total_spent <= souls).map(|s| s.item).collect();
    let mut out = BuildInput { purchases, ..whole };
    let slots = data.hero(&b.hero).map(|h| h.abilities.len().min(4)).unwrap_or(4);
    let mut wanted = b.ability_tiers.clone();
    wanted.resize(slots, 0);
    if wanted.iter().all(|t| *t == 0) {
        wanted = vec![AP_COST.len() as u8; slots];
    }
    let points = calc::compute(data, &out)?.ability_points;
    out.ability_tiers = if cost(&wanted) <= points {
        wanted
    } else {
        let mut tiers = vec![0; slots];
        let steps = order.get_or_init(|| order::ability_order(data, b).map(|o| o.steps).unwrap_or_default());
        for s in steps.iter().filter(|s| s.tier <= wanted[s.index]) {
            let mut next = tiers.clone();
            next[s.index] = s.tier;
            if cost(&next) > points {
                break;
            }
            tiers = next;
        }
        tiers
    };
    Ok(out)
}

/// The combo against a target: the damage that reaches its health, and when it dies.
fn hit(data: &GameData, b: &BuildInput, combo: &ComboInput, target: &Typical) -> Option<(f64, Option<f64>)> {
    let target = Target { health: target.health, bullet_resist: target.bullet_resist, spirit_resist: target.spirit_resist };
    let r = combo::simulate(data, &BuildInput { target, ..b.clone() }, combo).ok()?;
    Some((r.total - r.absorbed, r.kill_time))
}

/// One more item: the build with it, and the combo with it used first when it has to be used.
struct Trial<'a> {
    item: &'a Item,
    paid: u32,
    build: BuildInput,
    combo: ComboInput,
    /// What it adds to the damage against the hero it was tried on first.
    gain: f64,
}

impl Trial<'_> {
    fn closer(&self, kills: usize) -> Closer {
        let i = self.item;
        Closer { item: i.class_name.clone(), name: i.name.clone(), icon: i.icon.clone(), category: i.category.clone(), paid: self.paid, kills }
    }
}

/// Everything in the shop the build could take next, by price, with what it adds against the target.
fn trials<'a>(data: &'a GameData, b: &BuildInput, combo: &ComboInput, target: &Typical) -> Vec<Trial<'a>> {
    let now = build::resolve(data, b);
    let Some((before, _)) = hit(data, b, combo, target) else { return vec![] };
    let inside: Vec<&String> = now.owned.iter().flat_map(|i| &i.components).collect();
    let shop: Vec<&Item> = data
        .items
        .iter()
        .filter(|i| i.cost < NOT_IN_SHOP && !now.owned.iter().any(|o| o.class_name == i.class_name) && !inside.contains(&&i.class_name))
        .collect();
    let mut out: Vec<Trial> = parallel::map(&shop, |item| {
        // An item imbued into an ability is tried in each one it can go into.
        let into: Vec<Option<usize>> = match item.imbue.as_str() {
            "" => vec![None],
            "imbue_active_non_ult" => (0..3).map(Some).collect(),
            _ => (0..4).map(Some).collect(),
        };
        let mut build = b.clone();
        build.purchases.push(item.class_name.clone());
        let then = build::resolve(data, &build);
        if then.owned.len() > SLOT_LIMIT {
            return None;
        }
        let mut combo = combo.clone();
        if item.active {
            combo.actions.insert(0, Action::Item { item: item.class_name.clone() });
        }
        into.into_iter()
            .filter_map(|ability| {
                let mut build = build.clone();
                build.imbues.extend(ability.map(|i| (item.class_name.clone(), i)));
                let (damage, _) = hit(data, &build, &combo, target)?;
                Some(Trial { item, paid: then.spent - now.spent, build, combo: combo.clone(), gain: damage - before })
            })
            .max_by(|a, b| a.gain.total_cmp(&b.gain))
    })
    .into_iter()
    .flatten()
    .filter(|t| t.gain > 0.0 && t.paid > 0)
    .collect();
    out.sort_by(|a, b| a.paid.cmp(&b.paid).then(b.gain.total_cmp(&a.gain)));
    out
}

/// The cheapest item that finishes each hero left alive, and the ones that finish the most of them for their price.
fn close(data: &GameData, b: &BuildInput, combo: &ComboInput, alive: &[(&Typical, f64)]) -> (Vec<Option<Closer>>, Vec<Closer>) {
    let mut by_left: Vec<&(&Typical, f64)> = alive.iter().collect();
    by_left.sort_by(|a, b| a.1.total_cmp(&b.1));
    let Some(middle) = by_left.get(by_left.len() / 2) else { return (vec![], vec![]) };
    let trials = trials(data, b, combo, middle.0);
    let kills = |t: &Trial, target: &Typical, left: f64| t.gain * SPREAD >= left && hit(data, &t.build, &t.combo, target).is_some_and(|(_, time)| time.is_some());
    let cheapest = parallel::map(alive, |(target, left)| {
        trials.iter().filter(|t| t.gain * SPREAD >= *left).take(TRIED).find(|t| kills(t, target, *left)).map(|t| t.closer(1))
    });
    let mut strongest: Vec<&Trial> = trials.iter().collect();
    strongest.sort_by(|a, b| b.gain.total_cmp(&a.gain));
    let counted: Vec<&Trial> = trials
        .iter()
        .filter(|t| strongest.iter().take(COUNTED).any(|s| s.item.class_name == t.item.class_name) || cheapest.iter().flatten().any(|c| c.item == t.item.class_name))
        .collect();
    let mut best: Vec<Closer> = parallel::map(&counted, |t| t.closer(alive.iter().filter(|(target, left)| kills(t, target, *left)).count()));
    best.retain(|c| c.kills > 0);
    let worth = |c: &Closer| c.kills as f64 / c.paid as f64;
    best.sort_by(|a, b| worth(b).total_cmp(&worth(a)).then(b.kills.cmp(&a.kills)));
    best.truncate(LISTED);
    (cheapest, best)
}

/// The combo against every hero at each minute. With `closers`, also the items that would finish those left alive.
pub fn chart(data: &GameData, b: &BuildInput, combo: &ComboInput, closers: bool) -> Result<KillChart, String> {
    let me = data.hero(&b.hero).ok_or_else(|| format!("Unknown hero: {}", b.hero))?;
    let measured = measured();
    let heroes = measured.everyone(data);
    let minutes: Vec<u32> = heroes.first().map(|(_, t)| t.iter().map(|x| x.minute).collect()).unwrap_or_default();
    // The heroes carry no items here, so what an enemy's item would do has nothing to act on.
    let combo = ComboInput { enemy: None, actions: combo.actions.iter().filter(|a| !matches!(a, Action::EnemyItem { .. })).cloned().collect(), ..combo.clone() };
    let order = OnceLock::new();
    let mut out = KillChart {
        matches: measured.matches,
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
        let hits = parallel::map(&heroes, |(_, t)| hit(data, &now, &combo, &t[i]));
        let mut cells: Vec<Cell> = hits
            .iter()
            .zip(&heroes)
            .map(|(r, (_, t))| {
                let (t, (damage, kill_time)) = (&t[i], r.unwrap_or((0.0, None)));
                let left = if kill_time.is_some() { 0.0 } else { (t.health - damage).max(1.0) };
                Cell { health: t.health, bullet_resist: t.bullet_resist, spirit_resist: t.spirit_resist, left, kill_time, closer: None }
            })
            .collect();
        let alive: Vec<usize> = (0..cells.len()).filter(|n| cells[*n].kill_time.is_none()).collect();
        let (found, best) = if closers && !combo.actions.is_empty() {
            close(data, &now, &combo, &alive.iter().map(|n| (&heroes[*n].1[i], cells[*n].left)).collect::<Vec<_>>())
        } else {
            (vec![], vec![])
        };
        for (n, closer) in alive.iter().zip(found) {
            cells[*n].closer = closer;
        }
        out.stages.push(Stage {
            minute: *minute,
            souls,
            items: build::resolve(data, &now).owned.iter().map(|i| i.name.clone()).collect(),
            tiers: now.ability_tiers.clone(),
            kills: cells.len() - alive.len(),
            closers: best,
        });
        for (row, cell) in out.heroes.iter_mut().zip(cells) {
            row.cells.push(cell);
        }
    }
    Ok(out)
}
