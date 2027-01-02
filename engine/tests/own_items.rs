//! What one player bought on Vyper in 90 days, beside everyone's purchases on her in high-rank matches.

use engine::data::GameData;
use engine::own_items::{own_items, OwnItem, OwnItems, Played};
use engine::popular::ItemStat;
use engine::tiers;

const VYPER: u64 = 58;
const MINE: Played = Played { matches: 255, wins: 140 };
const THEIRS: Played = Played { matches: 18_531, wins: 9_957 };

fn data() -> GameData {
    serde_json::from_str(include_str!("../../src-tauri/data/snapshot.json")).unwrap()
}

fn rows(json: &str) -> Vec<ItemStat> {
    serde_json::from_str(json).unwrap()
}

fn mine() -> Vec<ItemStat> {
    rows(include_str!("own-items/player.json"))
}

fn everyone() -> Vec<ItemStat> {
    rows(include_str!("own-items/everyone.json"))
}

fn name<'a>(d: &'a GameData, class: &str) -> &'a str {
    &d.item(class).unwrap().name
}

fn find<'a>(o: &'a OwnItems, class: &str) -> &'a OwnItem {
    o.items.iter().find(|i| i.item == class).unwrap()
}

#[test]
fn what_works_what_to_change_and_what_to_try() {
    let d = data();
    let o = own_items(&d, VYPER, &mine(), MINE, &everyone(), THEIRS);
    for i in &o.items {
        println!(
            "{:24} {:>3.0}% (others {:>3.0}%)  won {:>4.1}% in {:>3} (others {:>4.1}%)  min {:>4.1} ({:>4.1})  edge {:>5.1} (own {:>4.1})",
            name(&d, &i.item), i.mine.bought, i.others.bought, i.mine.win_rate, i.mine.matches, i.others.win_rate, i.mine.minute, i.others.minute, i.edge, i.own
        );
    }
    println!("works {:?}", o.works.iter().map(|c| name(&d, c)).collect::<Vec<_>>());
    println!("swaps {:?}", o.swaps.iter().map(|s| (name(&d, &s.item), s.edge, name(&d, &s.other), s.other_edge)).collect::<Vec<_>>());
    println!("tries {:?}", o.tries.iter().map(|c| name(&d, c)).collect::<Vec<_>>());
    assert!(o.items.len() > 20);
    // The most bought first.
    assert!(o.items.windows(2).all(|w| w[0].mine.bought >= w[1].mine.bought));
    for c in &o.works {
        let i = find(&o, c);
        assert!(i.mine.bought >= 30.0 && i.edge >= 1.0 && i.mine.win_rate >= 140.0 / 2.55, "{c}");
    }
    for s in &o.swaps {
        let (a, b) = (d.item(&s.item).unwrap(), d.item(&s.other).unwrap());
        assert_eq!((a.cost, &a.category), (b.cost, &b.category));
        assert!(find(&o, &s.item).mine.bought >= 30.0 && s.edge <= -1.0 && s.other_edge >= 1.0);
    }
    for c in &o.tries {
        let i = find(&o, c);
        assert!(i.others.bought >= 20.0 && i.mine.bought < i.others.bought / 2.0 && i.edge >= 1.0, "{c}");
        assert!(!o.works.contains(c) && !o.swaps.iter().any(|s| &s.other == c));
    }
}

#[test]
fn own_results_count_only_as_far_as_they_can_be_trusted() {
    let d = data();
    let theirs = everyone();
    let o = own_items(&d, VYPER, &mine(), MINE, &theirs, THEIRS);
    let plain = tiers::item_tiers(&d, engine::brawl::Mode::Normal, &theirs, THEIRS.matches);
    for i in &o.items {
        // What is left of it is everyone's result.
        let all = plain.iter().find(|t| t.item == i.item).unwrap();
        assert!((i.edge - i.own - all.edge).abs() < 1e-9, "{}", i.item);
        // How much more the player wins with it than usual, next to what others do: a part of it, the more the more
        // matches there are, and never as much as half in these 255.
        let raw = (i.mine.win_rate - 140.0 / 2.55) - (i.others.win_rate - THEIRS.wins as f64 / THEIRS.matches as f64 * 100.0);
        if i.mine.matches > 0 {
            assert!((i.own / raw - i.mine.matches as f64 / (i.mine.matches as f64 + 450.0)).abs() < 1e-6, "{}", i.item);
            assert!(i.own.abs() < raw.abs() * 0.37);
        } else {
            assert_eq!(i.own, 0.0);
        }
    }
}

#[test]
fn a_few_matches_say_nothing() {
    let d = data();
    let o = own_items(&d, VYPER, &mine(), Played { matches: 9, wins: 6 }, &everyone(), THEIRS);
    assert!(o.items.is_empty() && o.works.is_empty() && o.swaps.is_empty() && o.tries.is_empty());
}
