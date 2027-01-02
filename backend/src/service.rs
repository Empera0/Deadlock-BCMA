//! The statistics service (deadlock-api.com): how it is asked, and how its answers are kept so it is asked seldom.

use engine::brawl::Mode;
use engine::data::GameData;

use crate::host::{Answer, Failure, Host};

pub const ASSETS: &str = "https://api.deadlock-api.com/v1/assets";
pub const SERVICE: &str = "https://api.deadlock-api.com/v1";

/// SteamID64 minus this is the account ID the service uses.
const STEAM_ID64_BASE: u64 = 76_561_197_960_265_728;

pub const DAY_S: u64 = 86_400;

/// What players build is read from this many days of matches at the top of the ladder: Eternus lobbies (average
/// badge 111 and up) when there are enough of them, Ascendant and up (101) otherwise.
pub const ANALYTICS_DAYS: u64 = 14;
pub const ETERNUS: u32 = 111;
pub const ASCENDANT: u32 = 101;
/// Answers of the analytics endpoints are kept this long, or until the game is patched, so the service is asked again
/// about once a month. A player's own record changes with every match and is kept a day.
const ANALYTICS_KEEP_S: u64 = 30 * DAY_S;
const OWN_RECORD_KEEP_S: u64 = DAY_S;
/// Which in-game builds are played changes within days.
const GAME_BUILDS_KEEP_S: u64 = 4 * DAY_S;

/// A Steam account ID as typed: the long SteamID64 or the short account ID.
pub fn steam_account(text: &str) -> Result<u64, String> {
    let id: u64 = text.trim().parse().map_err(|_| "Type a Steam account ID (digits only)".to_string())?;
    Ok(if id > STEAM_ID64_BASE { id - STEAM_ID64_BASE } else { id })
}

pub fn parse<T: serde::de::DeserializeOwned>(json: &str) -> Result<T, String> {
    serde_json::from_str(json).map_err(|e| format!("The statistics service answered in an unexpected form: {e}"))
}

/// An answer as text, or what the app says instead; `missing` when there is nothing at the address.
pub fn text(answer: Answer, missing: &str) -> Result<String, String> {
    let bytes = answer.map_err(|e| match e {
        Failure::Status(404) => missing.to_string(),
        Failure::Status(429) => "The match service is rate limiting requests. Try again in a moment.".into(),
        Failure::Status(code) => format!("Download failed: status code {code}"),
        Failure::Unreachable(why) | Failure::Hidden(why) => format!("Download failed: {why}"),
    })?;
    String::from_utf8(bytes).map_err(|e| format!("Download failed: {e}"))
}

pub fn get(host: &dyn Host, url: &str, missing: &str) -> Result<String, String> {
    text(host.get(url), missing)
}

/// A file kept from an earlier answer while younger than `keep_s` seconds, else a fresh answer that is then kept.
/// When the service cannot be reached, an older kept answer is used.
pub fn kept(host: &dyn Host, path: &str, keep_s: u64, fetch: impl FnOnce() -> Result<String, String>) -> Result<String, String> {
    if host.age(path).is_some_and(|age| age < keep_s) {
        if let Some(text) = host.read(path) {
            return Ok(text);
        }
    }
    match fetch() {
        Ok(text) => {
            let _ = host.write(path, &text);
            Ok(text)
        }
        Err(e) => host.read(path).ok_or(e),
    }
}

/// The start of the day this many days ago, in seconds since 1970.
pub fn days_ago(host: &dyn Host, days: u64) -> u64 {
    (host.now() / DAY_S).saturating_sub(days) * DAY_S
}

/// The metadata of other players' matches, read once and not kept: `None` for one that couldn't be read.
pub fn matches_once(host: &dyn Host, match_ids: &[u64]) -> Vec<Option<String>> {
    let urls: Vec<String> = match_ids.iter().map(|id| format!("{SERVICE}/matches/{id}/metadata/raw")).collect();
    host.get_all(&urls).into_iter().map(|file| engine::cached_meta::metadata_json(&file.ok()?).ok()).collect()
}

/// A rank range: the lowest average badge of a match, and the highest when there is one.
pub type Range = (u32, Option<u32>);

/// The game's rank names, by badge tier (badge = tier × 10 + subrank).
pub const TIER_NAMES: [&str; 11] = ["Initiate", "Seeker", "Acolyte", "Sentinel", "Mystic", "Ritualist", "Emissary", "Oracle", "Phantom", "Ascendant", "Eternus"];

fn tier_name(badge: u32) -> Option<&'static str> {
    TIER_NAMES.get((badge / 10).checked_sub(1)? as usize).copied()
}

pub fn rank_name((min, max): Range) -> String {
    match (tier_name(min), max.and_then(tier_name)) {
        (Some("Eternus"), None) => "Eternus".into(),
        (Some(a), Some(b)) if a == b => a.into(),
        (Some(a), Some(b)) => format!("{a}–{b}"),
        (Some(a), None) => format!("{a} and above"),
        (None, Some(b)) => format!("up to {b}"),
        (None, None) => "every rank".into(),
    }
}

/// The matches of a mode from a rank up: in short, for the name of a kept answer, and as the service is asked for them.
/// Street Brawl isn't ranked, and the service refuses a rank there.
pub fn matches_of(mode: Mode, badge: u32) -> (String, String) {
    match mode {
        Mode::Normal => (format!("b{badge}"), format!("min_average_badge={badge}")),
        Mode::StreetBrawl => ("street_brawl".into(), "game_mode=street_brawl".into()),
    }
}

/// A query with the highest rank added, when there is one.
pub fn with_max(query: &str, max: Option<u32>) -> String {
    match max {
        Some(max) if query.is_empty() => format!("max_average_badge={max}"),
        Some(max) => format!("{query}&max_average_badge={max}"),
        None => query.to_string(),
    }
}

