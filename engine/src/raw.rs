//! Converts deadlock-api `/v1/assets/heroes` and `/v1/assets/items` output into `GameData`.

use crate::data::*;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet};

/// "15m", "45", 9 style values: reads the leading number.
fn num(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => {
            let s = s.trim();
            let end = s
                .char_indices()
                .find(|(i, c)| !(c.is_ascii_digit() || *c == '.' || (*i == 0 && (*c == '-' || *c == '+'))))
                .map(|(i, _)| i)
                .unwrap_or(s.len());
            s[..end].parse().ok()
        }
        _ => None,
    }
}

fn text(v: &Value, key: &str) -> String {
    v.get(key).and_then(Value::as_str).unwrap_or_default().to_string()
}

fn f(v: &Value, key: &str) -> f64 {
    v.get(key).and_then(num).unwrap_or(0.0)
}

/// Game units per meter.
pub const UNITS_PER_METER: f64 = 39.37;

/// The mouse button a picture in the game's texts stands for, as players write it: the one shape of the mouse in full
/// color. None for its other pictures, which only go with the word behind them.
fn mouse_button(svg: &str) -> Option<&'static str> {
    let shape = svg.split("<path d=\"").skip(1).find(|p| p.contains("fill=\"black\"") && !p.contains("fill-opacity"))?;
    [("M59 ", "M1"), ("M69 ", "M2"), ("M63.6125 ", "M3")].iter().find(|(start, _)| shape.starts_with(start)).map(|(_, name)| *name)
}

/// Removes HTML tags and collapses whitespace. A tag leaves a space, but none before a mark that ends the words in it.
/// Parentheses that only stood around a picture go too, and a mouse button gets its name.
fn plain(html: &str) -> String {
    let mut parts = html.split("<svg");
    let mut html = parts.next().unwrap_or_default().to_string();
    for part in parts {
        let (svg, rest) = part.split_once("</svg>").unwrap_or((part, ""));
        html += &format!("<b>{}</b>{rest}", mouse_button(svg).unwrap_or_default());
    }
    let mut out = String::new();
    let mut depth = 0u32;
    let mut after_tag = false;
    for c in html.chars() {
        match c {
            '<' => depth += 1,
            '>' => {
                depth = depth.saturating_sub(1);
                after_tag = true;
            }
            _ if depth == 0 => {
                if after_tag && !c.is_whitespace() && !".,:;!?)".contains(c) {
                    out.push(' ');
                }
                after_tag = false;
                out.push(c);
            }
            _ => {}
        }
    }
    // No space before a colon, except the hard one French has there.
    let text = out.replace("&amp;", "&").replace("\n:", ":").replace(" :", ":");
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ") + " ";
    let marks = [("( ", "("), (" )", ")"), (" ()", ""), (" . ", ". "), (" , ", ", ")];
    marks.iter().fold(text, |text, (from, to)| text.replace(from, to)).trim_end().to_string()
}

/// The game's own words for what each tier of an ability adds: "+1 Charge · +1m Radius". Tiers that only raise
/// numbers have none.
fn upgrade_texts(item: &Value, tiers: usize) -> Vec<String> {
    (1..=tiers)
        .map(|n| {
            let html = item.get("description").and_then(|d| d.get(format!("t{n}_desc"))).and_then(Value::as_str).unwrap_or_default();
            let lines = html.split("<br>").map(|line| whole_numbers(plain(line).trim_end_matches(['.', '&', ' '])));
            lines.filter(|line| !line.is_empty()).collect::<Vec<_>>().join(" · ")
        })
        .collect()
}

