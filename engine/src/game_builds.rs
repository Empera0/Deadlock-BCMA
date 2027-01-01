//! Builds that players make and share inside the game: read into the app's own form, with how often those who pick one
//! win, what they really buy out of it and when, and which of its items do badly on the hero.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::build::{self, BuildInput, SLOT_LIMIT};
use crate::calc;
use crate::data::{GameData, Hero, Item};
use crate::order::AP_COST;
use crate::popular::ItemStat;
use crate::tiers::ItemTier;

/// What an ability change in a build costs: an unlock (2) or ability points (1).
const POINTS: i64 = 1;
/// A build's win rate is pulled toward the average of the hero's builds by this many average matches.
const PRIOR: f64 = 300.0;
/// Builds shown first: the ones played most, and the ones that win most out of those that enough people play.
const MOST_PLAYED: usize = 12;
const MOST_WINNING: usize = 8;
const ENOUGH_PLAYERS: u64 = 30;
/// What a build's players buy is read from at least this many matches.
const ENOUGH_MATCHES: u64 = 50;
/// An item bought in less than this share of them is left to the author's list, percent.
const RARELY: f64 = 3.0;
/// A component is bought on its own way to the item when this share of the players do, percent.
const USUALLY: f64 = 50.0;
/// An item does badly or well from this many points under or over the others of its cost, in this many matches.
const CLEAR: f64 = 1.0;
const ENOUGH_BOUGHT: u64 = 200;
/// Changes listed.
const CHANGES: usize = 3;

#[derive(Debug, Deserialize)]
struct Row {
    hero_build: Written,
}

#[derive(Debug, Deserialize)]
struct Written {
    hero_id: u64,
    hero_build_id: u64,
    #[serde(default)]
    version: u64,
    name: Option<String>,
    description: Option<String>,
    last_updated_timestamp: Option<u64>,
    details: Details,
}

#[derive(Debug, Deserialize)]
struct Details {
    #[serde(default)]
    mod_categories: Vec<Category>,
    ability_order: Option<AbilityOrder>,
}

#[derive(Debug, Deserialize)]
struct Category {
    name: Option<String>,
    description: Option<String>,
    optional: Option<bool>,
    #[serde(default)]
    mods: Vec<Mod>,
}

#[derive(Debug, Deserialize)]
struct Mod {
    ability_id: u64,
    annotation: Option<String>,
    sell_priority: Option<i64>,
    imbue_target_ability_id: Option<u64>,
}

#[derive(Debug, Deserialize)]
struct AbilityOrder {
    #[serde(default)]
    currency_changes: Vec<Change>,
}

#[derive(Debug, Deserialize)]
struct Change {
    ability_id: u64,
    #[serde(default)]
    currency_type: i64,
    #[serde(default)]
    delta: i64,
}

/// An item as the author listed it. What the author wrote is kept as it is, in `written` fields.
#[derive(Debug, Clone, Serialize)]
pub struct Listed {
    pub item: String,
    pub written_note: String,
    /// The ability the author puts it into.
    pub imbue: Option<usize>,
    /// The author sells the ones with the highest number first; 0 for an item that is kept.
    pub sell: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Group {
    /// `lane` | `early` | `mid` | `late` for one of the game's own headings, empty for the author's.
    pub heading: String,
    pub written: String,
    pub written_note: String,
    /// The author marked its items as choices, not as what is always bought.
    pub optional: bool,
    pub items: Vec<Listed>,
}

/// A build as its author made it.
#[derive(Debug, Clone, Serialize)]
pub struct GameBuild {
    pub id: u64,
    pub version: u64,
    pub hero_id: u64,
    pub written: String,
    pub written_note: String,
    /// When its author last changed it, in seconds since 1970.
    pub updated: Option<u64>,
    pub groups: Vec<Group>,
    /// Ability upgrades in order: the ability's slot and the tier reached.
    pub order: Vec<(usize, u8)>,
    /// Items it lists that are no longer in the game.
    pub gone: usize,
}

fn heading(name: &str) -> &'static str {
    match name.strip_prefix("#Citadel_HeroBuilds_") {
        Some("Lane") => "lane",
        Some("Early" | "EarlyGame") => "early",
        Some("Mid" | "MidGame") => "mid",
        Some("Late" | "LateGame") => "late",
        _ => "",
    }
}

