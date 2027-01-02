//! Builds the calculator puts together itself. Nothing comes from build lists made elsewhere: every item is
//! picked because the hero's own numbers gain the most from it per soul.
//!
//! A build is put together the way a match goes: first with the souls a player has at the end of the laning
//! phase and only the cheap items affordable then, then with the souls of the mid game, then of the late game,
//! each stage keeping what the one before bought. The souls of each stage come from the matches looked at in the
//! app when there are any. An item is judged by what it does as it is played: an active item is used in the
//! rotation, and a bonus that needs a condition (in range, above some health, with its stacks) counts for the part
//! of a fight it holds for in real matches.
//!
//! What "best" means depends on the playstyle: the gun, the abilities, melee, all of it together, or staying
//! alive at the front.

use crate::area;
use crate::build::BuildInput;
use crate::calc;
use crate::combo::{self, Action, ComboInput};
use crate::data::{GameData, Item};
use crate::parallel;
use crate::popular;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize)]
pub struct SuggestedItem {
    pub item: String,
    pub name: String,
    pub icon: String,
    pub category: String,
    pub cost: u32,
    /// Has to be used to do its main thing.
    pub active: bool,
    /// Part of what it gives needs a condition: how much of a fight that part is counted for, percent. `None` when there
    /// is no such part, or when it always holds.
    pub conditional: Option<f64>,
    /// The game's own text for the item.
    pub description: String,
    /// The stage it was bought in, as an index into the build's stages.
    pub stage: usize,
    /// How much of the build's gain came with this item, percent of the total gain.
    pub share: f64,
    /// Sold later to make room.
    pub sold: bool,
    /// Went into an upgrade bought later.
    pub upgraded: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Stage {
    pub name: String,
    /// The souls the stage is put together with, and the cheapest and dearest items bought in it.
    pub souls: u32,
    pub max_cost: u32,
    pub min_cost: u32,
    pub spent: u32,
    /// Items sold in this stage to make room, by name.
    pub sold: Vec<String>,
    /// The build's numbers at the end of the stage, in the order of [`WINDOWS`].
    pub damage: Vec<f64>,
    pub effective_health: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Suggested {
    /// The playstyle's key and name.
    pub key: String,
    pub name: String,
    /// What the build was put together for.
    pub goal: String,
    pub stages: Vec<Stage>,
    /// Every item in the order it was bought, sold ones included.
    pub items: Vec<SuggestedItem>,
    /// What the build ends with, in the order it was bought.
    pub purchases: Vec<String>,
    pub spent: u32,
    pub budget: u32,
    /// The damage of every window ([`WINDOWS`]) and the effective health, without items and with the build.
    pub damage_before: Vec<f64>,
    pub damage_after: Vec<f64>,
    /// Health divided by what gets through the resists (the average of bullet and spirit), without anything
    /// an active or a conditional passive adds.
    pub effective_health_before: f64,
    pub effective_health_after: f64,
}

/// The souls players have at the end of each stage of a match, read from matches.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StageSouls {
    pub lane: u32,
    pub mid: u32,
    pub late: u32,
    /// How many matches and players the numbers come from; 0 when they are the built-in defaults.
    pub matches: u32,
    pub players: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct Playstyle {
    pub key: String,
    pub name: String,
    pub goal: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Suggestions {
    /// The damage windows, by name, in the order every damage list uses.
    pub windows: Vec<String>,
    /// What the hero does in each window without items.
    pub bare: Vec<f64>,
    /// Share of the hybrid rotation's damage that comes from abilities rather than the gun, percent, without items.
    pub ability_share: f64,
    pub stage_souls: StageSouls,
    pub playstyles: Vec<Playstyle>,
    pub builds: Vec<Suggested>,
}

/// The ways damage is dealt that a build can be judged by.
#[derive(Clone, Copy, PartialEq)]
enum Window {
    /// Every ability and active item once, then shooting.
    Hybrid,
    /// Active items, then shooting.
    Gun,
    /// Every ability and active item once, and nothing else.
    Spirit,
    /// Every ability and active item once, then a string of heavy and light melee hits.
    Melee,
    /// The full kit as a spirit build fights: every ability and active item once, then shooting, with the gun's
    /// damage counted at `SPIRIT_GUN_WEIGHT`. A hero whose abilities hit softly (Shiv) would otherwise be built
    /// for the gun however spirit the build was asked to be.
    SpiritFight,
}

const WINDOWS: [(Window, &str); 5] =
    [(Window::Hybrid, "Full kit"), (Window::Gun, "Gun"), (Window::Spirit, "Abilities"), (Window::Melee, "Melee"), (Window::SpiritFight, "Spirit fight")];
/// The windows the suggestions list: the spirit fight is the master builder's own.
const SHOWN_WINDOWS: usize = 4;
/// In a spirit fight, bullet and melee damage count this much: about the share of a spirit build's damage that
/// is its gun.
const SPIRIT_GUN_WEIGHT: f64 = 0.25;

fn window_index(w: Window) -> usize {
    WINDOWS.iter().position(|x| x.0 == w).unwrap_or(0)
}

/// Seconds of shooting in the hybrid rotation and in the gun window, and the melee string.
const SHOOT_SECONDS: f64 = 6.0;
const GUN_SECONDS: f64 = 8.0;
/// A melee fight: six heavy and six light hits in turn, long enough for stacking melee items (Crushing Fists) to pay off.
const MELEE_STRING: [bool; 12] = [true, false, true, false, true, false, true, false, true, false, true, false];

/// The playstyles: (key, name, goal, the windows it needs, whether effective health counts).
const PLAYSTYLES: [(&str, &str, &str, &[Window], bool); 5] = [
    ("hybrid", "Full kit", "The most damage from every ability and active item once and six seconds of shooting", &[Window::Hybrid], false),
    ("gun", "Gun carry", "The most damage from eight seconds of shooting", &[Window::Gun], false),
    ("spirit", "Spirit burst", "The most damage from every ability and active item once, without the gun", &[Window::Spirit], false),
    ("melee", "Melee brawler", "The most damage from every ability and active item once followed by six heavy and six light melee hits", &[Window::Melee], false),
    (
        "frontline",
        "Frontline",
        "Ability damage and effective health in balance: it goes for the highest product of the two",
        &[Window::Hybrid],
        true,
    ),
];

/// A spirit hero in a real fight: the abilities count twice, once alone and once with the shooting between casts,
/// so gun items still earn their place but count for less than spirit items. Used by the master builder, whose
/// spirit builds are for whole matches rather than a single burst.
const SPIRIT_FIGHT: (&str, &str, &str, &[Window], bool) =
    ("spirit_fight", "Spirit fight", "Abilities first, with the shooting between casts", &[Window::Spirit, Window::SpiritFight], false);

/// Souls assumed when the build has none set.
const DEFAULT_BUDGET: u32 = 30_000;
/// Souls at the end of each stage when there are no matches to read them from.
const DEFAULT_STAGES: StageSouls = StageSouls { lane: 4_800, mid: 15_000, late: 30_000, matches: 0, players: 0 };
/// The match times the stages end at: the laning phase, 20 and 30 minutes.
pub const LANE_END_S: u32 = 9 * 60;
pub const MID_END_S: u32 = 20 * 60;
pub const LATE_END_S: u32 = 30 * 60;
/// Each stage: the dearest item worth buying in it, and the cheapest one still worth a slot this late. Rushing
/// an expensive item in the lane leaves a player behind in souls; late in a match a cheap item wastes a slot.
const STAGE_ITEMS: [(&str, u32, u32); 4] = [("Lane", 1_600, 0), ("Mid game", 3_200, 0), ("Late game", 6_400, 1_600), ("Full build", 6_400, 3_200)];
/// While slots are free, an item has to cost at least this share of the souls left per open slot, so that the
/// slots do not fill up with cheap items while most of the souls stay unspent. Not in the lane.
const SLOT_FLOOR: f64 = 0.5;
/// A pick has to improve the goal by at least this much, percent.
const WORTH_PCT: f64 = 0.1;
/// Selling returns half of what an item cost.
const SELL_BACK: f64 = 0.5;
/// When the slots are full, these many of the cheapest items are tried for selling, at most this many times.
const SELL_CANDIDATES: usize = 3;
const MAX_SALES: usize = 6;

/// The median souls at the end of each stage over the players of the given matches (raw match metadata).
/// A stage only counts matches that lasted that long. `None` without a single usable match.
pub fn stage_souls(match_jsons: &[String]) -> Option<StageSouls> {
    let mut at: [Vec<u32>; 3] = [vec![], vec![], vec![]];
    let mut matches = 0;
    let mut players = 0;
    for json in match_jsons {
        let Ok(root) = serde_json::from_str::<Value>(json) else { continue };
        let info = root.get("match_info").unwrap_or(&root);
        let Some(list) = info.get("players").and_then(Value::as_array) else { continue };
        let duration = info.get("duration_s").and_then(Value::as_u64).unwrap_or(0) as u32;
        matches += 1;
        for p in list {
            let Some(stats) = p.get("stats").and_then(Value::as_array) else { continue };
            players += 1;
            for (i, end) in [LANE_END_S, MID_END_S, LATE_END_S].into_iter().enumerate() {
                if duration < end {
                    continue;
                }
                let souls = stats
                    .iter()
                    .filter(|s| s.get("time_stamp_s").and_then(Value::as_u64).is_some_and(|t| t as u32 <= end))
                    .last()
                    .and_then(|s| s.get("net_worth").and_then(Value::as_u64));
                if let Some(souls) = souls {
                    at[i].push(souls as u32);
                }
            }
        }
    }
    let median = |v: &mut Vec<u32>, fallback: u32| {
        v.sort();
        if v.is_empty() { fallback } else { v[v.len() / 2] }
    };
    if matches == 0 {
        return None;
    }
    Some(StageSouls {
        lane: median(&mut at[0], DEFAULT_STAGES.lane),
        mid: median(&mut at[1], DEFAULT_STAGES.mid),
        late: median(&mut at[2], DEFAULT_STAGES.late),
        matches,
        players,
    })
}

fn actives(data: &GameData, b: &BuildInput) -> Vec<Action> {
    b.purchases
        .iter()
        .filter(|class| data.item(class).is_some_and(|i| i.active))
        .map(|class| Action::Item { item: class.clone() })
        .collect()
}

fn window_input(data: &GameData, b: &BuildInput, abilities: usize, window: Window) -> ComboInput {
    let mut actions: Vec<Action> = vec![];
    if window != Window::Gun {
        actions.extend((0..abilities).map(|index| Action::Ability { index, duration: None, hits: None }));
    }
    actions.extend(actives(data, b));
    // Echo Shard resets its imbued ability: cast it again (Stone Form, Echo Shard, Stone Form).
    if window != Window::Gun {
        for (class, index) in &b.imbues {
            if data.item(class).is_some_and(|i| i.name == "Echo Shard") && *index < abilities {
                actions.push(Action::Ability { index: *index, duration: None, hits: None });
            }
        }
    }
    match window {
        Window::Hybrid | Window::SpiritFight => actions.push(Action::Shoot { seconds: SHOOT_SECONDS }),
        Window::Gun => actions.push(Action::Shoot { seconds: GUN_SECONDS }),
        Window::Spirit => {}
        Window::Melee => actions.extend(MELEE_STRING.iter().map(|heavy| Action::Melee { heavy: *heavy })),
    }
    ComboInput { actions, ..Default::default() }
}

#[derive(Clone)]
struct Measured {
    damage: Vec<f64>,
    effective_health: f64,
    /// What its own items take of that in a team fight: Blood Tribute drains its owner.
    drained: f64,
    spent: u32,
    slots_used: usize,
    slot_limit: usize,
    fits: bool,
}

/// In a melee fight, the rest of the damage (abilities, actives) counts this much against the melee hits.
const MELEE_OTHER: f64 = 0.5;

/// A melee fight's damage as a melee build values it: melee hits and what melee-triggered items add (Spirit
/// Strike, Crushing Fists) in full, the rest at half. Otherwise a hero's ability damage drowns out what melee items add.
fn melee_weighted(data: &GameData, b: &BuildInput, r: &combo::ComboResult) -> f64 {
    let melee_items: Vec<&str> =
        b.purchases.iter().filter_map(|c| data.item(c)).filter(|i| i.description.to_lowercase().contains("melee")).map(|i| i.name.as_str()).collect();
    r.sources
        .iter()
        .map(|s| if s.kind == combo::Kind::Melee || melee_items.contains(&s.source.as_str()) { s.damage } else { s.damage * MELEE_OTHER })
        .sum()
}

/// A fight's damage as a spirit build values it: the abilities in full whatever damage they deal (Venator's and
/// Rat King's deal weapon damage), the rest of the spirit damage in full, and the shooting and melee at
/// `SPIRIT_GUN_WEIGHT`.
fn spirit_weighted(abilities: &[calc::AbilitySheet], r: &combo::ComboResult) -> f64 {
    r.sources
        .iter()
        .map(|s| {
            let gun = matches!(s.kind, combo::Kind::Bullet | combo::Kind::Melee) && area::ability_of(abilities, &s.source).is_none();
            if gun { s.damage * SPIRIT_GUN_WEIGHT } else { s.damage }
        })
        .sum()
}

/// Their bonuses come from steady fire or from bullets that hit two heroes: nothing for fists.
const NEEDS_GUNFIRE: [&str; 2] = ["Intensifying Magazine", "Split Shot"];
/// How much of a fight the conditions the game's texts name hold for (0 to 1), over 300 matches of December 2026: a hero
/// was above 65% health for 57% of its fighting time and under half for 27% of it, and 66% of the damage landed on
/// heroes with more than half of theirs left. A kill or a parry can't be counted on: an owner of Glass Cannon has a
/// sixth of its stacks on average, and Rebuttal goes off about twice in a match.
const HOLDS: [(&str, f64); 6] = [
    ("hero kill", 0.0),
    ("successful parry", 0.0),
    ("successful spell parry", 0.0),
    ("you are above 65% health", 0.57),
    ("you are below 50% health", 0.27),
    ("enemies above 50% health", 0.66),
];
/// The others: owners of Berserker had half of its stacks, and what an active item gives lasts for about half of a team
/// fight.
const HOLDS_OTHERWISE: f64 = 0.5;

/// How much of a fight an item's bonus that needs a condition holds for (0 to 1), for a hero with its gun and abilities
/// or with its fists. What hangs on the distance holds as often as the hero kills from there.
pub fn holds_for(item: &Item, hero_id: u64, fists: bool) -> f64 {
    let far = if fists { 0.0 } else { popular::far_kills_pct(hero_id) / 100.0 };
    if combo::works_close(item) {
        1.0 - far
    } else if combo::works_far(item) {
        far
    } else if fists && NEEDS_GUNFIRE.contains(&item.name.as_str()) {
        0.0
    } else {
        let text = item.description.to_lowercase();
        HOLDS.iter().find(|h| text.contains(h.0)).map_or(HOLDS_OTHERWISE, |h| h.1)
    }
}

/// A build's numbers as it is played, for the windows asked for: a bonus that needs a condition counts for the part of a
/// fight it holds for. Effective health never counts it, or a single big active would look like permanent armor.
fn measure(data: &GameData, b: &BuildInput, windows: &[Window]) -> Option<Measured> {
    let hero_id = data.hero(&b.hero)?.id;
    let off = BuildInput { active: vec![], ..b.clone() };
    let sheet = calc::compute(data, &off).ok()?;
    // The reach and the length of the abilities are taken halfway between without and with what needs a condition.
    let conditional = !windows.is_empty() && b.purchases.iter().any(|class| data.item(class).is_some_and(Item::has_conditional));
    let at_best = if conditional { Some(calc::compute(data, &BuildInput { active: b.purchases.clone(), ..b.clone() }).ok()?) } else { None };
    let stat = |key: &str| sheet.stat(key).unwrap_or(0.0);
    let through = (1.0 - (stat("bullet_resist") + stat("spirit_resist")) / 200.0).max(0.05);
    let drain = |i: &Item| Some(i.props.iter().find(|p| p.key == "HealthDrainedPerSecond")?.value * holds_for(i, hero_id, false));
    let drained: f64 = sheet.owned.iter().filter_map(|class| drain(data.item(class)?)).sum::<f64>() * area::TEAM_FIGHT_S;
    let damage = WINDOWS
        .iter()
        .map(|(w, _)| {
            if !windows.contains(w) {
                return 0.0;
            }
            let mut input = window_input(data, &off, sheet.abilities.len(), *w);
            input.holding = combo::holding(data, &sheet, |i| holds_for(i, hero_id, *w == Window::Melee));
            let casts: Vec<f64> = (0..sheet.abilities.len())
                .map(|i| input.actions.iter().filter(|x| matches!(x, Action::Ability { index, .. } if *index == i)).count() as f64)
                .collect();
            let Ok(r) = combo::simulate(data, &off, &input) else { return 0.0 };
            // A team fight: an ability that hits an area hurts every enemy in it.
            // Its lockdowns count too: an enemy stunned deals nothing back.
            let worth = |sheet: &calc::Sheet| {
                let extra = area::extra_damage(&sheet.abilities, &r);
                let damage = match w {
                    Window::Melee => melee_weighted(data, &off, &r) + extra * MELEE_OTHER,
                    Window::SpiritFight => spirit_weighted(&sheet.abilities, &r) + extra,
                    _ => r.total + extra,
                };
                let casts: Vec<(&calc::AbilitySheet, f64)> = sheet.abilities.iter().zip(casts.iter().copied()).collect();
                area::with_control(damage, area::control_share(&casts, area::TEAM_FIGHT_S))
            };
            match &at_best {
                Some(best) => (worth(&sheet) + worth(best)) / 2.0,
                None => worth(&sheet),
            }
        })
        .collect();
    Some(Measured {
        damage,
        effective_health: stat("max_health") / through,
        drained: drained / through,
        spent: sheet.spent,
        slots_used: sheet.slots_used,
        slot_limit: sheet.slot_limit,
        fits: sheet.errors.is_empty(),
    })
}

/// What a playstyle maximizes.
fn value(m: &Measured, windows: &[Window], durable: bool) -> f64 {
    let damage: f64 = windows.iter().map(|w| m.damage[window_index(*w)]).sum();
    if durable { (damage.max(1.0) * (m.effective_health - m.drained).max(1.0)).sqrt() } else { damage }
}

/// One build, stage by stage.
fn put_together(data: &GameData, start: &BuildInput, budget: u32, stages_souls: &StageSouls, style: &(&str, &str, &str, &[Window], bool), bare: &Measured) -> Option<Suggested> {
    let (key, name, goal, windows, durable) = *style;
    let hero_id = data.hero(&start.hero)?.id;
    let mut current = start.clone();
    // (item, gain, stage, sold)
    let mut picked: Vec<(String, f64, usize, bool)> = vec![];
    let mut stages: Vec<Stage> = vec![];
    // What has really been paid: selling gives only part of an item's price back.
    let mut paid_total: u32 = 0;
    let ends = [stages_souls.lane, stages_souls.mid, stages_souls.late, u32::MAX];
    let stage_list: Vec<(&str, u32, u32, u32)> = STAGE_ITEMS
        .iter()
        .zip(ends)
        .map(|((name, max_cost, min_cost), end)| (*name, end, *max_cost, *min_cost))
        .filter(|s| s.1 < budget)
        .chain(std::iter::once(("Full build", budget, STAGE_ITEMS[3].1, STAGE_ITEMS[3].2)))
        .collect();
    let all: Vec<Window> = WINDOWS.iter().map(|w| w.0).collect();
    for (stage, (stage_name, souls, max_cost, min_cost)) in stage_list.iter().copied().enumerate() {
        // The level, the boons and the spirit power that come with the souls of the stage.
        current.souls = Some(souls);
        let mut sold: Vec<String> = vec![];
        let mut sales = 0;
        loop {
            let Some(now) = measure(data, &current, windows) else { break };
            if paid_total >= souls {
                break;
            }
            let left = souls - paid_total;
            let before = value(&now, windows, durable);
            let full = now.slots_used >= now.slot_limit;
            let floor = if stage == 0 || full { 0 } else { (left as f64 / (now.slot_limit - now.slots_used) as f64 * SLOT_FLOOR) as u32 };
            // Nothing already bought, and nothing sold earlier comes back.
            let candidates = data
                .items
                .iter()
                .filter(|i| i.cost > 0 && i.tier <= 4 && i.cost <= max_cost && i.cost >= min_cost)
                .filter(|i| !current.purchases.contains(&i.class_name) && !picked.iter().any(|p| p.0 == i.class_name));
            // (score, gain, item, paid, item sold for it, worth its slot)
            let mut best: Option<(f64, f64, String, u32, Option<String>, bool)> = None;
            let mut consider = |score: f64, gain: f64, class: &str, paid: u32, sell: Option<String>, dear: bool| {
                if best.as_ref().is_none_or(|b| (dear, score) > (b.5, b.0)) {
                    best = Some((score, gain, class.to_string(), paid, sell, dear));
                }
            };
            if !full {
                for item in candidates {
                    let mut trial = current.clone();
                    trial.purchases.push(item.class_name.clone());
                    let Some(then) = measure(data, &trial, windows) else { continue };
                    let paid = then.spent.saturating_sub(now.spent);
                    if !then.fits || paid == 0 || paid > left || then.slots_used > then.slot_limit {
                        continue;
                    }
                    let gain = value(&then, windows, durable) - before;
                    if gain > before * WORTH_PCT / 100.0 {
                        consider(gain / paid as f64, gain, &item.class_name, paid, None, item.cost >= floor);
                    }
                }
            } else if sales < MAX_SALES {
                // Slots full: sell one of the cheapest items to make room for something better.
                let owned = calc::compute(data, &current).ok()?.owned;
                let mut cheap: Vec<&Item> = owned.iter().filter_map(|class| data.item(class)).collect();
                cheap.sort_by_key(|i| i.cost);
                let candidates: Vec<&Item> = candidates.filter(|i| i.cost > cheap.first().map(|c| c.cost).unwrap_or(0)).collect();
                for sell in cheap.iter().take(SELL_CANDIDATES) {
                    let mut without = current.clone();
                    without.purchases.retain(|c| c != &sell.class_name);
                    let Some(rest) = measure(data, &without, &[]) else { continue };
                    let refund = (sell.cost as f64 * SELL_BACK) as u32;
                    for item in &candidates {
                        let mut trial = without.clone();
                        trial.purchases.push(item.class_name.clone());
                        let Some(then) = measure(data, &trial, windows) else { continue };
                        let paid = then.spent.saturating_sub(rest.spent);
                        if !then.fits || paid == 0 || paid.saturating_sub(refund) > left || then.slots_used > then.slot_limit {
                            continue;
                        }
                        let gain = value(&then, windows, durable) - before;
                        if gain > before * WORTH_PCT / 100.0 {
                            let net = paid.saturating_sub(refund).max(1);
                            consider(gain / net as f64, gain, &item.class_name, net, Some(sell.class_name.clone()), true);
                        }
                    }
                }
            }
            let Some((_, gain, class, paid, sell, _)) = best else { break };
            if let Some(sell) = sell {
                current.purchases.retain(|c| c != &sell);
                if let Some(p) = picked.iter_mut().find(|p| p.0 == sell) {
                    p.3 = true;
                }
                sold.push(data.item(&sell).map(|i| i.name.clone()).unwrap_or(sell));
                sales += 1;
            }
            current.purchases.push(class.clone());
            paid_total += paid;
            picked.push((class, gain, stage, false));
        }
        let end = measure(data, &current, &all)?;
        stages.push(Stage {
            name: stage_name.to_string(),
            souls,
            max_cost,
            min_cost,
            spent: paid_total,
            sold,
            damage: end.damage[..SHOWN_WINDOWS].to_vec(),
            effective_health: end.effective_health,
        });
    }

    current.souls = Some(budget);
    let sheet = calc::compute(data, &current).ok()?;
    let total_gain: f64 = picked.iter().map(|p| p.1.max(0.0)).sum::<f64>().max(1e-9);
    let items: Vec<SuggestedItem> = picked
        .iter()
        .filter_map(|(class, gain, stage, sold)| {
            let item = data.item(class)?;
            Some(SuggestedItem {
                item: class.clone(),
                name: item.name.clone(),
                icon: item.icon.clone(),
                category: item.category.clone(),
                cost: item.cost,
                active: item.active,
                conditional: Some(holds_for(item, hero_id, windows == [Window::Melee]) * 100.0).filter(|pct| combo::has_condition(item) && *pct < 100.0),
                description: item.description.clone(),
                stage: *stage,
                share: gain.max(0.0) / total_gain * 100.0,
                sold: *sold,
                upgraded: !*sold && !sheet.owned.contains(class),
            })
        })
        .collect();
    let purchases: Vec<String> = picked.iter().filter(|p| sheet.owned.contains(&p.0)).map(|p| p.0.clone()).collect();
    let after = stages.last()?;
    Some(Suggested {
        key: key.into(),
        name: name.into(),
        goal: goal.into(),
        items,
        purchases,
        spent: paid_total,
        budget,
        damage_before: bare.damage[..SHOWN_WINDOWS].to_vec(),
        damage_after: after.damage[..SHOWN_WINDOWS].to_vec(),
        effective_health_before: bare.effective_health,
        effective_health_after: after.effective_health,
        stages,
    })
}

/// A hero's fight: every ability and active item once and six seconds of shooting, against the build's target.
pub fn fight(data: &GameData, b: &BuildInput) -> Option<combo::ComboResult> {
    fight_for(data, b, SHOOT_SECONDS)
}

/// The same fight with the shooting lasting the given seconds.
pub fn fight_for(data: &GameData, b: &BuildInput, shooting: f64) -> Option<combo::ComboResult> {
    combo::simulate(data, b, &all_in(data, b, shooting)?).ok()
}

/// The defensive active items a hero uses when a fight turns on them.
pub const DEFENSIVE_ACTIVES: [&str; 7] = combo::ENEMY_ACTIVES;

/// A hero going all in: every ability and active item once, then the given seconds of shooting.
pub fn all_in(data: &GameData, b: &BuildInput, shooting: f64) -> Option<ComboInput> {
    let sheet = calc::compute(data, b).ok()?;
    let mut input = window_input(data, b, sheet.abilities.len(), Window::Hybrid);
    for a in &mut input.actions {
        if let Action::Shoot { seconds } = a {
            *seconds = shooting;
        }
    }
    Some(input)
}

/// The same fight against an enemy hero with its build, which uses the given active items when it starts.
pub fn fight_against(data: &GameData, b: &BuildInput, enemy: &BuildInput, enemy_actives: &[String], shooting: f64) -> Option<combo::ComboResult> {
    let mut input = all_in(data, b, shooting)?;
    input.actions.splice(0..0, enemy_actives.iter().map(|item| Action::EnemyItem { item: item.clone() }));
    combo::simulate(data, b, &ComboInput { enemy: Some(enemy.clone()), ..input }).ok()
}

/// How much of a hero's damage in a fight is spirit damage (0 to 1): every ability and active item once and six
/// seconds of shooting, with the build at its souls. Melee counts with the gun; damage that ignores resists with
/// neither.
pub fn spirit_share(data: &GameData, b: &BuildInput) -> Option<f64> {
    let result = fight(data, b)?;
    let by = |kinds: &[combo::Kind]| result.sources.iter().filter(|s| kinds.contains(&s.kind)).map(|s| s.damage).sum::<f64>();
    let gun = by(&[combo::Kind::Bullet, combo::Kind::Melee]);
    let spirit = by(&[combo::Kind::Spirit]);
    (gun + spirit > 0.0).then(|| spirit / (gun + spirit))
}

/// What one candidate item adds to a build for a playstyle.
#[derive(Debug, Clone)]
pub struct Gain {
    pub item: String,
    /// How much the playstyle's value grows, as a share of the build's (0.05 = 5% more).
    pub gain: f64,
    /// What it really costs on top of the build: less when it upgrades an item already owned.
    pub paid: u32,
    /// For an item imbued into an ability, the ability it does the most in.
    pub imbue: Option<usize>,
}

/// What each candidate adds to the build (its purchases, at its souls) for a playstyle, worked out side by side.
/// Candidates the build cannot afford or has no slot for are left out.
pub fn gains(data: &GameData, b: &BuildInput, style: &str, candidates: &[String]) -> Vec<Gain> {
    let Some(style) = PLAYSTYLES.iter().chain([&SPIRIT_FIGHT]).find(|p| p.0 == style).or(PLAYSTYLES.first()) else { return vec![] };
    let (windows, durable) = (style.3, style.4);
    let Some(now) = measure(data, b, windows) else { return vec![] };
    let before = value(&now, windows, durable).max(1e-9);
    let found = parallel::map(candidates, |class| {
        // An item imbued into an ability is tried in each one it can go into.
        let imbue = data.item(class).map(|i| i.imbue.as_str()).unwrap_or("");
        let targets: Vec<Option<usize>> = match imbue {
            "" => vec![None],
            "imbue_active_non_ult" => (0..3).map(Some).collect(),
            _ => (0..4).map(Some).collect(),
        };
        targets
            .into_iter()
            .filter_map(|target| {
                let mut trial = b.clone();
                trial.purchases.push(class.clone());
                if let Some(i) = target {
                    trial.imbues.insert(class.clone(), i);
                }
                let then = measure(data, &trial, windows)?;
                let paid = then.spent.saturating_sub(now.spent);
                if !then.fits || paid == 0 || then.slots_used > then.slot_limit {
                    return None;
                }
                Some(Gain { item: class.clone(), gain: (value(&then, windows, durable) - before) / before, paid, imbue: target })
            })
            .max_by(|a, b| a.gain.total_cmp(&b.gain))
    });
    found.into_iter().flatten().collect()
}

/// The playstyles builds can be put together for.
pub fn playstyles() -> Vec<Playstyle> {
    PLAYSTYLES.iter().map(|p| Playstyle { key: p.0.into(), name: p.1.into(), goal: p.2.into() }).collect()
}

/// Puts together a build for each playstyle asked for (all of them when the list is empty), at the build's souls,
/// with the stages ending at the given souls (or the built-in defaults).
pub fn suggest(data: &GameData, b: &BuildInput, styles: &[String], stage_souls: Option<StageSouls>) -> Result<Suggestions, String> {
    let mut start = b.clone();
    start.purchases.clear();
    start.active.clear();
    start.imbues.clear();
    start.upto = None;
    let budget = b.souls.filter(|s| *s > 0).unwrap_or(DEFAULT_BUDGET);
    start.souls = Some(budget);
    let all: Vec<Window> = WINDOWS.iter().map(|w| w.0).collect();
    let bare = measure(data, &start, &all).ok_or("The hero couldn't be computed")?;
    let stages = stage_souls.unwrap_or(DEFAULT_STAGES);

    let chosen: Vec<&(&str, &str, &str, &[Window], bool)> = PLAYSTYLES.iter().filter(|p| styles.is_empty() || styles.iter().any(|s| s == p.0)).collect();
    // The builds do not depend on each other, so they are put together side by side.
    let builds: Vec<Suggested> = parallel::map(&chosen, |style| put_together(data, &start, budget, &stages, style, &bare)).into_iter().flatten().collect();
    if builds.len() != chosen.len() {
        return Err("A build couldn't be computed".into());
    }

    // How much of the hybrid rotation is abilities: what is left once the shooting in it is taken out.
    let (hybrid, gun) = (bare.damage[window_index(Window::Hybrid)], bare.damage[window_index(Window::Gun)]);
    let shooting = gun * SHOOT_SECONDS / GUN_SECONDS;
    Ok(Suggestions {
        windows: WINDOWS[..SHOWN_WINDOWS].iter().map(|w| w.1.to_string()).collect(),
        bare: bare.damage[..SHOWN_WINDOWS].to_vec(),
        ability_share: if hybrid > 0.0 { ((hybrid - shooting) / hybrid * 100.0).clamp(0.0, 100.0) } else { 0.0 },
        stage_souls: stages,
        playstyles: playstyles(),
        builds,
    })
}

/// A build's strength at a point of the match, for the power curve.
#[derive(Debug, Clone, Serialize)]
pub struct PowerPoint {
    pub souls: u32,
    /// Damage of a full fight: every ability and active item once and six seconds of shooting.
    pub fight_damage: f64,
    /// Max health over what the resists let through.
    pub effective_health: f64,
}

/// The build's fight damage and effective health, with what needs a condition counted for the part of a fight it holds.
pub fn power(data: &GameData, b: &BuildInput) -> Option<PowerPoint> {
    let m = measure(data, b, &[Window::Hybrid])?;
    Some(PowerPoint { souls: b.souls.unwrap_or(m.spent), fight_damage: m.damage[window_index(Window::Hybrid)], effective_health: m.effective_health })
}
