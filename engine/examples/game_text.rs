//! The game's own texts in another language, read from its assets in English and in that language. Written into the
//! language's folder of the app (src/locales/<language>):
//!  - `game.json`: item and ability descriptions and the labels of their values, by their English text;
//!  - `names.json`: the names of heroes, items, abilities and ranks, as [class name, English name, name in the language].
//!
//! Texts the game leaves in English are taken from a close language, if one is given: Latin American Spanish for
//! Spanish. Any that are still left keep the translation they have in the file, which was written by hand. Names stay in
//! English then, since that's how the player sees them in the game.
//! `cargo run -p engine --example game_text -- <english assets> <the language's assets> <folder> [a close one's assets]`
//! with heroes.json, items.json and ranks.json in each assets folder (the close one's needs no ranks).

use std::collections::{BTreeMap, HashMap, HashSet};

use engine::{data::GameData, raw};

fn load(dir: &str) -> GameData {
    let read = |f: &str| std::fs::read_to_string(format!("{dir}/{f}")).unwrap_or_else(|e| panic!("{dir}/{f}: {e}"));
    raw::normalize(&read("heroes.json"), &read("items.json"), None, 0).unwrap()
}

/// What stands wrong in the game's texts in a language, mostly words it leaves in English in the middle of them.
const FIXES: [(&str, &[(&str, &str)]); 7] = [
    (
        "de",
        &[
            ("bonus move speed", "Bonusbewegungstempo"),
            ("bonus sprint speed", "Bonussprinttempo"),
            ("slow resistance", "Verlangsamungsresistenz"),
            ("_icon:' slow ", ""),
            // The one long name without a place to break it.
            ("Heilungsverstärker", "Heilungs\u{ad}verstärker"),
        ],
    ),
    (
        "es",
        &[
            ("bonus move speed adicionales", "velocidad de movimiento adicionales"),
            ("bonus move speed", "velocidad de movimiento adicional"),
            ("bonus sprint speed", "velocidad de esprint adicional"),
            ("slow resistance", "resistencia a la ralentización"),
        ],
    ),
    ("fr", &[("bonus move speed", "vitesse de déplacement bonus"), ("bonus sprint speed", "vitesse de course bonus"), ("slow resistance", "résistance aux ralentissements")]),
    ("pt", &[("bonus move speed", "velocidade de movimento adicional"), ("bonus sprint speed", "velocidade de corrida adicional"), ("slow resistance", "resistência a desacelerações")]),
    (
        "tr",
        &[
            ("bonus move speed", "bonus hareket hızı"),
            ("bonus sprint speed", "bonus koşu hızı"),
            ("slow resistance", "yavaşlatma direnci"),
            ("siniz. bonus", "siniz. Bonus"),
            ("ır. bonus", "ır. Bonus"),
            ("cek. yakın", "cek. Yakın"),
            ("Hamle(", "Hamle ("),
        ],
    ),
    ("ru", &[("bonus move speed", "бонус к скорости передвижения"), ("bonus sprint speed", "бонус к скорости бега"), ("slow resistance", "сопротивляемость замедлению")]),
    ("zh", &[("bonus move speed", "额外移动速度"), ("bonus sprint speed", "额外疾跑速度"), ("slow resistance", "减速抗性")]),
];

/// A text without the invisible joiners the game sets around its slashes, and with plain spaces between words it ties
/// together (Spanish names), so that it can be searched and go on in the next line.
fn plain(text: &str) -> String {
    let chars: Vec<char> = text.trim().chars().filter(|c| *c != '\u{2060}').collect();
    let letter = |i: usize| chars.get(i).is_some_and(|c| c.is_alphabetic());
    chars.iter().enumerate().map(|(i, c)| if *c == '\u{a0}' && i > 0 && letter(i - 1) && letter(i + 1) { ' ' } else { *c }).collect()
}

/// The text with what FIXES has for the language.
fn fixed(text: &str, lang: &str) -> String {
    let fixes = FIXES.iter().find(|(l, _)| *l == lang).map_or(&[][..], |(_, fixes)| fixes);
    fixes.iter().fold(plain(text), |text, (from, to)| text.replace(from, to))
}