/// "16.0" as "16".
fn whole_numbers(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let digit = |i: usize| chars.get(i).is_some_and(|c| c.is_ascii_digit());
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '.' && i > 0 && digit(i - 1) && chars.get(i + 1) == Some(&'0') && !digit(i + 2) {
            i += 2;
            continue;
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

/// Every piece of tooltip text of an item, each once.
fn description(item: &Value) -> String {
    let mut parts: Vec<String> = vec![];
    let mut add = |text: Option<&str>| {
        let text = plain(text.unwrap_or_default());
        if !text.is_empty() && !parts.contains(&text) {
            parts.push(text);
        }
    };
    if let Some(sections) = item.get("tooltip_sections").and_then(Value::as_array) {
        for attribute in sections.iter().filter_map(|s| s.get("section_attributes").and_then(Value::as_array)).flatten() {
            add(attribute.get("loc_string").and_then(Value::as_str));
        }
    }
    if let Some(texts) = item.get("description").and_then(Value::as_object) {
        for text in texts.values() {
            add(text.as_str());
        }
    }
    parts.join(" ")
}

fn first_text(v: &Value, keys: &[&str]) -> String {
    keys.iter()
        .map(|k| text(v, k))
        .find(|s| !s.is_empty())
        .unwrap_or_default()
}

fn prop(key: &str, p: &Value) -> (Prop, bool) {
    let value = p.get("value").and_then(num).unwrap_or(0.0);
    let disabled = p.get("disable_value").and_then(num) == Some(value);
    let scale = p.get("scale_function").and_then(|sf| {
        let coef = sf.get("stat_scale").and_then(num)?;
        Some(Scale {
            class: text(sf, "class_name"),
            stat: text(sf, "specific_stat_scale_type"),
            coef,
        })
    });
    // A size that grows with the ability range or ability radius stat, alone or among several.
    let grows = p
        .get("scale_function")
        .map(|sf| {
            let mut stats = vec![text(sf, "specific_stat_scale_type")];
            stats.extend(sf.get("scaling_stats").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(String::from));
            // The tech range and tech duration scale functions grow with their stat without naming it.
            let class = text(sf, "class_name");
            if stats.iter().any(|s| s == "ETechRadius") {
                "radius"
            } else if class.starts_with("scale_function_tech_range") || stats.iter().any(|s| s == "ETechRange") {
                "range"
            } else if class.starts_with("scale_function_tech_duration") || stats.iter().any(|s| s == "ETechDuration") {
                "duration"
            } else {
                ""
            }
        })
        .unwrap_or("")
        .to_string();
    let modifier = Some(text(p, "provided_property_type"))
        .filter(|m| !m.is_empty() && m != "MODIFIER_VALUE_INVALID")
        // Vampiric Burst's and Fury Trance's fire rate comes without the name of the stat it raises.
        .or_else(|| (key == "ActiveBonusFireRate").then(|| "MODIFIER_VALUE_FIRE_RATE".to_string()));
    (
        Prop {
            key: key.to_string(),
            label: text(p, "label").replace("&amp;", "&"),
            value,
            postfix: text(p, "postfix"),
            section: text(p, "tooltip_section"),
            modifier,
            scale,
            css: text(p, "css_class"),
            grows,
        },
        disabled,
    )
}

fn upgrades(item: &Value) -> Vec<Vec<PropUpgrade>> {
    let Some(list) = item.get("upgrades").and_then(Value::as_array) else {
        return vec![];
    };
    list.iter()
        .map(|u| {
            u.get("property_upgrades")
                .and_then(Value::as_array)
                .map(|ps| {
                    ps.iter()
                        .map(|p| PropUpgrade {
                            name: text(p, "name"),
                            bonus: f(p, "bonus"),
                            kind: text(p, "upgrade_type"),
                            stat_filter: Some(text(p, "scale_stat_filter")).filter(|s| !s.is_empty()),
                        })
                        .collect()
                })
                .unwrap_or_default()
        })
        .collect()
}

fn ability(item: &Value) -> Ability {
    let upgrades = upgrades(item);
    let referenced: HashSet<&str> = upgrades.iter().flatten().map(|u| u.name.as_str()).collect();
    let props = item
        .get("properties")
        .and_then(Value::as_object)
        .map(|m| {
            m.iter()
                .filter_map(|(k, p)| {
                    let (p, disabled) = prop(k, p);
                    let has_scale = p.scale.as_ref().is_some_and(|s| s.coef != 0.0);
                    let live = (p.value != 0.0 && !disabled) || has_scale || referenced.contains(k.as_str());
                    // Upgrades often target unlabelled properties such as a debuff's duration.
                    // Unlabelled properties stay too: summon counts, attack intervals and the like are
                    // never shown in game but decide how an ability plays out.
                    live.then_some(p)
                })
                .collect()
        })
        .unwrap_or_default();
    let upgrade_texts = upgrade_texts(item, upgrades.len());
    Ability {
        id: f(item, "id") as u64,
        class_name: text(item, "class_name"),
        name: text(item, "name"),
        icon: first_text(item, &["image_webp", "image"]),
        props,
        upgrades,
        description: plain(item.get("description").and_then(|d| d.get("desc")).and_then(Value::as_str).unwrap_or_default()),
        quip: plain(item.get("description").and_then(|d| d.get("quip")).and_then(Value::as_str).unwrap_or_default()),
        upgrade_texts,
    }
}

/// Items whose passive effect has no condition: it is simply always on. The game data files it
/// under the passive section like the conditional ones, so these are named here.
const ALWAYS_ON_ITEMS: [&str; 8] = [
    "Fleetfoot",
    "Superior Cooldown",
    "Transcendent Cooldown",
    "Healing Booster",
    "Enduring Speed",
    "Greater Expansion",
    "Debuff Reducer",
    "Mystic Conduit",
];

fn shop_item(item: &Value) -> Option<Item> {
    let shopable = item.get("shopable").and_then(Value::as_bool).unwrap_or(false);
    let disabled = item.get("disabled").and_then(Value::as_bool).unwrap_or(false);
    let cost = f(item, "cost") as u32;
    if text(item, "type") != "upgrade" || !shopable || disabled || cost == 0 {
        return None;
    }
    let always_on = ALWAYS_ON_ITEMS.contains(&text(item, "name").as_str());
    let props: Vec<Prop> = item
        .get("properties")
        .and_then(Value::as_object)
        .map(|m| {
            m.iter()
                .filter_map(|(k, p)| {
                    let (p, disabled) = prop(k, p);
                    let has_scale = p.scale.as_ref().is_some_and(|s| s.coef != 0.0);
                    let stat = p.modifier.is_some() && p.value != 0.0 && !disabled;
                    // Generic ability fields use negative values for "none" and only add noise.
                    let noise = (k.starts_with("Ability") && p.value < 0.0) || k == "ChannelMoveSpeed";
                    let in_section = !p.section.is_empty() && (p.value != 0.0 || has_scale);
                    let shown = !p.label.is_empty() && !noise && (in_section || (p.value != 0.0 && !disabled));
                    (stat || shown).then_some(p)
                })
                .map(|mut p| {
                    if always_on && p.modifier.is_some() && p.value > 0.0 && p.section != "active" {
                        p.section = "innate".into();
                    }
                    p
                })
                .collect()
        })
        .unwrap_or_default();
    let components = item
        .get("component_items")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(|c| c.as_str().map(String::from)).collect())
        .unwrap_or_default();
    Some(Item {
        id: f(item, "id") as u64,
        class_name: text(item, "class_name"),
        name: text(item, "name"),
        icon: first_text(item, &["shop_image_webp", "shop_image", "image_webp", "image"]),
        glyph: first_text(item, &["image_webp", "image"]),
        category: text(item, "item_slot_type"),
        tier: f(item, "item_tier") as u32,
        cost,
        active: item.get("is_active_item").and_then(Value::as_bool).unwrap_or(false),
        components,
        props,
        imbue: text(item, "imbue"),
        description: description(item),
    })
}

fn weapon(item: Option<&&Value>) -> Weapon {
    let Some(item) = item else { return Weapon::default() };
    let wi = item.get("weapon_info").cloned().unwrap_or(Value::Null);
    let sps = f(&wi, "shots_per_second");
    let sps_reload = f(&wi, "shots_per_second_with_reload");
    let clip = f(&wi, "clip_size");
    let reload_time = if sps > 0.0 && sps_reload > 0.0 && clip > 0.0 {
        clip / sps_reload - clip / sps
    } else {
        f(&wi, "reload_duration")
    };
    let cycle = if wi.get("spins_up").and_then(Value::as_bool).unwrap_or(false) {
        f(&wi, "max_spin_cycle_time")
    } else {
        f(&wi, "cycle_time")
    };
    let buildup_rps = if f(&wi, "burst_shot_count") <= 1.0 && cycle > 0.0 { 1.0 / cycle } else { sps };
    Weapon {
        name: text(item, "name"),
        bullet_damage: f(&wi, "bullet_damage"),
        pellets: f(&wi, "bullets").max(1.0),
        shots_per_second: sps,
        buildup_rps,
        clip_size: clip,
        reload_time,
        crit_multiplier: f(&wi, "crit_bonus_start"),
        bullet_speed: f(&wi, "bullet_speed") / UNITS_PER_METER,
        falloff_start: f(&wi, "damage_falloff_start_range") / UNITS_PER_METER,
        falloff_end: f(&wi, "damage_falloff_end_range") / UNITS_PER_METER,
        shoot_move_speed: f(&wi, "shoot_move_speed_percent"),
        zoom_move_speed: f(&wi, "zoom_move_speed_percent"),
    }
}

fn invest_tiers(v: Option<&Value>) -> Vec<InvestTier> {
    v.and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .map(|t| InvestTier {
                    threshold: f(t, "gold_threshold") as u32,
                    bonus: f(t, "bonus"),
                })
                .collect()
        })
        .unwrap_or_default()
}

