//! The language picked in the setup. The setup asks for it before anything else and leaves it in the registry
//! (installer/language.nsh); the app takes it from there on its next start.

/// The language picked in the setup since the app last started, by the number Windows gives it. A picked language is
/// given once, so one chosen later in the app's settings stays. When there is none, the setup is told the language the
/// app is in (`current`), to have it picked the next time a person runs it.
#[tauri::command]
pub fn setup_language(current: u32) -> Option<u32> {
    #[cfg(windows)]
    return registry(current);
    #[cfg(not(windows))]
    {
        let _ = current;
        None
    }
}

#[cfg(windows)]
fn registry(current: u32) -> Option<u32> {
    /// Where the setup keeps what it knows of the app: its publisher and its name (tauri.conf.json). Without a setup
    /// there is no such key, and none is made.
    const KEY: &str = r"Software\empera\Deadlock BCMA";
    const PICKED: &str = "App Language";
    const SETUP: &str = "Installer Language";
    let key = windows_registry::CURRENT_USER.options().read().write().open(KEY).ok()?;
    if let Ok(picked) = key.get_string(PICKED) {
        // One that can't be removed would come back on every start, over the language of the settings.
        key.remove_value(PICKED).ok()?;
        return picked.parse().ok();
    }
    let current = current.to_string();
    if key.get_string(SETUP).ok().as_deref() != Some(&current) {
        let _ = key.set_string(SETUP, &current);
    }
    None
}
