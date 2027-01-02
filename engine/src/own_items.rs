//! The items a player buys on a hero, beside what everyone else of some ranks buys on it: what works for them, what
//! to change and what is worth a try.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::brawl::Mode;
use crate::data::GameData;
use crate::popular::ItemStat;
use crate::tiers::{self, ItemTier};

/// A player's own results with an item count as much as everyone's once they have this many matches with it. Over 20
/// players with hundreds of matches on their hero, what each won more or less with an item than others do had a spread
/// of 2.3 points that came back in the hundred days before (460 items; 1.7 to 2.8). Luck alone moves it by 8 points in
/// 40 matches.
const OWN_PRIOR: f64 = 450.0;
/// Fewer matches on the hero say nothing about what the player buys.
pub const ENOUGH_MATCHES: u64 = 10;
/// An item is the player's when it is bought in this share of the matches, percent.
const USUAL: f64 = 30.0;
/// The player rarely buys an item when it is less than this part of how often others do.
const RARELY: f64 = 0.5;
/// Others buy an item worth a try in this share of their matches, percent, and one to change to in `KNOWN`.
const WELL_KNOWN: f64 = 20.0;
const KNOWN: f64 = 5.0;
/// An item listed is bought in this share of the matches by either, percent.
const LISTED: f64 = 8.0;
/// Items of each kind named.
const NAMED: usize = 3;

/// The matches and wins a purchase statistic comes from.
#[derive(Debug, Clone, Copy, Default, Serialize)]
pub struct Played {
    pub matches: u64,
    pub wins: u64,
}

impl Played {
    fn rate(self) -> f64 {
        if self.matches > 0 { self.wins as f64 / self.matches as f64 * 100.0 } else { 0.0 }
    }
}

/// How one side does with an item.
#[derive(Debug, Clone, Copy, Default, Serialize)]
pub struct Side {
    /// Matches with it, percent of them won, percent of all matches on the hero it is bought in, and when on average.
    pub matches: u64,
    pub win_rate: f64,
    pub bought: f64,
    pub minute: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct OwnItem {
    pub item: String,
    pub mine: Side,
    pub others: Side,
    /// Points it wins more than others of its cost on the hero: everyone's result, moved by the player's own as far as
    /// that can be trusted. `own` is how far that was.
    pub edge: f64,
    pub own: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct OwnItems {
    pub hero_id: u64,
    pub mine: Played,
    pub others: Played,
    /// Every item that the player or the others buy now and then, the player's most bought ones first. Empty when the
    /// player has too few matches on the hero.
    pub items: Vec<OwnItem>,
    /// What the player buys and should keep buying, the best first.
    pub works: Vec<String>,
    /// What the player buys that does badly, each with something of its kind and cost that does well.
    pub swaps: Vec<tiers::Swap>,
    /// What others often buy and win with, and the player rarely does.
    pub tries: Vec<String>,
}

fn sides(data: &GameData, rows: &[ItemStat], of: Played) -> BTreeMap<String, Side> {
    let mut out: BTreeMap<String, (u64, u64, f64)> = BTreeMap::new();
    for r in rows {
        let Some(item) = data.items.iter().find(|i| i.id == r.item_id) else { continue };
        let e = out.entry(item.class_name.clone()).or_default();
        e.0 += r.matches;
        e.1 += r.wins;
        e.2 += r.avg_buy_time_s * r.matches as f64;
    }
    let side = |(matches, wins, time): (u64, u64, f64)| Side {
        matches,
        win_rate: Played { matches, wins }.rate(),
        bought: (matches as f64 / of.matches.max(1) as f64 * 100.0).min(100.0),
        minute: time / matches.max(1) as f64 / 60.0,
    };
    out.into_iter().map(|(item, sums)| (item, side(sums))).collect()
}

/// The player's purchases on a hero (`mine` rows out of `my` matches) beside everyone else's (`theirs` out of `their`).
pub fn own_items(data: &GameData, hero_id: u64, mine: &[ItemStat], my: Played, theirs: &[ItemStat], their: Played) -> OwnItems {
    let mut out = OwnItems { hero_id, mine: my, others: their, items: vec![], works: vec![], swaps: vec![], tries: vec![] };
    if my.matches < ENOUGH_MATCHES {
        return out;
    }
    let (own, others) = (sides(data, mine, my), sides(data, theirs, their));
    // Everyone's result with each item, moved by what the player wins more with it than usual, next to what others do.
    let mut ranked: Vec<ItemTier> = tiers::item_tiers(data, Mode::Normal, theirs, their.matches);
    for t in &mut ranked {
        let m = own.get(&t.item).copied().unwrap_or_default();
        let shift = if m.matches > 0 { (m.win_rate - my.rate()) - (t.win_rate - their.rate()) } else { 0.0 };
        let moved = shift * m.matches as f64 / (m.matches as f64 + OWN_PRIOR);
        t.edge += moved;
        if m.bought >= LISTED || t.pick_rate >= LISTED {
            out.items.push(OwnItem { item: t.item.clone(), mine: m, others: others.get(&t.item).copied().unwrap_or_default(), edge: t.edge, own: moved });
        }
    }
    out.items.sort_by(|a, b| b.mine.bought.total_cmp(&a.mine.bought).then(b.others.bought.total_cmp(&a.others.bought)));
    let usual: Vec<String> = out.items.iter().filter(|i| i.mine.bought >= USUAL).map(|i| i.item.clone()).collect();
    let well = |i: &&OwnItem| i.edge >= tiers::CLEAR && i.others.matches >= tiers::ENOUGH_BOUGHT;
    // What the player wins less with than usual doesn't work for them, however others do with it.
    let mut works: Vec<&OwnItem> = out.items.iter().filter(|i| usual.contains(&i.item) && i.mine.win_rate >= my.rate()).filter(well).collect();
    works.sort_by(|a, b| b.edge.total_cmp(&a.edge));
    out.works = works.into_iter().take(NAMED).map(|i| i.item.clone()).collect();
    ranked.retain(|t| usual.contains(&t.item) || t.pick_rate >= KNOWN);
    out.swaps = tiers::swaps(data, &usual, &ranked, NAMED, |_| false);
    let mut tries: Vec<&OwnItem> = out
        .items
        .iter()
        .filter(|i| i.others.bought >= WELL_KNOWN && i.mine.bought < i.others.bought * RARELY && !out.swaps.iter().any(|s| s.other == i.item))
        .filter(well)
        .collect();
    let gain = |i: &OwnItem| i.edge * (i.others.bought - i.mine.bought);
    tries.sort_by(|a, b| gain(b).total_cmp(&gain(a)));
    out.tries = tries.into_iter().take(NAMED).map(|i| i.item.clone()).collect();
    out
}
