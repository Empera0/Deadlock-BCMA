//! Builds that players make inside the game: the ones played most and the ones a search finds, each with how often it
//! wins at the chosen ranks, and one of them looked at closely.

use std::hash::{DefaultHasher, Hash, Hasher};

use engine::brawl::Mode;
use engine::data::GameData;
use engine::game_builds::{self, GameBuild, PickStat, Record, Records, Study};
use engine::popular;

use crate::heroes;
use crate::host::Host;
use crate::service::{get, kept, parse, text, with_max, Analytics, Range, DAY_S, SERVICE};
use crate::Backend;

/// The days of matches read.
const DAYS: u64 = 30;
/// A build or a search is read again after this long: an author may have changed the build, or made another.
const BUILD_KEEP_S: u64 = DAY_S;
/// Builds not looked at for this long are thrown away.
const BUILD_DROP_S: u64 = 30 * DAY_S;
const FOLDER: &str = "game-builds";
/// How the file of a search starts. It is many builds at once, so it isn't kept longer than it is used.
const SEARCH: &str = "search-";
/// Builds read for a search, and shown of them.
const SEARCHED: usize = 100;
const SHOWN: usize = 30;

#[derive(serde::Serialize)]
pub struct Found {
    #[serde(flatten)]
    build: GameBuild,
    /// `None` when too few matches with it are known.
    record: Option<Record>,
}

#[derive(serde::Serialize)]
pub struct GameBuilds {
    /// Percent of the matches won with any in-game build of the hero, and how many those are.
    average: f64,
    matches: u64,
    builds: Vec<Found>,
}

fn records(cache: &Analytics, hero_id: u64, range: Range) -> Result<Records, String> {
    let rows: Vec<PickStat> = parse(&cache.over("hero-build-stats", &with_max(&format!("hero_ids={hero_id}"), range.1), range.0, DAYS)?)?;
    Ok(game_builds::records(&rows))
}

fn path(id: u64) -> String {
    format!("{FOLDER}/{id}.json")
}

/// Builds by their numbers, in that order, without those that are gone: the ones kept, and the rest asked for at once.
fn by_id(data: &GameData, host: &dyn Host, ids: &[u64]) -> Vec<GameBuild> {
    let (there, missing): (Vec<u64>, Vec<u64>) = ids.iter().partition(|id| host.age(&path(**id)).is_some_and(|age| age < BUILD_KEEP_S));
    host.files_ahead(&there.iter().map(|id| path(*id)).collect::<Vec<_>>());
    let urls: Vec<String> = missing.iter().map(|id| format!("{SERVICE}/builds?build_id={id}&only_latest=true")).collect();
    for (id, answer) in missing.iter().zip(host.get_all(&urls)) {
        if let Ok(json) = text(answer, "") {
            let _ = host.write(&path(*id), &json);
        }
    }
    ids.iter().filter_map(|id| game_builds::read(data, &host.read(&path(*id))?).ok()?.into_iter().next()).collect()
}

/// A text as part of a web address.
fn encoded(text: &str) -> String {
    text.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// A hero's builds with a text in their name, in capital or small letters, the ones changed last first.
fn named(data: &GameData, host: &dyn Host, hero_id: u64, name: &str) -> Result<Vec<GameBuild>, String> {
    let name = name.to_lowercase();
    let mut hash = DefaultHasher::new();
    name.hash(&mut hash);
    let path = format!("{FOLDER}/{SEARCH}{hero_id}-{:016x}.json", hash.finish());
    let query = format!("hero_id={hero_id}&search_name={}&only_latest=true&sort_by=updated_at&sort_direction=desc&limit={SEARCHED}", encoded(&name));
    game_builds::read(data, &kept(host, &path, BUILD_KEEP_S, || get(host, &format!("{SERVICE}/builds?{query}"), ""))?)
}

/// Throws away the builds and searches that were not looked at for a while.
fn tidy(host: &dyn Host) {
    for name in host.list(FOLDER) {
        let path = format!("{FOLDER}/{name}");
        let keep = if name.starts_with(SEARCH) { BUILD_KEEP_S } else { BUILD_DROP_S };
        if host.age(&path).is_some_and(|age| age > keep) {
            let _ = host.remove(&path);
        }
    }
}

/// A hero's in-game builds: without a search the ones played most and winning most at the ranks, otherwise the ones
/// with the text in their name, or the one with that number, whichever hero it is for.
pub fn game_builds(b: &Backend, hero_id: u64, search: String, badge: u32, max_badge: Option<u32>) -> Result<GameBuilds, String> {
    let (host, data) = (b.host(), b.data());
    tidy(host);
    // A number is written with or without the sign in front: #123456.
    let search = search.trim().trim_start_matches('#').trim_start();
    let numbered = search.parse::<u64>().map(|id| by_id(&data, host, &[id])).unwrap_or_default();
    host.ready()?;
    let hero_id = numbered.first().map(|b| b.hero_id).unwrap_or(hero_id);
    let records = records(&Analytics::new(host, &data), hero_id, (badge, max_badge))?;
    let builds = if search.is_empty() {
        host.ready()?;
        by_id(&data, host, &records.leading())
    } else if numbered.is_empty() {
        named(&data, host, hero_id, search)?
    } else {
        numbered
    };
    let mut builds: Vec<Found> = builds.into_iter().map(|build| Found { record: records.by_build.get(&build.id).cloned(), build }).collect();
    builds.sort_by_key(|f| std::cmp::Reverse((f.record.as_ref().map(|r| r.matches).unwrap_or(0), f.build.updated)));
    builds.truncate(SHOWN);
    Ok(GameBuilds { average: records.average, matches: records.matches, builds })
}

/// One of them: what its players buy and when, how its items do on the hero, what to change, and the build to open.
pub fn game_build_study(b: &Backend, hero_id: u64, build_id: u64, badge: u32, max_badge: Option<u32>) -> Result<Study, String> {
    let (host, data) = (b.host(), b.data());
    let cache = Analytics::new(host, &data);
    let bought = with_max(&format!("hero_id={hero_id}&hero_build_id={build_id}&min_matches=1"), max_badge);
    cache.ahead(vec![("item-stats", bought.clone(), badge, DAYS)]);
    let build = by_id(&data, host, &[build_id]).into_iter().next();
    let records = records(&cache, hero_id, (badge, max_badge))?;
    let tiers = heroes::item_tiers(b, Mode::Normal, badge, max_badge, Some(hero_id))?;
    let stats: Vec<popular::ItemStat> = parse(&cache.over("item-stats", &bought, badge, DAYS)?)?;
    host.ready()?;
    let build = build.ok_or("This build isn't in the game any more.")?;
    game_builds::study(&data, &build, &stats, records.by_build.get(&build_id).map(|r| r.matches).unwrap_or(0), &tiers)
}