/// The answers of the analytics endpoints kept so far, the game version they belong to and the mode they are about.
pub struct Analytics<'a> {
    host: &'a dyn Host,
    version: u64,
    mode: Mode,
}

/// One question to an analytics endpoint: where its answer is kept, for how long, and where to ask.
struct Question {
    path: String,
    /// The end of the file names that answers to it have, whatever the game version.
    ending: String,
    keep_s: u64,
    url: String,
}

/// An endpoint, its query, the lowest rank and the days looked at.
pub type Job = (&'static str, String, u32, u64);

const FOLDER: &str = "analytics";

impl<'a> Analytics<'a> {
    pub fn new(host: &'a dyn Host, data: &GameData) -> Analytics<'a> {
        Self::of(Mode::Normal, host, data)
    }

    pub fn of(mode: Mode, host: &'a dyn Host, data: &GameData) -> Analytics<'a> {
        // Files named the old way (by the day of their window) are never read again.
        for name in host.list(FOLDER).iter().filter(|name| !name.starts_with('v')) {
            let _ = host.remove(&format!("{FOLDER}/{name}"));
        }
        Analytics { host, version: data.client_version.unwrap_or(0), mode }
    }

    fn question(&self, endpoint: &str, query: &str, badge: u32, days: u64) -> Question {
        let (of, filter) = matches_of(self.mode, badge);
        let key: String = format!("{endpoint}-{query}-{of}-d{days}").chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
        // Every rank goes without a lowest one: the service has the answers over all of them ready, and works the others
        // out as they are asked for.
        let filter = if self.mode == Mode::Normal && badge == 0 { String::new() } else { format!("&{filter}") };
        let filters = format!("min_unix_timestamp={}{filter}", days_ago(self.host, days));
        let full = if query.is_empty() { filters } else { format!("{query}&{filters}") };
        Question {
            path: format!("{FOLDER}/v{}-{key}.json", self.version),
            ending: format!("-{key}.json"),
            keep_s: match query {
                q if q.contains("account_id=") => OWN_RECORD_KEEP_S,
                q if endpoint == "hero-build-stats" || q.contains("hero_build_id=") => GAME_BUILDS_KEEP_S,
                _ => ANALYTICS_KEEP_S,
            },
            url: format!("{SERVICE}/analytics/{endpoint}?{full}"),
        }
    }

    fn fresh(&self, q: &Question) -> bool {
        self.host.age(&q.path).is_some_and(|age| age < q.keep_s)
    }

    /// Answers to a question kept from earlier game versions.
    fn older(&self, q: &Question) -> Vec<String> {
        self.host.list(FOLDER).into_iter().filter(|name| name.ends_with(&q.ending)).map(|name| format!("{FOLDER}/{name}")).filter(|path| *path != q.path).collect()
    }

    fn keep(&self, q: &Question, json: &str) {
        let _ = self.host.write(&q.path, json);
        for path in self.older(q) {
            let _ = self.host.remove(&path);
        }
    }

    /// An endpoint with the shared filters over the usual window.
    pub fn read(&self, endpoint: &str, query: &str, badge: u32) -> Result<String, String> {
        self.over(endpoint, query, badge, ANALYTICS_DAYS)
    }

    /// The same over a window of the given days. A kept answer is used while it is fresh and from the current game
    /// version; when the service cannot be reached, any kept answer to the same question is used instead.
    pub fn over(&self, endpoint: &str, query: &str, badge: u32, days: u64) -> Result<String, String> {
        let q = self.question(endpoint, query, badge, days);
        if self.fresh(&q) {
            if let Some(json) = self.host.read(&q.path) {
                return Ok(json);
            }
        }
        // The service can be stuck on one question for hours, when answering it once took too long. Over one day less it
        // is another question, with nearly the same answer.
        let answer = match self.host.get(&q.url) {
            Err(Failure::Status(500..) | Failure::Hidden(_)) if days > 1 => self.host.get(&self.question(endpoint, query, badge, days - 1).url),
            answer => answer,
        };
        match text(answer, "The statistics service has no data for this.") {
            Ok(json) => {
                self.keep(&q, &json);
                Ok(json)
            }
            // The service is down or out of reach: what was kept last time is better than nothing.
            Err(e) => std::iter::once(q.path.clone()).chain(self.older(&q)).find_map(|path| self.host.read(&path)).ok_or(e),
        }
    }

    /// An endpoint over a rank range, from the usual window.
    pub fn ranked(&self, endpoint: &str, query: &str, range: Range) -> Result<String, String> {
        self.read(endpoint, &with_max(query, range.1), range.0)
    }

    /// Asks everything not kept yet at once. The service can take seconds to answer a question it has not been asked
    /// lately, so one after another a master build's forty requests took a minute. Failures are left for the caller's
    /// own request to report.
    pub fn ahead(&self, jobs: Vec<Job>) {
        let (mut asked, mut there): (Vec<Question>, Vec<String>) = (vec![], vec![]);
        for (endpoint, query, badge, days) in jobs {
            let q = self.question(endpoint, &query, badge, days);
            if self.fresh(&q) {
                there.push(q.path);
            } else if !asked.iter().any(|x| x.url == q.url) {
                asked.push(q);
            }
        }
        self.host.files_ahead(&there);
        let urls: Vec<String> = asked.iter().map(|q| q.url.clone()).collect();
        for (q, answer) in asked.iter().zip(self.host.get_all(&urls)) {
            if let Some(json) = answer.ok().and_then(|bytes| String::from_utf8(bytes).ok()) {
                self.keep(q, &json);
            }
        }
    }
}