fn read_one(data: &GameData, w: Written) -> Option<GameBuild> {
    let hero = data.heroes.iter().find(|h| h.id == w.hero_id)?;
    let slot = |id: u64| hero.abilities.iter().take(4).position(|a| a.id == id);
    let mut gone = 0;
    let text = |t: Option<String>| t.map(|t| t.trim().to_string()).unwrap_or_default();
    let groups = w
        .details
        .mod_categories
        .into_iter()
        .map(|c| {
            let listed = c.mods.len();
            let items: Vec<Listed> = c
                .mods
                .into_iter()
                .filter_map(|m| {
                    let item = data.items.iter().find(|i| i.id == m.ability_id)?;
                    let imbue = m.imbue_target_ability_id.and_then(slot).filter(|_| !item.imbue.is_empty());
                    Some(Listed { item: item.class_name.clone(), written_note: text(m.annotation), imbue, sell: m.sell_priority.unwrap_or(0) })
                })
                .collect();
            gone += listed - items.len();
            let name = text(c.name);
            let heading = heading(&name);
            // A heading of the game's that isn't known here has no name to show.
            let written = if heading.is_empty() && !name.starts_with('#') { name } else { String::new() };
            Group { heading: heading.into(), written, written_note: text(c.description), optional: c.optional.unwrap_or(false), items }
        })
        .filter(|g: &Group| !g.items.is_empty())
        .collect();
    let mut tiers = [0u8; 4];
    let mut order = vec![];
    for c in w.details.ability_order.map(|o| o.currency_changes).unwrap_or_default() {
        let Some(i) = slot(c.ability_id).filter(|i| c.currency_type == POINTS && c.delta < 0 && tiers[*i] < 3) else { continue };
        tiers[i] += 1;
        order.push((i, tiers[i]));
    }
    Some(GameBuild {
        id: w.hero_build_id,
        version: w.version,
        hero_id: w.hero_id,
        written: text(w.name),
        written_note: text(w.description),
        updated: w.last_updated_timestamp,
        groups,
        order,
        gone,
    })
}

/// The builds in an answer of the build search, without those of heroes that aren't known here.
pub fn read(data: &GameData, json: &str) -> Result<Vec<GameBuild>, String> {
    let rows: Vec<Row> = serde_json::from_str(json).map_err(|e| format!("The statistics service answered in an unexpected form: {e}"))?;
    Ok(rows.into_iter().filter_map(|r| read_one(data, r.hero_build)).collect())
}