fn hero(h: &Value, by_class: &HashMap<&str, &Value>) -> Option<Hero> {
    let selectable = h.get("player_selectable").and_then(Value::as_bool).unwrap_or(false);
    let disabled = h.get("disabled").and_then(Value::as_bool).unwrap_or(false);
    if !selectable || disabled {
        return None;
    }
    let base: BTreeMap<String, f64> = h
        .get("starting_stats")
        .and_then(Value::as_object)
        .map(|m| {
            m.iter()
                .filter_map(|(k, v)| Some((k.clone(), v.get("value").and_then(num)?)))
                .collect()
        })
        .unwrap_or_default();
    let level_up = h
        .get("standard_level_up_upgrades")
        .and_then(Value::as_object)
        .map(|m| m.iter().filter_map(|(k, v)| Some((k.clone(), num(v)?))).collect())
        .unwrap_or_default();
    let mut levels: Vec<Level> = h
        .get("level_info")
        .and_then(Value::as_object)
        .map(|m| {
            m.iter()
                .filter_map(|(k, v)| {
                    let count = |name: &str| {
                        v.get("bonus_currencies")
                            .and_then(Value::as_array)
                            .map(|a| a.iter().filter(|c| c.as_str() == Some(name)).count() as u32)
                            .unwrap_or(0)
                    };
                    Some(Level {
                        level: k.parse().ok()?,
                        required_souls: f(v, "required_gold") as u32,
                        ability_points: count("EAbilityPoints"),
                        ability_unlocks: count("EAbilityUnlocks"),
                        boon: v.get("use_standard_upgrade").and_then(Value::as_bool).unwrap_or(false),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    levels.sort_by_key(|l| l.level);

    let slots = h.get("items").cloned().unwrap_or(Value::Null);
    let abilities = ["signature1", "signature2", "signature3", "signature4"]
        .iter()
        .filter_map(|s| by_class.get(slots.get(*s)?.as_str()?))
        .map(|a| ability(a))
        .collect();
    let cb = h.get("cost_bonuses");
    let images = h.get("images").cloned().unwrap_or(Value::Null);
    Some(Hero {
        id: f(h, "id") as u64,
        class_name: text(h, "class_name"),
        name: text(h, "name"),
        icon: first_text(&images, &["icon_image_small_webp", "icon_image_small"]),
        card: first_text(&images, &["icon_hero_card_webp", "icon_hero_card"]),
        background: first_text(&images, &["background_image_webp", "background_image"]),
        hero_type: text(h, "hero_type"),
        base,
        level_up,
        spirit_scaling: h
            .get("scaling_stats")
            .and_then(Value::as_object)
            .map(|m| {
                m.iter()
                    .filter(|(_, v)| text(v, "scaling_stat") == "ETechPower")
                    .map(|(k, v)| (k.clone(), f(v, "scale")))
                    .filter(|(_, scale)| *scale != 0.0)
                    .collect()
            })
            .unwrap_or_default(),
        levels,
        invest: Invest {
            weapon: invest_tiers(cb.and_then(|c| c.get("weapon"))),
            vitality: invest_tiers(cb.and_then(|c| c.get("vitality"))),
            spirit: invest_tiers(cb.and_then(|c| c.get("spirit"))),
        },
        weapon: weapon(slots.get("weapon_primary").and_then(Value::as_str).and_then(|c| by_class.get(c))),
        abilities,
    })
}

pub fn normalize(
    heroes_json: &str,
    items_json: &str,
    client_version: Option<u64>,
    fetched_at: u64,
) -> Result<GameData, String> {
    let heroes: Vec<Value> = serde_json::from_str(heroes_json).map_err(|e| format!("failed to parse hero data: {e}"))?;
    let items: Vec<Value> = serde_json::from_str(items_json).map_err(|e| format!("failed to parse item data: {e}"))?;
    let by_class: HashMap<&str, &Value> = items
        .iter()
        .filter_map(|i| Some((i.get("class_name")?.as_str()?, i)))
        .collect();

    let mut out_heroes: Vec<Hero> = heroes.iter().filter_map(|h| hero(h, &by_class)).collect();
    out_heroes.sort_by(|a, b| a.name.cmp(&b.name));
    let (mut seasonal, mut out_items): (Vec<Item>, Vec<Item>) = items.iter().filter_map(shop_item).partition(|i| i.name.is_empty() || i.name == i.class_name);
    out_items.sort_by(|a, b| (a.tier, &a.name).cmp(&(b.tier, &b.name)));
    for item in &mut seasonal {
        item.name = readable(&item.class_name);
    }
    seasonal.sort_by(|a, b| (a.tier, &a.name).cmp(&(b.tier, &b.name)));

    let listed: HashSet<&str> = out_heroes.iter().flat_map(|h| h.abilities.iter().map(|a| a.class_name.as_str())).collect();
    let other_names = items
        .iter()
        .filter(|i| text(i, "type") == "ability")
        .map(|i| (text(i, "class_name"), text(i, "name")))
        // Every hero's melee has the same name, and the bosses' attacks are no player's damage.
        .filter(|(class, name)| !name.is_empty() && name != class && name != "Melee" && !class.contains("boss_") && !listed.contains(class.as_str()))
        .collect();

    if out_heroes.is_empty() || out_items.is_empty() {
        return Err("data came back empty (the API format may have changed)".into());
    }
    Ok(GameData {
        client_version,
        fetched_at,
        heroes: out_heroes,
        items: out_items,
        seasonal,
        other_names,
    })
}

/// A name from a class name the game left untranslated: `upgrade_ugly_sweater` reads `Ugly Sweater`.
fn readable(class_name: &str) -> String {
    class_name
        .trim_start_matches("upgrade_")
        .split('_')
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut c = w.chars();
            c.next().map(|f| f.to_uppercase().chain(c).collect::<String>()).unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The game's picture of a mouse: its body and buttons faded, and the button that is meant in full color.
    fn mouse(button: &str) -> String {
        let faded: String = ["M106 74.5", "M58 22.9204", "M69 12.9755", "M59 12.5478"].iter().map(|d| format!("<path d=\"{d}\" fill=\"black\" fill-opacity=\"0.6\"/>\n")).collect();
        format!("<svg width=\"128\" height=\"128\" fill=\"none\">\n{faded}<path d=\"{button}\" fill=\"black\"/>\n</svg>")
    }

    #[test]
    fn a_picture_of_a_mouse_button_becomes_its_name() {
        let text = format!("Damages nearby enemies. <br>After casting, press {}\nor Ability 3 to erupt the wall early.", mouse("M59 12.5478C44"));
        assert_eq!(plain(&text), "Damages nearby enemies. After casting, press M1 or Ability 3 to erupt the wall early.");
        assert_eq!(plain(&format!("Hold {} to slow time.", mouse("M69 12.9755C84"))), "Hold M2 to slow time.");
        assert_eq!(plain(&format!("<span class=\"highlight\">{}\n</span>: Bring nearby allies with you.", mouse("M63.6125 17.2C60"))), "M3: Bring nearby allies with you.");
        // Its other pictures only go with the word behind them.
        assert_eq!(plain("Deals ( <svg><path d=\"M59 1\" fill=\"#C8B4FF\"/></svg> ) <b>Spirit Damage</b> ."), "Deals Spirit Damage.");
    }
}
