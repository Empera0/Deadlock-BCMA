//! The game data in use: the snapshot the app comes with, or a newer download after a patch.

use std::sync::Arc;

use engine::data::GameData;
use engine::raw;

use crate::host::Host;
use crate::service::{get, text, ASSETS, DAY_S};
use crate::Backend;

const DOWNLOADED: &str = "gamedata.json";
const SEEN: &str = "seen-data.json";
const NOTES: &str = "patch-notes.json";

/// Data of the newest game version is only downloaded again after this long, in case the service corrected it.
const SAME_VERSION_KEEP_S: u64 = 7 * DAY_S;

/// Whichever is newer: the downloaded data or the snapshot the app came with.
pub fn newest(host: &dyn Host, snapshot: &str) -> GameData {
    let embedded: GameData = serde_json::from_str(snapshot).expect("embedded snapshot is corrupt");
    // A newer app build ships a newer snapshot; an older download must not shadow it.
    match host.read(DOWNLOADED).and_then(|s| serde_json::from_str::<GameData>(&s).ok()) {
        Some(d) if d.fetched_at >= embedded.fetched_at => d,
        _ => embedded,
    }
}

/// Notes what changed when the game data in use is not the one used last: on a refresh after a patch, or with a
/// newer snapshot shipped in an app update. The data used last is kept to compare against; the first run has none.
pub fn note_patch(host: &dyn Host, data: &GameData) {
    let seen: Option<GameData> = host.read(SEEN).and_then(|s| serde_json::from_str(&s).ok());
    if seen.as_ref().is_some_and(|old| old.fetched_at == data.fetched_at) {
        return;
    }
    if let Some(old) = seen {
        let notes = engine::patch::diff(&old, data);
        if !notes.changes.is_empty() {
            if let Ok(json) = serde_json::to_string(&notes) {
                let _ = host.write(NOTES, &json);
            }
        }
    }
    if let Ok(json) = serde_json::to_string(data) {
        let _ = host.write(SEEN, &json);
    }
}

pub fn get_data(b: &Backend) -> Result<Arc<GameData>, String> {
    Ok(b.data())
}

/// What the last patch changed, when one was noted.
pub fn patch_notes(b: &Backend) -> Result<Option<engine::patch::PatchNotes>, String> {
    Ok(b.host().read(NOTES).and_then(|json| serde_json::from_str(&json).ok()))
}

/// The game's data downloaded again. Without `force`, only when the game has a newer version than the data in use, or
/// the data is getting old: it is asked for on every start.
pub fn refresh_data(b: &Backend, force: bool) -> Result<Arc<GameData>, String> {
    let host = b.host();
    const MISSING: &str = "Download failed: the game's data isn't there.";
    let version = get(host, &format!("{ASSETS}/client-versions"), MISSING).ok().and_then(|s| serde_json::from_str::<Vec<u64>>(&s).ok()).and_then(|v| v.into_iter().max());
    let now = host.now();
    let current = b.data();
    if !force && version.is_some() && current.client_version >= version && now.saturating_sub(current.fetched_at) < SAME_VERSION_KEEP_S {
        return Ok(current);
    }
    let mut files = host.get_all(&["heroes", "items"].map(|path| format!("{ASSETS}/{path}"))).into_iter().map(|file| text(file, MISSING));
    let (Some(heroes), Some(items)) = (files.next(), files.next()) else { return Err(MISSING.into()) };
    let data = raw::normalize(&heroes?, &items?, version, now)?;
    host.write(DOWNLOADED, &serde_json::to_string(&data).map_err(|e| e.to_string())?)?;
    note_patch(host, &data);
    b.set_data(data);
    Ok(b.data())
}
