use engine::build::{resolve, BuildInput};
use engine::data::GameData;
use engine::combo::{self, Action, ComboInput};
use engine::{calc, kills, suggest, threats};

fn data() -> GameData {
    serde_json::from_str(include_str!("../../src-tauri/data/snapshot.json")).unwrap()
}

fn class_of(d: &GameData, name: &str) -> String {
    d.items.iter().find(|i| i.name == name).unwrap_or_else(|| panic!("{name} missing")).class_name.clone()
}

fn build(d: &GameData, hero: &str, items: &[&str]) -> BuildInput {
    BuildInput {
        hero: d.heroes.iter().find(|h| h.name == hero).unwrap().class_name.clone(),
        purchases: items.iter().filter(|n| d.items.iter().any(|i| i.name == **n)).map(|n| class_of(d, n)).collect(),
        ..Default::default()
    }
}

/// A build with no health of its own to speak of.
fn glass(d: &GameData) -> BuildInput {
    build(d, "Rem", &["Extra Charge", "Mystic Burst", "Improved Spirit", "Mystic Vulnerability", "Rapid Recharge", "Improved Burst", "Spirit Shredder", "Escalating Exposure", "Boundless Spirit"])
}

/// The build as it is at a stage.
fn at(b: &BuildInput, d: &GameData, s: &threats::Stage) -> BuildInput {
    let stage = BuildInput { souls: Some(s.souls), ability_tiers: s.tiers.clone(), ..b.clone() };
    let bought = resolve(d, &stage).steps.iter().take_while(|x| x.total_spent <= s.souls).count();
    BuildInput { purchases: b.purchases[..bought].to_vec(), ..stage }
}

#[test]
fn every_other_hero_goes_all_in_with_its_usual_build() {
    let d = data();
    let b = glass(&d);
    let started = std::time::Instant::now();
    let t = threats::chart(&d, &b, false).unwrap();
    println!("without items: {:?}", started.elapsed());
    assert_eq!(t.stages.iter().map(|s| s.minute).collect::<Vec<_>>(), [10, 20, 30]);
    // Everyone the other table has, but the player's own hero.
    let all = kills::chart(&d, &b, &Default::default(), false).unwrap().heroes.len();
    assert_eq!(t.heroes.len(), all - 1);
    assert!(t.heroes.iter().all(|h| h.hero != b.hero));
    for (i, s) in t.stages.iter().enumerate() {
        let me = at(&b, &d, s);
        let sheet = calc::compute(&d, &me).unwrap();
        assert_eq!((s.health, s.bullet_resist), (sheet.stat("max_health").unwrap(), sheet.stat("bullet_resist").unwrap()));
        assert_eq!(s.killers, t.heroes.iter().filter(|h| h.cells[i].in_time).count());
        for h in &t.heroes {
            let c = &h.cells[i];
            assert!(c.items.len() >= 2, "{} at {} has {:?}", h.name, s.minute, c.items);
            assert_eq!(c.in_time, c.kill_time.is_some_and(|x| x <= t.seconds), "{}", h.name);
            assert_eq!(c.kill_time.is_some(), c.left == 0.0, "{}", h.name);
            assert!(!c.hits.is_empty() && c.hits.windows(2).all(|w| w[0].amount >= w[1].amount), "{}", h.name);
        }
    }
    // Someone kills a build without health, and not everyone does.
    assert!(t.stages.iter().all(|s| s.killers > 0 && s.killers < t.heroes.len()), "{:?}", t.stages.iter().map(|s| s.killers).collect::<Vec<_>>());
}

#[test]
fn the_item_named_keeps_the_player_alive() {
    let d = data();
    let b = glass(&d);
    let started = std::time::Instant::now();
    let t = threats::chart(&d, &b, true).unwrap();
    println!("with items: {:?}", started.elapsed());
    // Each fight again on its own, with the hero's build as it was measured.
    let typical: serde_json::Value = serde_json::from_str(include_str!("../data/typical-heroes.json")).unwrap();
    let kills = |hero: &threats::Row, i: usize, me: &BuildInput, actives: &[String]| {
        let r = &typical["heroes"][hero.hero_id.to_string()][i]["build"];
        let other = BuildInput {
            hero: hero.hero.clone(),
            purchases: serde_json::from_value(r["items"].clone()).unwrap(),
            souls: Some(r["souls"].as_f64().unwrap() as u32),
            ability_tiers: serde_json::from_value(r["tiers"].clone()).unwrap(),
            imbues: serde_json::from_value(r["imbues"].clone()).unwrap(),
            ..Default::default()
        };
        threats::all_in(&d, other, me, actives).unwrap().kill_time
    };
    let mut found = 0;
    for (i, s) in t.stages.iter().enumerate() {
        let me = at(&b, &d, s);
        println!("minute {}: {:.0} health with {:?}, killed by {} of {}", s.minute, s.health, s.items, s.killers, t.heroes.len());
        for saver in &s.savers {
            println!("   {} ({}): {} fewer", saver.name, saver.paid, saver.saves);
            assert!(saver.saves > 0 && saver.saves <= s.killers && !saver.owned);
        }
        // The best for its price comes first.
        assert!(s.savers.windows(2).all(|w| w[0].saves as f64 / w[0].paid as f64 >= w[1].saves as f64 / w[1].paid as f64));
        for h in &t.heroes {
            let c = &h.cells[i];
            assert_eq!(c.kill_time, kills(h, i, &me, &[]), "{} at {}", h.name, s.minute);
            let Some(saver) = &c.saver else { continue };
            assert!(c.in_time, "{} does not kill in time", h.name);
            found += 1;
            let mut with = me.clone();
            with.purchases.push(saver.item.clone());
            let active = suggest::DEFENSIVE_ACTIVES.contains(&saver.name.as_str());
            let then = kills(h, i, &with, if active { std::slice::from_ref(&saver.item) } else { &[] });
            assert!(then.is_none_or(|x| x > t.seconds), "{} at {} still kills in {then:?} with {}", h.name, s.minute, saver.name);
        }
    }
    assert!(found > 0);
}

