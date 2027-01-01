//! Builds: what they do, what to buy next, and the ones saved.

use std::collections::BTreeMap;

use engine::build::BuildInput;
use engine::{calc, combo, suggest};

use crate::service::{rank_name, Analytics, ASCENDANT};
use crate::Backend;

pub fn compute(b: &Backend, build: BuildInput) -> Result<calc::Sheet, String> {
    calc::compute(&b.data(), &build)
}

pub fn rank_next(b: &Backend, build: BuildInput, metric: String, conditional: bool) -> Result<Vec<calc::Ranked>, String> {
    calc::rank_next(&b.data(), &build, &metric, conditional)
}

/// Buys, upgrades and one-for-one swaps for the build, measured for a playstyle: a fight for every item with every
/// owned item sold in turn.
pub fn advise_build(b: &Backend, build: BuildInput, style: String) -> Result<engine::advisor::Advice, String> {
    engine::advisor::advise(&b.data(), &build, &style)
}

/// The matches read for the souls at the end of each stage.
const STAGE_MATCHES: usize = 30;

/// Puts builds together for the hero from the calculator's own numbers. The souls at the end of each stage come from
/// the newest matches looked at in the app, when there are any.
pub fn suggest_builds(b: &Backend, build: BuildInput, styles: Vec<String>) -> Result<suggest::Suggestions, String> {
    let host = b.host();
    let mut kept: Vec<u64> = host.list("matches").iter().filter_map(|name| name.strip_suffix(".json")?.parse().ok()).collect();
    kept.sort_by_key(|id| std::cmp::Reverse(*id));
    kept.truncate(STAGE_MATCHES);
    let matches: Vec<String> = kept.into_iter().filter_map(|id| host.match_json(id).ok()).collect();
    host.ready()?;
    suggest::suggest(&b.data(), &build, &styles, suggest::stage_souls(&matches))
}

pub fn simulate_combo(b: &Backend, build: BuildInput, combo: combo::ComboInput) -> Result<combo::ComboResult, String> {
    combo::simulate(&b.data(), &build, &combo)
}

/// The combo against every hero as it usually is at minutes 10, 20 and 30.
pub fn combo_kills(b: &Backend, build: BuildInput, combo: combo::ComboInput, closers: bool) -> Result<engine::kills::KillChart, String> {
    engine::kills::chart(&b.data(), &build, &combo, closers)
}

/// Every hero with its usual build going all in on this build at minutes 10, 20 and 30.
pub fn build_threats(b: &Backend, build: BuildInput, savers: bool) -> Result<engine::threats::Threats, String> {
    engine::threats::chart(&b.data(), &build, savers)
}

/// The build's strength at each point of a master build, for the power curve.
pub fn power_curve(b: &Backend, builds: Vec<BuildInput>) -> Result<Vec<Option<suggest::PowerPoint>>, String> {
    let data = b.data();
    Ok(builds.iter().map(|build| suggest::power(&data, build)).collect())
}

/// How fast the build clears each jungle camp at a minute of the match.
pub fn farm_report(b: &Backend, build: BuildInput, minute: f64) -> Result<engine::farm::FarmReport, String> {
    engine::farm::farm(&b.data(), &build, minute)
}

pub fn rift_comeback(_: &Backend, minute: f64, own_souls: f64, enemy_souls: f64) -> Result<engine::misc::RiftComeback, String> {
    Ok(engine::misc::rift_comeback(minute, own_souls, enemy_souls))
}

#[derive(serde::Serialize)]
pub struct OrderReport {
    order: engine::order::AbilityOrder,
    /// What top players of the hero go with, when the statistics service can be reached.
    popular: Vec<engine::order::PopularOrder>,
    rank: String,
}

/// The order to spend ability points in for the build, and the orders top players go with.
pub fn ability_order(b: &Backend, build: BuildInput) -> Result<OrderReport, String> {
    let data = b.data();
    let order = engine::order::ability_order(&data, &build)?;
    let hero_id = data.hero(&build.hero).map(|h| h.id).ok_or("Unknown hero")?;
    let popular = Analytics::new(b.host(), &data)
        .read("ability-order-stats", &format!("hero_id={hero_id}"), ASCENDANT)
        .ok()
        .and_then(|json| engine::order::popular_orders(&data, hero_id, &json).ok())
        .unwrap_or_default();
    Ok(OrderReport { order, popular, rank: rank_name((ASCENDANT, None)) })
}

