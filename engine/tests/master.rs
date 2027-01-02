use engine::data::GameData;
use engine::master::{self, MasterInput};
use engine::popular::{self, Ally, Enemy, HeroStat, ItemStat, Matchup};

fn data() -> GameData {
    serde_json::from_str(include_str!("data/snapshot.json")).unwrap()
}

fn stats(json: &str) -> Vec<ItemStat> {
    serde_json::from_str(json).unwrap()
}

fn hero_matches(id: u64) -> u64 {
    let heroes: Vec<HeroStat> = serde_json::from_str(include_str!("popular/hero-stats.json")).unwrap();
    heroes.iter().find(|h| h.hero_id == id).unwrap().matches
}

#[test]
fn the_master_build_fills_every_phase_within_its_souls() {
    let d = data();
    let haze = popular::popular_build(&d, 13, hero_matches(13), &stats(include_str!("popular/items-haze.json"))).unwrap();
    let infernus = popular::popular_build(&d, 1, hero_matches(1), &stats(include_str!("popular/items-infernus.json"))).unwrap();
    let general = stats(include_str!("popular/items-all.json"));
    let vs_infernus = popular::lifts(&d, &general, &stats(include_str!("popular/items-infernus.json")), &stats(include_str!("popular/items-vs-infernus.json")));
    let enemies = [Enemy { hero_id: 1, build: &infernus, lifts: &vs_infernus }];
    let core: Vec<String> = haze.core.iter().map(|c| c.item.clone()).collect();
    let phase_stats = stats(include_str!("popular/phases-haze.json"));
    let scaling = vec![(1, 6.0)];
    let allies = [Ally { hero_id: 1, build: &infernus }];
    let matchup = Matchup { my_hero: Some("hero_haze"), my_spirit: Some(false), my_gun_pct: None, my_core: &core, allies: &allies, enemies: &enemies, lane: &[1], ranged: true };
    let input = MasterInput {
        matchup,
        hero_id: 13,
        phase_stats: &phase_stats,
        hero_matches: hero_matches(13),
        own_build: &haze,
        focus: "auto",
        damage: "auto",
        scaling: &scaling,
        bought: &[("upgrade_headshot_booster".into(), 2_000), ("upgrade_toxic_bullets".into(), 12_000)],
    };
    let build = master::master_build(&d, &input).unwrap();
    println!("{} as {} ({}) | notes {:?}", build.hero_name, build.focus_name, build.style, build.notes);
    for (i, phase) in build.phases.iter().enumerate() {
        println!("-- {} ({}-{}) sold {:?}", phase.title, phase.souls_from, phase.souls_to, phase.sold);
        for x in build.items.iter().filter(|x| x.phase == i) {
            println!(
                "   {:<22} {:>5} paid {:>5} score {:.2} pop {:>4.1}% win {:>4.1}% ({:+.1}) engine {:>4.1}% jobs {:?} {}",
                x.name, x.cost, x.paid, x.score, x.popular_pct, x.win_pct, x.win_pp, x.engine_pct, x.jobs, if x.sold { "SOLD" } else { "" }
            );
        }
    }
    assert_eq!(build.phases.len(), 4);
    // An ally who scales late (Infernus here) makes the build a tempo build when left to the app.
    assert_eq!(build.focus, "tempo");
    // Each phase spends within its souls, and the end build fits the slots.
    for (i, phase) in build.phases.iter().enumerate() {
        let spent: u32 = build.items.iter().filter(|x| x.phase <= i).map(|x| x.paid).sum();
        assert!(spent <= phase.souls_to + 6_400, "{} spent {spent}", phase.title);
        assert!(build.items.iter().any(|x| x.phase == i), "nothing bought in {}", phase.title);
    }
    assert!(build.purchases.len() <= 12 + 4);
    // An item is on top of another exactly when that one lowers its price; a part used up by another item does not.
    for x in &build.items {
        assert_eq!(x.upgrades.is_some(), x.paid < x.cost, "{} on {:?}, {} of {}", x.name, x.upgrades, x.paid, x.cost);
    }
    // What the player bought in a match is judged in the phase of their net worth then.
    for j in &build.judged {
        println!("JUDGED {} phase {} pop {:.1}% jobs {:?} notes {:?} in master {}", j.name, j.phase, j.popular_pct, j.jobs, j.notes, j.in_master);
    }
    assert!(build.judged.iter().all(|j| j.phase == if j.net_worth < 6_000 { 0 } else { 1 }));
}

#[test]
fn an_item_whose_job_the_team_already_does_is_worth_less() {
    use engine::team::TeamEffects;
    let d = data();
    let id = |name: &str| d.heroes.iter().find(|h| h.name == name).unwrap().id;
    let capacitor = d.items.iter().find(|i| i.name == "Capacitor").unwrap();
    let alone = TeamEffects::of(&d, &[(id("Seven"), vec![])]);
    let with_slows = TeamEffects::of(&d, &[(id("Seven"), vec![]), (id("Wraith"), vec![]), (id("Bebop"), vec![])]);
    let (before, _) = alone.redundancy(capacitor);
    let (after, why) = with_slows.redundancy(capacitor);
    println!("Capacitor alone {before:.2}, with Wraith and Bebop {after:.2}: {why:?}");
    assert!(after < before, "{why:?}");
    assert!(why.unwrap().contains("Bebop"));
    // Healing reduction does not stack: one teammate buying it is enough to halve its worth.
    let healbane = d.items.iter().find(|i| i.name == "Healbane").unwrap();
    let covered = TeamEffects::of(&d, &[(id("Wraith"), vec!["upgrade_toxic_bullets".into()])]);
    let names: Vec<&str> = d.items.iter().filter(|i| i.name == "Toxic Bullets").map(|i| i.class_name.as_str()).collect();
    let covered = if names.contains(&"upgrade_toxic_bullets") { covered } else { TeamEffects::of(&d, &[(id("Wraith"), names.iter().map(|n| n.to_string()).collect())]) };
    assert!(covered.redundancy(healbane).0 <= 0.5);
    // An ability that does it for a few seconds of its cooldown (Flog: 3s of 10s) takes off little.
    let suppressor = d.items.iter().find(|i| i.name == "Suppressor").unwrap();
    let lash = TeamEffects::of(&d, &[(id("Lash"), vec![])]);
    let (f, why) = lash.redundancy(suppressor);
    println!("Suppressor with Lash: {f:.2} {why:?}");
    assert!(f > 0.85, "{why:?}");
}

