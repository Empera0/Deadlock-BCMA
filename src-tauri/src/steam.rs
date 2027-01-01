//! What Steam and the game leave on this computer: the matches opened in the game, and the game's console log.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, SystemTime};

use backend::host::Host;
use backend::service::SERVICE;
use backend::Backend;
use engine::matches;
use tauri::{AppHandle, Manager};

use crate::in_background;

/// What Steam's HTTP cache holds of a match: its metadata file, and where Valve serves it.
#[derive(Clone, Default)]
struct CachedMatch {
    meta_path: Option<PathBuf>,
    cluster: u32,
    meta_salt: Option<u64>,
    replay_salt: Option<u64>,
}

/// The matches found in Steam's HTTP cache, read on the first need and again when one is missing from it.
static OPENED: Mutex<BTreeMap<u64, CachedMatch>> = Mutex::new(BTreeMap::new());

/// The metadata of a match opened in the game: the file is in Steam's cache, or at least where Valve serves it.
pub fn metadata(match_id: u64) -> Option<String> {
    let known = OPENED.lock().unwrap().get(&match_id).cloned();
    let opened = known.or_else(|| {
        let (_, _, cached) = scan_cache(&cache_folder().ok()?);
        let found = cached.get(&match_id).cloned();
        *OPENED.lock().unwrap() = cached;
        found
    })?;
    if let Some(json) = opened.meta_path.and_then(|p| fs::read(p).ok()).and_then(|file| engine::cached_meta::metadata_json(&file).ok()) {
        return Some(json);
    }
    let salt = opened.meta_salt.filter(|_| opened.cluster > 0)?;
    // Valve serves the file to anyone who knows its salt; no sign-in.
    let url = format!("http://replay{}.valve.net/1422450/{match_id}_{salt}.meta.bz2", opened.cluster);
    let mut file = vec![];
    ureq::get(&url).timeout(Duration::from_secs(60)).call().ok()?.into_reader().read_to_end(&mut file).ok()?;
    engine::cached_meta::metadata_json(&file).ok()
}

/// A match found in Steam's cache on this computer.
#[derive(serde::Serialize)]
struct LocalMatch {
    match_id: u64,
    /// Unix seconds of the newest cache file for the match.
    seen_at: u64,
    has_replay: bool,
    /// The match's details are in the cache: it opens without asking anyone.
    has_details: bool,
}

#[derive(serde::Serialize)]
pub struct LocalScan {
    /// The cache folder that was read, or where it was looked for.
    folder: String,
    found: bool,
    files: usize,
    matches: Vec<LocalMatch>,
}

/// Where Steam is installed: the registry first, then the usual places.
fn steam_folders() -> Vec<PathBuf> {
    let mut out = vec![];
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW: no console flashes up for the query.
        let query = std::process::Command::new("reg")
            .args(["query", r"HKCU\Software\Valve\Steam", "/v", "SteamPath"])
            .creation_flags(0x0800_0000)
            .output();
        if let Ok(output) = query {
            let text = String::from_utf8_lossy(&output.stdout);
            if let Some(path) = text.lines().find_map(|l| l.split("REG_SZ").nth(1)) {
                out.push(PathBuf::from(path.trim()));
            }
        }
    }
    for path in [r"C:\Program Files (x86)\Steam", r"C:\Program Files\Steam"] {
        out.push(PathBuf::from(path));
    }
    out
}

/// Every file in the cache counted, and the matches in them.
fn scan_cache(folder: &Path) -> (usize, Vec<LocalMatch>, BTreeMap<u64, CachedMatch>) {
    let mut found: BTreeMap<u64, LocalMatch> = Default::default();
    let mut cached: BTreeMap<u64, CachedMatch> = Default::default();
    let mut files = 0;
    let subfolders = fs::read_dir(folder).into_iter().flatten().flatten();
    for file in subfolders.flat_map(|d| fs::read_dir(d.path()).into_iter().flatten().flatten()) {
        files += 1;
        // The request is named at the very start of each file.
        let mut head = [0u8; 512];
        let Ok(read) = fs::File::open(file.path()).and_then(|mut f| f.read(&mut head)) else { continue };
        let Some(entry) = matches::cache_entry(&head[..read]) else { continue };
        let seen_at = file
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let row = found.entry(entry.match_id).or_insert(LocalMatch { match_id: entry.match_id, seen_at: 0, has_replay: false, has_details: false });
        row.seen_at = row.seen_at.max(seen_at);
        row.has_replay |= entry.demo;
        row.has_details |= !entry.demo;
        let c = cached.entry(entry.match_id).or_default();
        if entry.cluster > 0 {
            c.cluster = entry.cluster;
        }
        if entry.demo {
            c.replay_salt = Some(entry.salt);
        } else {
            c.meta_salt = Some(entry.salt);
            c.meta_path = Some(file.path());
        }
    }
    let mut matches: Vec<LocalMatch> = found.into_values().collect();
    matches.sort_by(|a, b| b.seen_at.cmp(&a.seen_at).then(b.match_id.cmp(&a.match_id)));
    (files, matches, cached)
}

/// Steam's HTTP cache folder, when there is one.
fn cache_folder() -> Result<PathBuf, PathBuf> {
    let folders: Vec<PathBuf> = steam_folders().into_iter().map(|p| p.join("appcache").join("httpcache")).collect();
    folders.iter().find(|f| f.is_dir()).cloned().ok_or_else(|| folders.first().cloned().unwrap_or_default())
}