#[test]
fn an_active_item_of_the_build_comes_first_and_costs_nothing() {
    let d = data();
    let mut b = glass(&d);
    b.purchases.insert(0, class_of(&d, "Ethereal Shift"));
    let t = threats::chart(&d, &b, true).unwrap();
    let s = t.stages.iter().find(|s| s.items.iter().any(|i| i == "Ethereal Shift") && s.killers > 0).expect("the item is never there when someone kills");
    let first = &s.savers[0];
    println!("{} saves from {} of {}", first.name, first.saves, s.killers);
    assert_eq!((first.name.as_str(), first.owned, first.paid), ("Ethereal Shift", true, 0));
    // Whoever it stops, nothing has to be bought against.
    assert_eq!(t.heroes.iter().flat_map(|h| &h.cells).filter_map(|c| c.saver.as_ref()).filter(|x| x.owned && x.paid > 0).count(), 0);
}

#[test]
fn health_and_resists_lower_the_number_of_killers() {
    let d = data();
    let soft = glass(&d);
    let hard = BuildInput { purchases: ["Extra Health", "Battle Vest", "Enchanter's Emblem", "Fortitude", "Improved Spirit", "Spirit Resilience", "Bullet Resilience", "Colossus"].iter().filter(|n| d.items.iter().any(|i| i.name == **n)).map(|n| class_of(&d, n)).collect(), ..soft.clone() };
    let killers = |b: &BuildInput| threats::chart(&d, b, false).unwrap().stages.iter().map(|s| s.killers).collect::<Vec<_>>();
    let (soft, hard) = (killers(&soft), killers(&hard));
    println!("{soft:?} against {hard:?}");
    assert!(soft.iter().zip(&hard).all(|(a, b)| b < a), "{soft:?} against {hard:?}");
}

#[test]
fn a_person_pauses_between_casts_and_does_nothing_else_while_channelling() {
    let d = data();
    let bebop = BuildInput { souls: Some(20_000), ability_tiers: vec![1, 1, 1, 1], ..build(&d, "Bebop", &[]) };
    let actions: Vec<Action> = (0..4).map(|index| Action::Ability { index, duration: None, hits: None }).chain([Action::Shoot { seconds: 3.0 }]).collect();
    let fight = |beat: f64| combo::simulate(&d, &bebop, &ComboInput { actions: actions.clone(), beat, ..Default::default() }).unwrap();
    let first = |r: &combo::ComboResult, source: &str| r.events.iter().find(|e| e.source == source && e.damage.is_some()).map(|e| e.time).unwrap();
    let (machine, person) = (fight(0.0), fight(0.5));
    let beam = d.heroes.iter().find(|h| h.name == "Bebop").unwrap().abilities[3].props.iter().find(|p| p.key == "AbilityChannelTime").unwrap().value;
    // The pauses before the second, the third and the fourth ability, and then the whole beam.
    assert!((first(&person, "Weapon") - first(&machine, "Weapon") - 1.5 - beam).abs() < 1e-6, "{} and {}", first(&machine, "Weapon"), first(&person, "Weapon"));
    // Nothing is lost by it but time.
    assert!((person.total - machine.total).abs() / machine.total < 0.05, "{} and {}", machine.total, person.total);
}

#[test]
fn the_kill_time_read_off_a_fight_is_the_one_of_the_fight_run_again() {
    let d = data();
    let haze = BuildInput { souls: Some(20_000), ability_tiers: vec![2, 1, 3, 1], ..build(&d, "Haze", &["Mystic Burst", "Toxic Bullets", "Titanic Magazine", "Burst Fire"]) };
    let input = suggest::all_in(&d, &haze, 8.0).unwrap();
    let against = |health: f64, bullet_resist: f64, spirit_resist: f64| {
        combo::simulate(&d, &BuildInput { target: engine::build::Target { health, bullet_resist, spirit_resist }, ..haze.clone() }, &input).unwrap()
    };
    let r = against(1800.0, 0.0, 0.0);
    for (health, bullet, spirit) in [(1800.0, 0.0, 0.0), (2300.0, 0.0, 0.0), (1800.0, 25.0, 0.0), (2100.0, 15.0, 30.0)] {
        let (read, run) = (r.kill_time_on(health, bullet, spirit), against(health, bullet, spirit).kill_time);
        println!("{health} health, {bullet}% and {spirit}%: read {read:?}, run {run:?}");
        assert!((read.unwrap() - run.unwrap()).abs() < 0.15);
    }
    assert!(r.kill_time_on(1e6, 0.0, 0.0).is_none());
}