#[test]
fn a_stun_is_worth_its_share_of_a_fight() {
    let d = data();
    let item = |name: &str| d.items.iter().find(|i| i.name == name).unwrap();
    // Crushing Fists: 0.75s, twice a 12s fight for a melee build, half as often landed otherwise.
    let (melee, casts) = master::stun_gain(item("Crushing Fists"), 0.75, "melee", false);
    assert_eq!(casts, 2.0);
    assert!((melee - 0.125 / 0.875).abs() < 1e-6, "{melee}");
    let (gun, _) = master::stun_gain(item("Crushing Fists"), 0.75, "gun", false);
    assert!((gun - melee / 2.0).abs() < 1e-6);
    // Lightning Scroll comes with the ultimate and Knockdown has a long cooldown: once a fight each.
    assert_eq!(master::stun_gain(item("Lightning Scroll"), 0.75, "spirit", false).1, 1.0);
    assert_eq!(master::stun_gain(item("Knockdown"), 0.5, "spirit", false).1, 1.0);
}

#[test]
fn counter_picks_are_in_the_build_and_no_component_follows_its_upgrade() {
    let d = data();
    let haze = popular::popular_build(&d, 13, hero_matches(13), &stats(include_str!("popular/items-haze.json"))).unwrap();
    let infernus = popular::popular_build(&d, 1, hero_matches(1), &stats(include_str!("popular/items-infernus.json"))).unwrap();
    let vs_infernus = popular::lifts(&d, &stats(include_str!("popular/items-all.json")), &stats(include_str!("popular/items-infernus.json")), &stats(include_str!("popular/items-vs-infernus.json")));
    let enemies = [Enemy { hero_id: 1, build: &infernus, lifts: &vs_infernus }];
    let core: Vec<String> = haze.core.iter().map(|c| c.item.clone()).collect();
    let phase_stats = stats(include_str!("popular/phases-haze.json"));
    let input = MasterInput {
        matchup: Matchup { my_hero: Some("hero_haze"), my_spirit: Some(false), my_gun_pct: None, my_core: &core, allies: &[], enemies: &enemies, lane: &[1], ranged: true },
        hero_id: 13,
        phase_stats: &phase_stats,
        hero_matches: hero_matches(13),
        own_build: &haze,
        focus: "auto",
        damage: "auto",
        scaling: &vec![],
        bought: &[],
    };
    let build = master::master_build(&d, &input).unwrap();
    let picks: Vec<&str> = build.counter.stages.iter().flat_map(|s| s.picks.iter().map(|p| p.advice.item.as_str())).collect();
    let counters: Vec<&str> = build.items.iter().filter(|x| x.counter).map(|x| x.item.as_str()).collect();
    assert!(!counters.is_empty(), "no counter pick made it into the build");
    assert!(counters.iter().all(|c| picks.contains(c)));
    // The lane's counter picks are bought in the lane.
    let lane = build.counter.stages.iter().find(|s| s.key == "lane").unwrap();
    for p in &lane.picks {
        assert!(build.items.iter().any(|x| x.item == p.advice.item && x.phase == 0 && x.counter), "{} not bought in the lane", p.advice.name);
    }
    for (i, x) in build.items.iter().enumerate() {
        let item = d.item(&x.item).unwrap();
        for later in &build.items[i + 1..] {
            assert!(!item.components.contains(&later.item), "{} bought after {}, which it goes into", later.name, x.name);
        }
    }
}

#[test]
fn a_master_build_without_teams_for_the_hero_guide() {
    let d = data();
    let haze = popular::popular_build(&d, 13, hero_matches(13), &stats(include_str!("popular/items-haze.json"))).unwrap();
    let core: Vec<String> = haze.core.iter().map(|c| c.item.clone()).collect();
    let phase_stats = stats(include_str!("popular/phases-haze.json"));
    let matchup = Matchup { my_hero: Some("hero_haze"), my_spirit: Some(false), my_gun_pct: None, my_core: &core, allies: &[], enemies: &[], lane: &[], ranged: true };
    let input = MasterInput {
        matchup,
        hero_id: 13,
        phase_stats: &phase_stats,
        hero_matches: hero_matches(13),
        own_build: &haze,
        focus: "auto",
        damage: "auto",
        scaling: &vec![],
        bought: &[],
    };
    let build = master::master_build(&d, &input).unwrap();
    assert_eq!(build.phases.len(), 4);
    for (i, phase) in build.phases.iter().enumerate() {
        assert!(build.items.iter().any(|x| x.phase == i), "nothing bought in {}", phase.title);
    }
    // Without teams the build leans on what top players buy at each point.
    let early: Vec<&str> = build.items.iter().filter(|x| x.phase == 0).map(|x| x.name.as_str()).collect();
    println!("{early:?}");
    assert!(build.items.iter().filter(|x| x.phase == 0).all(|x| x.popular_pct > 0.0));
}