/// A text of the game as the language writes it: with its FIXES, without the spaces the markup leaves where there are
/// none (between two Chinese characters and after a Chinese mark, after an article cut short as in "l' Assistante",
/// before a mark except in French), and without the word that led on to the next line.
fn tidy(text: &str, lang: &str) -> String {
    let mut text = fixed(text, lang);
    if lang == "fr" {
        text = text.replace(": ", " : ").replace("  : ", " : ");
    } else {
        text = [":", "!", "?"].iter().fold(text, |text, mark| text.replace(&format!(" {mark}"), mark));
    }
    // What a colon leads to stands on the next line in some languages.
    text = text.replace(": · ", ": ").replace("： · ", "：");
    for word in [" y", " e", " et", " und", " и", " ve", " &", ","] {
        text = text.strip_suffix(word).map(str::to_string).unwrap_or(text);
    }
    let chars: Vec<char> = text.chars().collect();
    let mark = |i: usize| chars.get(i).is_some_and(|c| matches!(c, '\u{3000}'..='\u{303f}' | '\u{ff00}'..='\u{ffef}'));
    let wide = |i: usize| mark(i) || chars.get(i).is_some_and(|c| matches!(c, '\u{4e00}'..='\u{9fff}'));
    let cut = |i: usize| {
        let start = chars[..i].iter().rposition(|c| !c.is_alphabetic() && !"'’".contains(*c)).map_or(0, |at| at + 1);
        let word: String = chars[start..i].iter().collect::<String>().replace('’', "'").to_lowercase();
        word.ends_with("qu'") || ["l'", "d'", "n'", "s'", "j'", "m'", "t'", "c'"].contains(&word.as_str())
    };
    let stays = |&(i, c): &(usize, &char)| *c != ' ' || i == 0 || !(mark(i - 1) || wide(i - 1) && wide(i + 1) || cut(i));
    chars.iter().enumerate().filter(stays).map(|(_, c)| c).collect()
}

