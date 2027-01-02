use engine::brawl::Mode;
use engine::data::{GameData, Item};
use engine::item_effects::{by_hero, can, effects, protects_allies, Effects, Unnamed, COLUMNS};

fn data() -> GameData {
    serde_json::from_str(include_str!("../../src-tauri/data/snapshot.json")).unwrap()
}

fn named<'a>(d: &'a GameData, name: &str) -> &'a Item {
    d.items.iter().find(|i| i.name == name).unwrap_or_else(|| panic!("no item {name}"))
}

#[test]
fn an_item_is_only_credited_with_what_it_can_do() {
    let d = data();
    let does = |name: &str, what: Unnamed| can(named(&d, name), what);
    assert!(does("Bullet Resilience", Unnamed::Bullets) && !does("Bullet Resilience", Unnamed::Spirit));
    assert!(does("Spirit Resilience", Unnamed::Spirit) && !does("Spirit Resilience", Unnamed::Barrier));
    assert!(does("Silence Wave", Unnamed::Silence) && !does("Silence Wave", Unnamed::Disarm));
    assert!(does("Disarming Hex", Unnamed::Disarm) && !does("Disarming Hex", Unnamed::Stun));
    assert!(does("Knockdown", Unnamed::Stun));
    assert!(does("Mystic Slow", Unnamed::Slow));
    // These two make their owner hard to slow, they slow nobody.
    assert!(!does("Magic Carpet", Unnamed::Slow) && !does("Fleetfoot", Unnamed::Slow));
    // A plain stat item does nothing of the kind.
    for what in Unnamed::ALL {
        assert!(!does("Extra Charge", what), "Extra Charge: {what:?}");
    }
    assert!(protects_allies(named(&d, "Divine Barrier")) && !protects_allies(named(&d, "Bullet Resilience")));
}

#[test]
fn the_measured_file_fits_the_game() {
    let d = data();
    for (mode, least) in [(Mode::Normal, 120), (Mode::StreetBrawl, 100)] {
        let all = effects(mode, None);
        assert!(all.matches >= 2_000 && all.from <= all.to && all.from.len() == 10, "{} matches from {} to {}", all.matches, all.from, all.to);
        assert!(all.items.len() >= least, "{} items", all.items.len());
        for e in &all.items {
            let item = d.items.iter().find(|i| i.class_name == e.item).unwrap_or_else(|| panic!("{} is not in the game", e.item));
            let n = &item.name;
            assert!(e.hero_id.is_none() && e.buyers > 0 && e.share > 0.0 && e.share <= 100.0 && e.minutes > 0.0 && e.minutes < 60.0, "{n}: {e:?}");
            // A part is never more than the whole.
            assert!(e.built >= 0.0 && e.sold >= 0.0 && e.built + e.sold <= 100.1, "{n}: {e:?}");
            assert!(e.healing_allies <= e.healing && e.damage_kills <= e.damage && e.blocked_allies <= e.blocked_bullets + e.blocked_spirit + e.blocked_any + 1.0, "{n}: {e:?}");
            let numbers = [e.healing, e.healing_cut, e.damage, e.damage_other, e.stats_gun, e.stats_spirit, e.stats_melee, e.blocked_bullets, e.blocked_spirit, e.blocked_any, e.stun, e.silence, e.disarm, e.root, e.slow];
            assert!(numbers.iter().all(|x| x.is_finite() && *x >= 0.0 && *x < 60_000.0), "{n}: {e:?}");
            for (what, n) in [(Unnamed::Stun, e.stun), (Unnamed::Silence, e.silence), (Unnamed::Disarm, e.disarm), (Unnamed::Root, e.root), (Unnamed::Slow, e.slow)] {
                assert!(n == 0.0 || can(item, what), "{} can't {what:?}", item.name);
            }
        }
    }
    assert_eq!(COLUMNS.len(), 22);
}

#[test]
fn known_items_do_what_they_are_bought_for() {
    let d = data();
    let all = effects(Mode::Normal, None);
    let of = |name: &str| -> &Effects { all.items.iter().find(|e| e.item == named(&d, name).class_name).unwrap() };
    assert!(of("Restorative Shot").healing > 500.0 && of("Restorative Shot").healing_allies == 0.0);
    assert!(of("Healing Nova").healing_allies > 1_000.0);
    assert!(of("Healbane").healing_cut > 500.0);
    assert!(of("Tankbuster").damage > 1_500.0 && of("Tankbuster").damage_kills > 0.0);
    assert!(of("Bullet Resilience").blocked_bullets > 2_000.0 && of("Bullet Resilience").blocked_spirit == 0.0);
    assert!(of("Spirit Resilience").blocked_spirit > 2_000.0 && of("Spirit Resilience").blocked_bullets == 0.0);
    assert!(of("Divine Barrier").blocked_allies > 1_000.0);
    assert!(of("Titanic Magazine").stats_gun > 500.0 && of("Titanic Magazine").damage == 0.0);
    assert!(of("Silence Wave").silence > 5.0);
    // A small part of a bigger item goes into it; the one that brings souls is sold when it is done.
    assert!(of("Extra Spirit").built > 80.0 && of("Extra Spirit").sold < 10.0);
    assert!(of("Golden Goose Egg").sold > 60.0 && of("Golden Goose Egg").built == 0.0);
}

#[test]
fn a_heros_numbers_are_its_own() {
    let d = data();
    let item = &named(&d, "Restorative Shot").class_name;
    let heroes = by_hero(Mode::Normal, item);
    assert!(heroes.len() > 5 && heroes.windows(2).all(|w| w[0].share >= w[1].share));
    assert!(heroes.iter().all(|e| d.heroes.iter().any(|h| Some(h.id) == e.hero_id) && e.share <= 100.0));
    // The same numbers stand in the hero's own list.
    let first = &heroes[0];
    let own = effects(Mode::Normal, first.hero_id);
    let there = own.items.iter().find(|e| e.item == *item).unwrap();
    assert_eq!((there.healing, there.buyers, there.share), (first.healing, first.buyers, first.share));
    // Nothing is made up for a hero or an item nobody knows.
    assert!(effects(Mode::Normal, Some(999_999)).items.is_empty() && by_hero(Mode::Normal, "nothing").is_empty());
}
