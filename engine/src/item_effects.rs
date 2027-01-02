//! What each item does for its buyers in a match: the healing and the damage it gives, what its stats add to its
//! owner's own damage, the damage it blocks, and how long it holds enemies.
//!
//! The game names the item for the damage and the healing it gives itself. The rest it only writes down for the player
//! as a whole, so that part is worked out: what an item blocks and how long it holds enemies by comparing players with
//! and without it, and what its stats add by playing its owner's fights with and without it. `examples/item_effects.rs`
//! does it over thousands of matches and writes `data/item-effects.json`.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use serde::{Deserialize, Serialize};

use crate::brawl::Mode;
use crate::data::Item;
use crate::team;

/// The numbers of a row, in the file's order. All but `buyers` are averages per buyer and match: minutes, the percent of
/// them it ended for in a way, amounts, and for what holds enemies the seconds, added up over the enemies.
pub const COLUMNS: [&str; 22] = [
    "buyers",
    "minutes",
    "built",
    "sold",
    "healing",
    "healing_allies",
    "healing_cut",
    "damage",
    "damage_kills",
    "damage_other",
    "stats_gun",
    "stats_spirit",
    "stats_melee",
    "blocked_bullets",
    "blocked_spirit",
    "blocked_any",
    "blocked_allies",
    "stun",
    "silence",
    "disarm",
    "root",
    "slow",
];

/// The row of all heroes together, where the others have a hero's id.
pub const EVERYONE: u64 = 0;

/// What the game's records keep for a player as a whole, without naming the item it came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unnamed {
    /// Damage that didn't reach the player's health, by what stopped it.
    Bullets,
    Melee,
    Spirit,
    Barrier,
    Immune,
    Saved,
    Evaded,
    /// Time the player held enemies.
    Stun,
    Silence,
    Disarm,
    Root,
    Slow,
}

impl Unnamed {
    pub const ALL: [Unnamed; 12] = [
        Unnamed::Bullets,
        Unnamed::Melee,
        Unnamed::Spirit,
        Unnamed::Barrier,
        Unnamed::Immune,
        Unnamed::Saved,
        Unnamed::Evaded,
        Unnamed::Stun,
        Unnamed::Silence,
        Unnamed::Disarm,
        Unnamed::Root,
        Unnamed::Slow,
    ];

    /// The name the records have for it.
    pub fn recorded(self) -> &'static str {
        match self {
            Unnamed::Bullets => "Citadel_Graph_Mitigation_BulletResist",
            Unnamed::Melee => "Citadel_Graph_Mitigation_MeleeResist",
            Unnamed::Spirit => "Citadel_Graph_Mitigation_SpiritResist",
            Unnamed::Barrier => "Citadel_Graph_Mitigation_Barrier",
            Unnamed::Immune => "Citadel_Graph_Mitigation_Immunity",
            Unnamed::Saved => "Citadel_Graph_Mitigation_ItemsAndAbilities",
            Unnamed::Evaded => "Citadel_Graph_Mitigation_Evasion",
            Unnamed::Stun => "Citadel_Graph_CrowdControl_Stun",
            Unnamed::Silence => "Citadel_Graph_CrowdControl_Silence",
            Unnamed::Disarm => "Citadel_Graph_CrowdControl_Disarm",
            Unnamed::Root => "Citadel_Graph_CrowdControl_Root",
            Unnamed::Slow => "Citadel_Graph_CrowdControl_Slow",
        }
    }

    /// The column of the file it goes into.
    pub fn column(self) -> &'static str {
        match self {
            Unnamed::Bullets | Unnamed::Melee => "blocked_bullets",
            Unnamed::Spirit => "blocked_spirit",
            Unnamed::Barrier | Unnamed::Immune | Unnamed::Saved | Unnamed::Evaded => "blocked_any",
            Unnamed::Stun => "stun",
            Unnamed::Silence => "silence",
            Unnamed::Disarm => "disarm",
            Unnamed::Root => "root",
            Unnamed::Slow => "slow",
        }
    }
}

/// Whether an item can do that at all, by its own stats and text. Its buyers can have more of something for another
/// reason, like the hero who buys it, and that is not the item's work.
pub fn can(item: &Item, what: Unnamed) -> bool {
    let gives = |modifiers: &[&str]| item.props.iter().any(|p| p.value > 0.0 && p.modifier.as_deref().is_some_and(|m| modifiers.contains(&m.trim_start_matches("MODIFIER_VALUE_"))));
    let lasts = |key: &str| item.props.iter().any(|p| p.key == key && p.value > 0.0);
    let says = |words: &[&str]| words.iter().any(|w| item.description.contains(w));
    match what {
        Unnamed::Bullets => gives(&["BULLET_ARMOR_DAMAGE_RESIST", "BULLET_RESIST_NON_HERO"]),
        // Bullet resist stops a part of melee damage too.
        Unnamed::Melee => gives(&["MELEE_RESIST", "BULLET_ARMOR_DAMAGE_RESIST", "BULLET_RESIST_NON_HERO"]),
        Unnamed::Spirit => gives(&["TECH_RESIST"]),
        Unnamed::Barrier => gives(&["BARRIER_HEALTH"]),
        Unnamed::Immune => says(&["immune to bullets", "death immune", "Invulnerable", "invincible"]),
        Unnamed::Saved => says(&["damage you take is", "preventing all weapon damage", "protects you from the damage"]),
        Unnamed::Evaded => says(&["evade bullets"]),
        Unnamed::Stun => lasts("StunDuration"),
        Unnamed::Silence => team::silences_enemies(item),
        Unnamed::Disarm => team::disarms_enemies(item),
        Unnamed::Root => lasts("TetherDuration") || says(&["Freezing"]),
        Unnamed::Slow => team::slows_enemies(item),
    }
}