/// The text with a capital in front.
fn capital(text: &str, lang: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some('i') if lang == "tr" => format!("İ{}", chars.as_str()),
        Some(c) => c.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// A value's label as it stands on its own. The game writes some of them to follow the number: "5 s de duración".
fn label(text: &str, lang: &str) -> String {
    capital(text.trim().strip_prefix("de ").unwrap_or(text.trim()), lang)
}

/// The language's text for each English one, none where the game leaves it in English. Of several, the one that comes
/// up most.
fn texts(en: &GameData, other: &GameData, lang: &str) -> BTreeMap<String, Option<String>> {
    let names: HashSet<&str> = en
        .heroes
        .iter()
        .flat_map(|h| std::iter::once(h.name.as_str()).chain(h.abilities.iter().map(|a| a.name.as_str())))
        .chain(en.items.iter().map(|i| i.name.as_str()))
        .collect();
    let mut seen: HashMap<String, HashMap<String, u32>> = HashMap::new();
    let mut pair = |a: &str, b: &str| {
        let (a, b) = (a.trim(), tidy(b, lang));
        let b = if a.starts_with(char::is_uppercase) { capital(&b, lang) } else { b };
        if a.is_empty() || names.contains(a) || !a.chars().any(|c| c.is_ascii_alphabetic()) {
            return;
        }
        let counts = seen.entry(a.to_string()).or_default();
        // A number that isn't filled in stands as "{s:…}".
        if !b.is_empty() && a != b && !b.contains("{s:") {
            *counts.entry(b).or_default() += 1;
        }
    };
    let props = |a: &[engine::data::Prop], b: &[engine::data::Prop], pair: &mut dyn FnMut(&str, &str)| {
        for p in a {
            if let Some(q) = b.iter().find(|q| q.key == p.key) {
                pair(&p.label, &label(&q.label, lang));
            }
        }
    };
    for item in &en.items {
        let Some(own) = other.items.iter().find(|i| i.class_name == item.class_name) else { continue };
        pair(&item.description, &own.description);
        props(&item.props, &own.props, &mut pair);
    }
    for hero in &en.heroes {
        let Some(own) = other.heroes.iter().find(|h| h.class_name == hero.class_name) else { continue };
        for a in &hero.abilities {
            let Some(b) = own.abilities.iter().find(|b| b.class_name == a.class_name) else { continue };
            pair(&a.description, &b.description);
            pair(&a.quip, &b.quip);
            for (x, y) in a.upgrade_texts.iter().zip(&b.upgrade_texts) {
                pair(x, y);
                // Its lines too: a patch often changes one of them.
                if x.matches(" · ").count() == y.matches(" · ").count() {
                    x.split(" · ").zip(y.split(" · ")).for_each(|(x, y)| pair(x, y));
                }
            }
            props(&a.props, &b.props, &mut pair);
        }
    }
    seen.into_iter()
        .map(|(en, counts)| {
            let best = counts.into_iter().max_by(|a, b| a.1.cmp(&b.1).then(b.0.cmp(&a.0)));
            (en, best.map(|(text, _)| text))
        })
        .collect()
}

/// The names in the language: [class name, English name, name].
fn names(en: &GameData, other: &GameData, lang: &str) -> Vec<[String; 3]> {
    let mut rows = vec![];
    let mut row = |class: &str, name: &str, own: &str| {
        if !own.trim().is_empty() {
            rows.push([class.to_string(), name.to_string(), fixed(own, lang)]);
        }
    };
    for item in &en.items {
        if let Some(own) = other.items.iter().find(|i| i.class_name == item.class_name) {
            row(&item.class_name, &item.name, &own.name);
        }
    }
    for hero in &en.heroes {
        let Some(own) = other.heroes.iter().find(|h| h.class_name == hero.class_name) else { continue };
        row(&hero.class_name, &hero.name, &own.name);
        for a in &hero.abilities {
            if let Some(b) = own.abilities.iter().find(|b| b.class_name == a.class_name) {
                row(&a.class_name, &a.name, &b.name);
            }
        }
    }
    for (class, name) in &en.other_names {
        if let Some(own) = other.other_names.get(class) {
            row(class, name, own);
        }
    }
    rows
}

/// The ranks' names, in the same form. Turkish keeps the English ones, as its texts call them.
fn ranks(english: &str, language: &str, lang: &str) -> Vec<[String; 3]> {
    if lang == "tr" {
        return vec![];
    }
    let read = |dir: &str| -> Vec<(u64, String)> {
        let path = format!("{dir}/ranks.json");
        let json = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
        let rows: Vec<serde_json::Value> = serde_json::from_str(&json).unwrap();
        rows.iter().map(|r| (r["tier"].as_u64().unwrap(), r["name"].as_str().unwrap().to_string())).collect()
    };
    let own: HashMap<u64, String> = read(language).into_iter().collect();
    // Spanish writes both of a name's endings: "Eterno/a".
    let one = |name: &str| plain(name).split('/').next().unwrap_or_default().to_string();
    read(english).into_iter().filter(|(tier, _)| *tier > 0).filter_map(|(tier, name)| Some([format!("rank{tier}"), name, one(own.get(&tier)?)])).collect()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [english, language, folder, close @ ..] = args.as_slice() else {
        panic!("game_text <english assets> <the language's assets> <folder> [a close one's assets]");
    };
    let (en, other) = (load(english), load(language));
    let lang = std::path::Path::new(folder).file_name().and_then(|name| name.to_str()).unwrap_or_default();
    let mut game = texts(&en, &other, lang);
    let count = |game: &BTreeMap<String, Option<String>>| game.values().flatten().count();
    let own = count(&game);
    if let Some(close) = close.first() {
        for (english, text) in texts(&en, &load(close), lang) {
            let ours = game.entry(english).or_default();
            *ours = ours.take().or(text);
        }
    }
    let with_close = count(&game);
    let was: BTreeMap<String, String> = std::fs::read_to_string(format!("{folder}/game.json")).map_or_else(|_| BTreeMap::new(), |was| serde_json::from_str(&was).unwrap());
    for (english, ours) in &mut game {
        *ours = ours.take().or_else(|| was.get(english).cloned());
    }
    let written = count(&game) - with_close;
    let left: Vec<String> = game.iter().filter(|(_, text)| text.is_none()).map(|(english, _)| english.clone()).collect();
    game.retain(|_, text| text.is_some());
    let names = [names(&en, &other, lang), ranks(english, language, lang)].concat();
    let write = |name: &str, json: String| std::fs::write(format!("{folder}/{name}"), json + "\n").unwrap();
    write("game.json", serde_json::to_string_pretty(&game).unwrap());
    write("names.json", serde_json::to_string_pretty(&names).unwrap());
    println!("{folder}: {} texts, {} of them from the close language and {written} written by hand; {} names", game.len(), with_close - own, names.len());
    println!("In English: {left:?}");
}
