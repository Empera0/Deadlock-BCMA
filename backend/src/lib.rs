//! The app's commands: everything a screen can ask for, over the calculation engine, the statistics service and the
//! files the app keeps. They run in the Windows app and in the browser version alike; what differs between the two is
//! behind `host::Host`.

use std::sync::{Arc, RwLock};

use engine::data::GameData;

pub mod host;
pub mod service;

mod builds;
mod game_builds;
mod game_data;
mod heroes;
mod master;
mod matches;
mod players;
mod recent;

pub use builds::{backup, BackupFile};
use host::Host;

/// The commands with what they work on: the host, and the game data in use.
pub struct Backend {
    host: Box<dyn Host>,
    data: RwLock<Arc<GameData>>,
}

impl Backend {
    /// Starts with the newer of the snapshot the app came with and the data downloaded since.
    pub fn new(host: Box<dyn Host>, snapshot: &str) -> Backend {
        let data = game_data::newest(host.as_ref(), snapshot);
        game_data::note_patch(host.as_ref(), &data);
        Backend { host, data: RwLock::new(Arc::new(data)) }
    }

    pub fn host(&self) -> &dyn Host {
        self.host.as_ref()
    }

    /// The game data in use.
    pub fn data(&self) -> Arc<GameData> {
        self.data.read().unwrap().clone()
    }

    fn set_data(&self, data: GameData) {
        *self.data.write().unwrap() = Arc::new(data);
    }
}

/// Every command by its name and arguments. The window sends the arguments by name, in camelCase.
macro_rules! commands {
    ($($module:ident::$name:ident($($arg:ident: $ty:ty),*);)*) => {
        /// The names of the commands.
        pub const COMMANDS: &[&str] = &[$(stringify!($name)),*];

        impl Backend {
            /// Runs a command with its arguments as JSON, and gives its answer as JSON or why there is none.
            pub fn call(&self, command: &str, args: &str) -> Result<String, String> {
                let args = if args == "null" { "{}" } else { args };
                match command {
                    $(stringify!($name) => {
                        #[derive(serde::Deserialize)]
                        #[serde(rename_all = "camelCase")]
                        struct Args { $($arg: $ty),* }
                        #[allow(unused_variables)]
                        let args: Args = serde_json::from_str(args).map_err(|e| format!("{command}: {e}"))?;
                        serde_json::to_string(&$module::$name(self $(, args.$arg)*)?).map_err(|e| e.to_string())
                    })*
                    other => Err(format!("Unknown command: {other}")),
                }
            }
        }
    };
}

use engine::brawl::Mode;
use engine::build::BuildInput;
use engine::combo::ComboInput;
use engine::matches::LivePlayer;

commands! {
    game_data::get_data();
    game_data::refresh_data(force: bool);
    game_data::patch_notes();

    builds::compute(build: BuildInput);
    builds::rank_next(build: BuildInput, metric: String, conditional: bool);
    builds::advise_build(build: BuildInput, style: String);
    builds::suggest_builds(build: BuildInput, styles: Vec<String>);
    builds::simulate_combo(build: BuildInput, combo: ComboInput);
    builds::combo_kills(build: BuildInput, combo: ComboInput, closers: bool);
    builds::build_threats(build: BuildInput, savers: bool);
    builds::power_curve(builds: Vec<BuildInput>);
    builds::farm_report(build: BuildInput, minute: f64);
    builds::rift_comeback(minute: f64, own_souls: f64, enemy_souls: f64);
    builds::ability_order(build: BuildInput);
    builds::save_build(name: String, build: BuildInput);
    builds::list_builds();
    builds::load_build(name: String);
    builds::delete_build(name: String);
    builds::backup(settings: serde_json::Value, include_matches: bool);
    builds::import_backup(content: String);

    game_builds::game_builds(hero_id: u64, search: String, badge: u32, max_badge: Option<u32>);
    game_builds::game_build_study(hero_id: u64, build_id: u64, badge: u32, max_badge: Option<u32>);

    master::popular_build(hero_id: u64, min_badge: Option<u32>, max_badge: Option<u32>);
    master::master_build(
        my_hero: String, allies: Vec<u64>, enemies: Vec<u64>, lane: Vec<u64>, focus: String, damage: String,
        bought: Option<Vec<(String, u32)>>, min_badge: Option<u32>, max_badge: Option<u32>
    );

    heroes::hero_tiers(mode: Mode, badge: u32, max_badge: Option<u32>);
    heroes::hero_page(mode: Mode, hero_id: u64, badge: u32, max_badge: Option<u32>);
    heroes::hero_counters(mode: Mode, hero_id: u64, badge: u32, max_badge: Option<u32>);
    heroes::item_tiers(mode: Mode, badge: u32, max_badge: Option<u32>, hero_id: Option<u64>);
    heroes::item_worth(badge: u32, max_badge: Option<u32>, hero_id: Option<u64>);
    heroes::item_effects(mode: Mode, hero_id: Option<u64>);
    heroes::item_heroes(mode: Mode, item: String);
    heroes::brawl_guide(hero_id: u64);
    heroes::meta_shift(mode: Mode, patch: Option<u64>, badge: u32, max_badge: Option<u32>);
    heroes::my_heroes(mode: Mode, account_id: String, badge: u32, max_badge: Option<u32>);
    heroes::hero_fits(account_id: String, badge: u32, max_badge: Option<u32>);
    heroes::played_heroes(account_id: String);
    heroes::lane_note(hero_id: u64, lane: Vec<u64>, badge: u32, max_badge: Option<u32>);
    heroes::draft_picks(
        allies: Vec<u64>, enemies: Vec<u64>, lane: Vec<u64>, banned: Vec<u64>, badge: u32, max_badge: Option<u32>,
        account_id: Option<String>
    );

    matches::fetch_match(match_id: u64);
    matches::match_review(match_id: u64, slot: u32);
    matches::top_habits(match_id: u64, slot: u32);
    matches::hero_average(match_id: u64, slot: u32);
    matches::item_timing(match_id: u64, slot: u32);
    matches::item_payoff(match_id: u64, slot: u32);
    matches::match_order(match_id: u64, slot: u32);
    matches::death_analysis(match_id: u64, slot: u32);
    matches::replay_study(match_id: u64, slot: u32);
    matches::share_match(match_id: u64);
    matches::open_to_others(match_id: u64);
    matches::share_history(account_id: String);
    matches::scout_lobby(players: Vec<LivePlayer>);

    recent::match_history(account_id: String);
    recent::session_report(account_id: String, utc_offset_s: i64);
    recent::year_report(account_id: String, year: Option<i64>, utc_offset_s: i64);
    recent::growth(account_id: String);
    recent::recent_review(account_id: String, count: usize, hero: Option<u64>, against: String);
    recent::own_items(account_id: String, hero: Option<u64>, against: String);
    recent::hero_note(account_id: String, hero_id: u64);
    recent::lesson_habits(account_id: String, except: u64);
    recent::death_trend(account_id: String, count: usize, hero: Option<u64>);
}
