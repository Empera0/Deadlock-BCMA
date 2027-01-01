//! The Windows app: the window, the commands it shares with the browser version (backend/), and what only works on the
//! computer the game runs on.

use std::fs;

use backend::Backend;
use tauri::ipc::Response;
use tauri::{AppHandle, Manager};

mod computer;
mod language;
mod live;
mod steam;

const SNAPSHOT: &str = include_str!("../data/snapshot.json");

/// Runs work that takes a while away from the window's own thread.
pub(crate) async fn in_background<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(work).await.map_err(|e| e.to_string())
}

/// Every command shared with the browser version, by its name.
#[tauri::command]
async fn call(app: AppHandle, command: String, args: serde_json::Value) -> Result<Response, String> {
    in_background(move || app.state::<Backend>().call(&command, &args.to_string())).await?.map(Response::new)
}

/// Writes a backup to the Downloads folder and says where.
#[tauri::command]
async fn export_backup(app: AppHandle, settings: serde_json::Value, include_matches: bool) -> Result<String, String> {
    let folder = app.path().download_dir().or_else(|_| app.path().app_data_dir()).map_err(|e| e.to_string())?;
    in_background(move || {
        let file = backend::backup(&app.state::<Backend>(), settings, include_matches)?;
        let path = folder.join(file.name);
        fs::write(&path, file.content).map_err(|e| e.to_string())?;
        Ok(path.display().to_string())
    })
    .await?
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // Updates come from the GitHub releases; the process plugin restarts the app after one is installed.
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .setup(|app| {
            let folder = app.path().app_data_dir()?;
            fs::create_dir_all(&folder)?;
            app.manage(Backend::new(Box::new(computer::Computer { folder }), SNAPSHOT));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            call,
            export_backup,
            language::setup_language,
            live::match_teams,
            steam::console_match,
            steam::find_local_matches,
            steam::share_cached_salts
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