/// Finds the matches the game has opened on this computer by reading Steam's HTTP cache. Nothing is sent anywhere.
#[tauri::command]
pub async fn find_local_matches() -> Result<LocalScan, String> {
    in_background(|| match cache_folder() {
        Ok(folder) => {
            let (files, matches, cached) = scan_cache(&folder);
            *OPENED.lock().unwrap() = cached;
            LocalScan { folder: folder.display().to_string(), found: true, files, matches }
        }
        Err(folder) => LocalScan { folder: folder.display().to_string(), found: false, files: 0, matches: vec![] },
    })
    .await
}

/// Matches sent to the statistics service per request, and the name the shares are sent under.
const SALTS_PER_POST: usize = 100;
const SALTS_USERNAME: &str = "deadlock-bcma";
/// The matches sent already.
const SENT: &str = "shared-salts.json";

/// Sends the statistics service where Valve serves the matches in Steam's cache (server, metadata and replay salts),
/// so that anyone can read them; each match once. Only these numbers are sent. Returns how many were sent.
#[tauri::command]
pub async fn share_cached_salts(app: AppHandle) -> Result<usize, String> {
    in_background(move || share_salts(app.state::<Backend>().host())).await
}

fn share_salts(host: &dyn Host) -> usize {
    let Ok(folder) = cache_folder() else { return 0 };
    let (_, _, cached) = scan_cache(&folder);
    *OPENED.lock().unwrap() = cached.clone();
    let mut sent: BTreeSet<u64> = host.read(SENT).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    let rows: Vec<(u64, serde_json::Value)> = cached
        .iter()
        .filter(|(id, c)| !sent.contains(id) && c.cluster > 0 && c.meta_salt.is_some())
        .map(|(id, c)| {
            let row = serde_json::json!({
                "match_id": id,
                "cluster_id": c.cluster,
                "metadata_salt": c.meta_salt,
                "replay_salt": c.replay_salt,
                "username": SALTS_USERNAME,
            });
            (*id, row)
        })
        .collect();
    let mut count = 0;
    for chunk in rows.chunks(SALTS_PER_POST) {
        let body = serde_json::Value::from(chunk.iter().map(|(_, row)| row.clone()).collect::<Vec<_>>());
        let posted = ureq::post(&format!("{SERVICE}/matches/salts")).timeout(Duration::from_secs(60)).set("Content-Type", "application/json").send_string(&body.to_string());
        if posted.is_err() {
            break;
        }
        sent.extend(chunk.iter().map(|(id, _)| *id));
        count += chunk.len();
    }
    if count > 0 {
        let _ = host.write(SENT, &serde_json::to_string(&sent).unwrap_or_default());
    }
    count
}

/// Where Deadlock's console log is: every Steam library's Deadlock folder. The game writes it when it is started
/// with the -condebug launch option.
fn console_logs() -> Vec<PathBuf> {
    let mut libraries: Vec<PathBuf> = vec![];
    for steam in steam_folders() {
        libraries.push(steam.clone());
        if let Ok(text) = fs::read_to_string(steam.join("steamapps").join("libraryfolders.vdf")) {
            for line in text.lines() {
                let parts: Vec<&str> = line.split('"').collect();
                // A library line reads: "path"  "D:\\SteamLibrary"
                if parts.len() >= 4 && parts[1] == "path" {
                    libraries.push(PathBuf::from(parts[3].replace("\\\\", "\\")));
                }
            }
        }
    }
    libraries.dedup();
    libraries.into_iter().map(|l| l.join("steamapps").join("common").join("Deadlock").join("game").join("citadel").join("console.log")).collect()
}

/// The end of the console log is enough: a match's lines are the last ones written.
const CONSOLE_TAIL: u64 = 4 * 1024 * 1024;

/// What was read of the log so far: its file, how far, and the match in it. Only what the game wrote since is read: a
/// long match can push the line that started it out of any fixed tail of the log.
static CONSOLE: Mutex<Option<(PathBuf, u64, matches::ConsoleMatch)>> = Mutex::new(None);

#[derive(serde::Serialize)]
pub struct ConsoleState {
    /// The log that was read, or where it was looked for when none was found.
    path: String,
    found: bool,
    #[serde(flatten)]
    seen: matches::ConsoleMatch,
}

/// The match being played and the signed-in account, from the game's console log.
#[tauri::command]
pub async fn console_match() -> Result<ConsoleState, String> {
    in_background(|| {
        let logs = console_logs();
        // With Deadlock in more than one Steam library, the log the game last wrote is the one that counts.
        let modified = |p: &PathBuf| fs::metadata(p).and_then(|m| m.modified()).ok();
        let Some(path) = logs.iter().filter(|p| p.is_file()).max_by_key(|p| modified(p)) else {
            return ConsoleState { path: logs.first().map(|p| p.display().to_string()).unwrap_or_default(), found: false, seen: Default::default() };
        };
        let mut read = CONSOLE.lock().unwrap();
        let len = fs::metadata(path).map(|m| m.len()).unwrap_or(0);
        let resume = read.as_ref().filter(|(p, offset, _)| p == path && *offset <= len).map(|(_, offset, seen)| (*offset, seen.clone()));
        // A new log (the game was started again, or another library's) is read from its last part.
        let (start, mut seen) = resume.unwrap_or_else(|| (len.saturating_sub(CONSOLE_TAIL), matches::ConsoleMatch::default()));
        let mut bytes = vec![];
        if let Ok(mut f) = fs::File::open(path) {
            let _ = f.seek(SeekFrom::Start(start));
            let _ = f.take(len - start).read_to_end(&mut bytes);
        }
        // A line still being written is left for the next read.
        let complete = bytes.iter().rposition(|b| *b == b'\n').map(|i| i + 1).unwrap_or(0);
        seen.feed(&String::from_utf8_lossy(&bytes[..complete]));
        *read = Some((path.clone(), start + complete as u64, seen.clone()));
        ConsoleState { path: path.display().to_string(), found: true, seen }
    })
    .await
}