const BUILDS: &str = "builds";

fn build_path(name: &str) -> Result<String, String> {
    let clean: String = name.trim().chars().filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_')).collect();
    if clean.is_empty() {
        return Err("Type a valid build name".into());
    }
    Ok(format!("{BUILDS}/{clean}.json"))
}

/// The names of the JSON files in a folder.
fn names(b: &Backend, folder: &str) -> Vec<String> {
    let mut names: Vec<String> = b.host().list(folder).iter().filter_map(|name| name.strip_suffix(".json").map(String::from)).collect();
    names.sort();
    names
}

pub fn save_build(b: &Backend, name: String, build: BuildInput) -> Result<(), String> {
    b.host().write(&build_path(&name)?, &serde_json::to_string_pretty(&build).map_err(|e| e.to_string())?)
}

pub fn list_builds(b: &Backend) -> Result<Vec<String>, String> {
    Ok(names(b, BUILDS))
}

pub fn load_build(b: &Backend, name: String) -> Result<BuildInput, String> {
    let json = b.host().read(&build_path(&name)?).ok_or("This build is no longer there")?;
    serde_json::from_str(&json).map_err(|e| e.to_string())
}

pub fn delete_build(b: &Backend, name: String) -> Result<(), String> {
    b.host().remove(&build_path(&name)?)
}

/// What a backup file holds: the app's settings (as the window keeps them), the saved builds, and optionally the
/// matches kept.
#[derive(serde::Serialize, serde::Deserialize)]
struct Backup {
    app: String,
    version: u32,
    exported_at: u64,
    settings: serde_json::Value,
    builds: BTreeMap<String, serde_json::Value>,
    #[serde(default)]
    matches: BTreeMap<String, String>,
}

const BACKUP_APP: &str = "deadlock-bcma";
const BACKUP_VERSION: u32 = 1;

#[derive(serde::Serialize)]
pub struct BackupFile {
    /// What the file is to be called, and what goes into it.
    pub name: String,
    pub content: String,
}

/// A backup file, to be written where the app can.
pub fn backup(b: &Backend, settings: serde_json::Value, include_matches: bool) -> Result<BackupFile, String> {
    let host = b.host();
    let builds = names(b, BUILDS)
        .into_iter()
        .filter_map(|name| Some((name.clone(), serde_json::from_str(&host.read(&format!("{BUILDS}/{name}.json"))?).ok()?)))
        .collect();
    let matches = if include_matches { names(b, "matches").into_iter().filter_map(|name| Some((name.clone(), host.read(&format!("matches/{name}.json"))?))).collect() } else { BTreeMap::new() };
    let now = host.now();
    let backup = Backup { app: BACKUP_APP.into(), version: BACKUP_VERSION, exported_at: now, settings, builds, matches };
    Ok(BackupFile { name: format!("deadlock-bcma-backup-{}.json", now / 86_400 * 86_400), content: serde_json::to_string(&backup).map_err(|e| e.to_string())? })
}

#[derive(serde::Serialize)]
pub struct Restored {
    /// The settings to put back in the window.
    settings: serde_json::Value,
    builds: usize,
    matches: usize,
}

/// Restores a backup file's builds and matches, and hands back its settings. A build of the same name is replaced.
pub fn import_backup(b: &Backend, content: String) -> Result<Restored, String> {
    let backup: Backup = serde_json::from_str(&content).map_err(|_| "This isn't a Deadlock BCMA backup file.".to_string())?;
    if backup.app != BACKUP_APP {
        return Err("This isn't a Deadlock BCMA backup file.".to_string());
    }
    let host = b.host();
    // Names and match ids become file names: only plain ones are written.
    let plain = |s: &str| !s.is_empty() && !s.contains(['/', '\\', ':']) && !s.starts_with('.');
    let builds = backup.builds.iter().filter(|(name, build)| plain(name) && host.write(&format!("{BUILDS}/{name}.json"), &serde_json::to_string_pretty(build).unwrap_or_default()).is_ok()).count();
    let matches = backup.matches.iter().filter(|(id, json)| plain(id) && host.write(&format!("matches/{id}.json"), json).is_ok()).count();
    Ok(Restored { settings: backup.settings, builds, matches })
}