/// How a build's players did: the matches in which it was the one picked at the start.
#[derive(Debug, Clone, Deserialize)]
pub struct PickStat {
    pub hero_build_id: u64,
    #[serde(default)]
    pub wins: u64,
    #[serde(default)]
    pub matches: u64,
    #[serde(default)]
    pub players: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Record {
    pub matches: u64,
    pub players: u64,
    /// Percent of them won.
    pub win_rate: f64,
    /// Points above the average of the hero's builds, pulled toward it when there are few matches.
    pub edge: f64,
}

/// The records of a hero's builds.
#[derive(Debug, Clone, Default)]
pub struct Records {
    /// Percent of the matches won with any of them, and how many those are.
    pub average: f64,
    pub matches: u64,
    pub by_build: BTreeMap<u64, Record>,
}

pub fn records(rows: &[PickStat]) -> Records {
    let (wins, matches) = rows.iter().fold((0, 0), |(w, m), r| (w + r.wins, m + r.matches));
    let average = if matches > 0 { wins as f64 / matches as f64 * 100.0 } else { 0.0 };
    let by_build = rows
        .iter()
        .filter(|r| r.matches > 0)
        .map(|r| {
            let n = r.matches as f64;
            let win_rate = r.wins as f64 / n * 100.0;
            (r.hero_build_id, Record { matches: r.matches, players: r.players, win_rate, edge: (win_rate - average) * n / (n + PRIOR) })
        })
        .collect();
    Records { average, matches, by_build }
}

impl Records {
    /// The builds to show when nothing is searched for.
    pub fn leading(&self) -> Vec<u64> {
        let mut all: Vec<(&u64, &Record)> = self.by_build.iter().collect();
        all.sort_by(|a, b| b.1.matches.cmp(&a.1.matches));
        let mut out: Vec<u64> = all.iter().take(MOST_PLAYED).map(|(id, _)| **id).collect();
        all.retain(|(_, r)| r.players >= ENOUGH_PLAYERS);
        all.sort_by(|a, b| b.1.edge.total_cmp(&a.1.edge));
        out.extend(all.iter().take(MOST_WINNING).map(|(id, _)| **id).filter(|id| !out.contains(id)).collect::<Vec<_>>());
        out
    }
}

/// What a build's players do with one of its items.
#[derive(Debug, Clone, Serialize)]
pub struct Use {
    pub item: String,
    /// Percent of the matches it is bought in, and kept to the end in.
    pub bought: f64,
    pub kept: f64,
    /// When, on average.
    pub minute: f64,
}

/// An item of the build that does badly on the hero, and one of its kind and cost that does well.
#[derive(Debug, Clone, Serialize)]
pub struct Swap {
    pub item: String,
    pub edge: f64,
    pub other: String,
    pub other_edge: f64,
    /// The author lists the other one too, as a choice.
    pub listed: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Study {
    /// Empty when too few matches with the build are known.
    pub used: Vec<Use>,
    /// How each item does on the hero: points its win rate is over the others of its cost.
    pub edges: BTreeMap<String, f64>,
    pub swaps: Vec<Swap>,
    /// The build as the builder opens it: what fits in the slots at the end, in the order it is bought.
    pub build: BuildInput,
    /// Items that are always bought but make room later: they are not in `build`.
    pub sold: Vec<String>,
}

/// All items bought into an item, those of its components too.
fn parts<'a>(data: &'a GameData, item: &'a Item, out: &mut Vec<&'a str>) {
    for c in &item.components {
        if !out.contains(&c.as_str()) {
            out.push(c);
            if let Some(i) = data.item(c) {
                parts(data, i, out);
            }
        }
    }
}

/// Purchases with every component before what it goes into, otherwise as they come.
fn components_first(data: &GameData, items: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for class in &items {
        let mut inside = vec![];
        if let Some(i) = data.item(class) {
            parts(data, i, &mut inside);
        }
        // The deepest components are found last.
        for c in inside.iter().rev().map(|c| c.to_string()).chain([class.clone()]) {
            if items.contains(&c) && !out.contains(&c) {
                out.push(c);
            }
        }
    }
    out
}

fn held(data: &GameData, hero: &Hero, purchases: &[String]) -> usize {
    build::resolve(data, &BuildInput { hero: hero.class_name.clone(), purchases: purchases.to_vec(), ..Default::default() }).owned.len()
}

/// The items to open the build with, from what its players keep: the ones kept most, as many as the slots hold, with
/// the components bought on the way, in the order they are bought.
fn from_players(data: &GameData, hero: &Hero, used: &[Use]) -> Vec<String> {
    let mut ranked: Vec<&Use> = used.iter().filter(|u| u.bought >= RARELY).collect();
    ranked.sort_by(|a, b| b.kept.total_cmp(&a.kept));
    let mut chosen: Vec<&Use> = vec![];
    for u in ranked {
        let with: Vec<String> = chosen.iter().chain([&u]).map(|u| u.item.clone()).collect();
        if held(data, hero, &components_first(data, with)) <= SLOT_LIMIT {
            chosen.push(u);
        }
    }
    let mut inside = vec![];
    for i in chosen.iter().filter_map(|u| data.item(&u.item)) {
        parts(data, i, &mut inside);
    }
    let on_the_way: Vec<&Use> = used.iter().filter(|u| u.bought >= USUALLY && inside.contains(&u.item.as_str()) && !chosen.iter().any(|c| c.item == u.item)).collect();
    chosen.extend(on_the_way);
    chosen.sort_by(|a, b| a.minute.total_cmp(&b.minute));
    components_first(data, chosen.into_iter().map(|u| u.item.clone()).collect())
}

/// The items to open the build with, from its author's list alone: what is always bought, less what is sold first or
/// else the cheapest, until the rest fits.
fn from_author(data: &GameData, hero: &Hero, b: &GameBuild) -> Vec<String> {
    let always = b.groups.iter().any(|g| !g.optional);
    let mut listed: Vec<&Listed> = vec![];
    for l in b.groups.iter().filter(|g| !g.optional || !always).flat_map(|g| &g.items) {
        if !listed.iter().any(|x| x.item == l.item) {
            listed.push(l);
        }
    }
    loop {
        let items = components_first(data, listed.iter().map(|l| l.item.clone()).collect());
        let over = build::resolve(data, &BuildInput { hero: hero.class_name.clone(), purchases: items.clone(), ..Default::default() });
        if over.owned.len() <= SLOT_LIMIT {
            return items;
        }
        let of = |class: &str| listed.iter().find(|l| l.item == class).map(|l| l.sell).unwrap_or(0);
        let out = over.owned.iter().max_by(|a, b| of(&a.class_name).cmp(&of(&b.class_name)).then(b.cost.cmp(&a.cost))).map(|i| i.class_name.clone());
        let before = listed.len();
        listed.retain(|l| Some(&l.item) != out.as_ref());
        if listed.len() == before {
            return items;
        }
    }
}

/// Items of the opened build that win clearly less on the hero than others of their cost, each with one of its kind
/// and cost that wins more. One the author lists as a choice comes before any other.
fn swaps(data: &GameData, b: &GameBuild, purchases: &[String], tiers: &[ItemTier]) -> Vec<Swap> {
    let listed = |class: &str| b.groups.iter().flat_map(|g| &g.items).any(|l| l.item == class);
    let known: Vec<&ItemTier> = tiers.iter().filter(|t| t.matches >= ENOUGH_BOUGHT).collect();
    let mut weak: Vec<&ItemTier> = known.iter().copied().filter(|t| t.edge <= -CLEAR && purchases.contains(&t.item)).collect();
    weak.sort_by(|a, b| a.edge.total_cmp(&b.edge));
    let mut inside = vec![];
    for i in purchases.iter().filter_map(|c| data.item(c)) {
        parts(data, i, &mut inside);
    }
    let mut out: Vec<Swap> = vec![];
    // A component is bought for what it turns into, so it isn't swapped.
    for t in weak.into_iter().filter(|t| !inside.contains(&t.item.as_str())) {
        let other = known
            .iter()
            .filter(|o| o.cost == t.cost && o.category == t.category && o.edge >= CLEAR && !purchases.contains(&o.item) && !inside.contains(&o.item.as_str()) && !out.iter().any(|s| s.other == o.item))
            .max_by(|a, b| listed(&a.item).cmp(&listed(&b.item)).then(a.edge.total_cmp(&b.edge)));
        if let Some(o) = other {
            out.push(Swap { item: t.item.clone(), edge: t.edge, other: o.item.clone(), other_edge: o.edge, listed: listed(&o.item) });
        }
        if out.len() == CHANGES {
            break;
        }
    }
    out
}

/// The build against the matches it was played in: `stats` are the purchases of its players in `matches` matches,
/// `tiers` how every item does on the hero.
pub fn study(data: &GameData, b: &GameBuild, stats: &[ItemStat], matches: u64, tiers: &[ItemTier]) -> Result<Study, String> {
    let hero = data.heroes.iter().find(|h| h.id == b.hero_id).ok_or("Unknown hero")?;
    let listed: Vec<&Listed> = b.groups.iter().flat_map(|g| &g.items).collect();
    let mut used: Vec<Use> = vec![];
    if matches >= ENOUGH_MATCHES {
        let n = matches as f64;
        for s in stats {
            let Some(item) = data.items.iter().find(|i| i.id == s.item_id).filter(|i| listed.iter().any(|l| l.item == i.class_name)) else { continue };
            used.push(Use {
                item: item.class_name.clone(),
                bought: (s.matches as f64 / n * 100.0).min(100.0),
                kept: (s.matches.saturating_sub(s.sold) as f64 / n * 100.0).min(100.0),
                minute: s.avg_buy_time_s / 60.0,
            });
        }
    }
    let purchases = if used.is_empty() { from_author(data, hero, b) } else { from_players(data, hero, &used) };
    let imbues = listed.iter().filter(|l| purchases.contains(&l.item)).filter_map(|l| Some((l.item.clone(), l.imbue?))).collect();
    let mut opened = BuildInput { hero: hero.class_name.clone(), active: purchases.clone(), purchases, imbues, ability_tiers: vec![0; 4], ..Default::default() };
    // The author's order, as far as the points of a player with that many souls go.
    let mut points = calc::compute(data, &opened)?.ability_points;
    for (ability, tier) in &b.order {
        let cost = AP_COST[*tier as usize - 1];
        if cost > points {
            break;
        }
        points -= cost;
        opened.ability_tiers[*ability] = *tier;
    }
    let mut inside = vec![];
    for i in opened.purchases.iter().filter_map(|c| data.item(c)) {
        parts(data, i, &mut inside);
    }
    let always: Vec<&str> = if used.is_empty() {
        b.groups.iter().filter(|g| !g.optional).flat_map(|g| &g.items).map(|l| l.item.as_str()).collect()
    } else {
        used.iter().filter(|u| u.bought >= USUALLY).map(|u| u.item.as_str()).collect()
    };
    let mut sold: Vec<String> = vec![];
    for class in always {
        if !opened.purchases.iter().any(|p| p == class) && !inside.contains(&class) && !sold.iter().any(|s| s == class) {
            sold.push(class.into());
        }
    }
    let edges = tiers.iter().filter(|t| t.matches >= ENOUGH_BOUGHT && listed.iter().any(|l| l.item == t.item)).map(|t| (t.item.clone(), t.edge)).collect();
    Ok(Study { swaps: swaps(data, b, &opened.purchases, tiers), used, edges, build: opened, sold })
}
