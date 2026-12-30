//! Reads a player's last matches together, as the My game screen does, from files downloaded beforehand:
//! `cargo run -p engine --example recent_check -- <dir> <account id> [<out dir>]`; with an out dir, the screen's
//! answers are written there as JSON (`recent_review.json`, `hero_fits.json`, `growth.json`, `session_report.json`)
//! with the ones that come from the same matches elsewhere (`hero_note.json`, `lesson_habits.json`).
//!
//! The folder holds `hist.json` (the match history), `m/<match id>.json` (match metadata), `top-*.raw` (raw
//! metadata of top-rank matches), `stats-<hero id>.json` (item statistics by minute), `herostats.json` (the
//! player's hero statistics) and `avg.json` (hero statistics at the player's ranks).

use engine::{data::GameData, popular::ItemStat, progress, recent, review, tiers};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (dir, id): (&str, u64) = (&args[1], args[2].parse().unwrap());
    let data: GameData = serde_json::from_str(include_str!("../../src-tauri/data/snapshot.json")).unwrap();
    let read = |name: &str| std::fs::read_to_string(format!("{dir}/{name}"));
    let history = read("hist.json").unwrap();
    let reads: Vec<recent::Read> = recent::pick(&history, 10, None)
        .unwrap()
        .iter()
        .filter_map(|m| recent::read(&data, &read(&format!("m/{m}.json")).ok()?, id))
        .collect();
    let mut top_all = vec![];
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        if e.file_name().to_string_lossy().starts_with("top-") {
            let json = engine::cached_meta::metadata_json(&std::fs::read(e.path()).unwrap()).unwrap();
            top_all.extend(review::minutes_of(&json).unwrap().into_iter().map(|m| m.1));
        }
    }
    let (minutes, _) = recent::average_minutes(&top_all.iter().collect::<Vec<_>>());
    let top = recent::TopMinutes { minutes, players: top_all.len() as u32, matches: 3 };
    let stats: Vec<(u64, Vec<ItemStat>)> = recent::timed_heroes(&reads)
        .into_iter()
        .filter_map(|h| Some((h, serde_json::from_str(&read(&format!("stats-{h}.json")).ok()?).ok()?)))
        .collect();
    let r = recent::report(&data, &reads, 0, Some(&top), &stats);
    println!("{} matches, {} rows", r.matches, r.rows.len());
    for l in &r.lessons {
        println!("lesson {:<40} {}/{} {:.1} pts (older {}, newer {})", l.title, l.count, l.of, l.points, l.older, l.newer);
    }
    println!("timeline: {} minutes, top {} players over {} minutes", r.timeline.mine.len(), r.timeline.top_players, r.timeline.top.len());
    for (i, (m, n)) in r.timeline.mine.iter().zip(&r.timeline.mine_matches).enumerate().step_by(5) {
        let t = r.timeline.top.get(i).copied().unwrap_or_default();
        let pct = |v: [f64; 7]| v.iter().map(|x| format!("{:>3.0}", x * 100.0)).collect::<Vec<_>>().join(" ");
        println!("  min {i:>2} ({n} m) mine {} | top {}", pct(*m), pct(t));
    }
    for n in &r.timeline.notes {
        println!("  note phase {} {}: mine {:.0}% top {:.0}%", n.phase, review::KINDS[n.kind], n.mine, n.top);
    }
    let d = &r.deaths;
    println!("deaths {} over {} matches: by phase {:?}, half {:?}, side {:?}, in fights {}, caught {}", d.deaths.len(), d.matches, d.by_phase, d.by_half, d.by_side, d.in_fight, d.caught);
    for h in &r.timing {
        println!("timing {} ({} matches) big late {:?}", h.hero_name, h.matches, h.big_late_min.map(|v| (v * 10.0).round() / 10.0));
        for i in &h.items {
            println!("  {:<22} x{} mine {:>2}:{:02} top {:>2}:{:02} {:+.1} min {}", i.name, i.times, i.mine_s / 60, i.mine_s % 60, i.top_s / 60, i.top_s % 60, i.late_min, i.tone);
        }
        for m in &h.missing {
            println!("  missing {:<20} in {} matches (top by {}:{:02})", m.name, m.missed, m.median_s / 60, m.median_s % 60);
        }
    }
    let g = progress::growth(&data, &history, 1_798_000_000).unwrap();
    for h in g.heroes.iter().take(4) {
        let t: Vec<String> = h.trend.iter().map(|t| format!("{} {:.1}->{:.1}{}{}", t.stat, t.before, t.after, if t.better { " +" } else { " -" }, if t.clear { "!" } else { "" })).collect();
        println!("growth {} ({}): {}", h.name, h.points.len(), t.join(", "));
    }
    let mine: Vec<tiers::MyHeroRow> = serde_json::from_str(&read("herostats.json").unwrap()).unwrap();
    let average: Vec<tiers::HeroRow> = serde_json::from_str(&read("avg.json").unwrap()).unwrap();
    let mastery = tiers::mastery(&data, &mine, &average);
    let f = progress::fits(&data, &mastery, &average);
    for x in f.best.iter().chain(&f.weak) {
        let why: Vec<String> = x.reasons.iter().map(|r| format!("{} {:+.2}{}", r.stat, r.value, if r.good { "" } else { " (bad)" })).collect();
        println!("fit {:<12} {:>3} m win {:.0} vs {:.0} score {:+.1}: {}", x.name, x.matches, x.win_rate, x.average_win_rate, x.score, why.join(", "));
    }
    for t in &f.try_next {
        println!("try {:<12} win {:.1} gun {:.0} like {}", t.name, t.win_rate, t.gun_pct, t.like);
    }
    if let Some(out) = args.get(3) {
        let write = |name: &str, value: serde_json::Value| std::fs::write(format!("{out}/{name}.json"), value.to_string()).unwrap();
        let mut review = serde_json::to_value(&r).unwrap();
        review["played"] = serde_json::to_value(recent::played(&data, &history).unwrap()).unwrap();
        review["badge"] = 84.into();
        review["against"] = serde_json::Value::Null;
        write("recent_review", review);
        // The hero with the most matches among those read, as if one on it was starting.
        let hero = stats.iter().max_by_key(|s| reads.iter().filter(|r| r.hero_id == s.0).count()).unwrap();
        let on_hero: Vec<recent::Read> = reads.iter().filter(|r| r.hero_id == hero.0).cloned().collect();
        write("hero_note", serde_json::to_value(recent::hero_note(&data, &on_hero, hero.1.clone())).unwrap());
        let habits: Vec<(&str, u32)> = r.lessons.iter().map(|l| (l.title.as_str(), l.count)).collect();
        write("lesson_habits", serde_json::json!({ "of": r.matches, "lessons": habits }));
        write(
            "hero_fits",
            serde_json::json!({ "badge": 0, "min_badge": 81, "max_badge": 86, "fits": f, "heroes": mastery }),
        );
        write("growth", serde_json::to_value(&g).unwrap());
        write("session_report", serde_json::to_value(engine::sessions::sessions(&history, 10_800, 1_798_000_000).unwrap()).unwrap());
    }
}