/// Whether an item's protection can go to a teammate.
pub fn protects_allies(item: &Item) -> bool {
    ["self-cast", "self cast", "nearby friendly", "nearby allies"].iter().any(|w| item.description.contains(w))
        && [Unnamed::Bullets, Unnamed::Spirit, Unnamed::Barrier].iter().any(|w| can(item, *w))
}

#[derive(Debug, Default, Deserialize)]
struct Measured {
    matches: u32,
    from: String,
    to: String,
    /// Players of each hero in those matches.
    players: BTreeMap<u64, u64>,
    /// The rows of each item: for everyone together, and for each hero with enough buyers. Trailing zeros are left out.
    items: BTreeMap<String, BTreeMap<u64, Vec<f64>>>,
}

#[derive(Debug, Deserialize)]
struct File {
    columns: Vec<String>,
    normal: Measured,
    street_brawl: Measured,
}

fn file() -> &'static File {
    static FILE: LazyLock<File> = LazyLock::new(|| serde_json::from_str(include_str!("../data/item-effects.json")).expect("item-effects.json"));
    &FILE
}

fn measured(mode: Mode) -> &'static Measured {
    match mode {
        Mode::Normal => &file().normal,
        Mode::StreetBrawl => &file().street_brawl,
    }
}

/// What an item does for a buyer in a match, on average. Amounts are health points, times are seconds.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Effects {
    /// The item's class name.
    pub item: String,
    /// The hero the numbers are for; `None` for all of them together.
    pub hero_id: Option<u64>,
    /// Players in the sample who bought it, and their percent of all players, or of that hero's.
    pub buyers: u64,
    pub share: f64,
    /// How long it is held, in minutes.
    pub minutes: f64,
    /// Percent of its buyers who built it into a bigger item, and who sold it. The rest kept it to the end.
    pub built: f64,
    pub sold: f64,
    /// Healing, and the part of it that went to teammates. The enemy healing it kept from happening.
    pub healing: f64,
    pub healing_allies: f64,
    pub healing_cut: f64,
    /// Damage of its own to heroes, the part of it in kills, and its damage to everything else.
    pub damage: f64,
    pub damage_kills: f64,
    pub damage_other: f64,
    /// What its stats add to its owner's damage to heroes: with the gun, with abilities and items, and in melee.
    pub stats_gun: f64,
    pub stats_spirit: f64,
    pub stats_melee: f64,
    /// Damage it blocks: of bullets and melee, of spirit, and of any kind. The part of it blocked for teammates.
    pub blocked_bullets: f64,
    pub blocked_spirit: f64,
    pub blocked_any: f64,
    pub blocked_allies: f64,
    /// Seconds enemies are held, added up over the enemies.
    pub stun: f64,
    pub silence: f64,
    pub disarm: f64,
    pub root: f64,
    pub slow: f64,
}

fn read(item: &str, hero: u64, row: &[f64], players: u64) -> Effects {
    let of = |name: &str| file().columns.iter().position(|c| c == name).and_then(|i| row.get(i)).copied().unwrap_or(0.0);
    Effects {
        item: item.to_string(),
        hero_id: (hero != EVERYONE).then_some(hero),
        buyers: of("buyers") as u64,
        share: 100.0 * of("buyers") / players.max(1) as f64,
        minutes: of("minutes"),
        built: of("built"),
        sold: of("sold"),
        healing: of("healing"),
        healing_allies: of("healing_allies"),
        healing_cut: of("healing_cut"),
        damage: of("damage"),
        damage_kills: of("damage_kills"),
        damage_other: of("damage_other"),
        stats_gun: of("stats_gun"),
        stats_spirit: of("stats_spirit"),
        stats_melee: of("stats_melee"),
        blocked_bullets: of("blocked_bullets"),
        blocked_spirit: of("blocked_spirit"),
        blocked_any: of("blocked_any"),
        blocked_allies: of("blocked_allies"),
        stun: of("stun"),
        silence: of("silence"),
        disarm: of("disarm"),
        root: of("root"),
        slow: of("slow"),
    }
}

/// What the items of a mode do, and the matches that were measured.
#[derive(Debug, Clone, Default, Serialize)]
pub struct EffectsReport {
    pub matches: u32,
    /// Days of the first and the last match, like 2027-01-02.
    pub from: String,
    pub to: String,
    pub items: Vec<Effects>,
}

/// What each item of a mode does, for every hero together or for one. An item too few players of the hero buy is left
/// out.
pub fn effects(mode: Mode, hero: Option<u64>) -> EffectsReport {
    let m = measured(mode);
    let hero = hero.unwrap_or(EVERYONE);
    let players = if hero == EVERYONE { m.players.values().sum() } else { m.players.get(&hero).copied().unwrap_or(0) };
    EffectsReport {
        matches: m.matches,
        from: m.from.clone(),
        to: m.to.clone(),
        items: m.items.iter().filter_map(|(item, rows)| Some(read(item, hero, rows.get(&hero)?, players))).collect(),
    }
}

/// What one item does on each hero with enough buyers, those who buy it the most first.
pub fn by_hero(mode: Mode, item: &str) -> Vec<Effects> {
    let m = measured(mode);
    let mut out: Vec<Effects> = m
        .items
        .get(item)
        .into_iter()
        .flatten()
        .filter(|(hero, _)| **hero != EVERYONE)
        .map(|(hero, row)| read(item, *hero, row, m.players.get(hero).copied().unwrap_or(0)))
        .collect();
    out.sort_by(|a, b| b.share.total_cmp(&a.share));
    out
}
