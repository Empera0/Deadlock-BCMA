//! What the commands need from the place they run in: a clock, kept files and the web. The Windows app goes to the disk
//! and the web as it is asked. The browser version can't wait inside a command: it notes what was asked for, lets the
//! page fetch it and runs the command again, so a command may run several times before its answer counts.

/// Why a web address gave no answer.
#[derive(Debug, Clone)]
pub enum Failure {
    /// The server answered with this status.
    Status(u16),
    /// Nothing came back.
    Unreachable(String),
    /// What a browser says of a failure it keeps from the page: nothing came back, or a server in front of the service
    /// answered that it gave up.
    Hidden(String),
}

/// What a web address answers.
pub type Answer = Result<Vec<u8>, Failure>;

pub trait Host: Send + Sync {
    /// Seconds since 1970.
    fn now(&self) -> u64;

    /// A kept file, by its path under the app's own folder: "builds/mine.json".
    fn read(&self, path: &str) -> Option<String>;
    fn write(&self, path: &str, text: &str) -> Result<(), String>;
    fn remove(&self, path: &str) -> Result<(), String>;
    /// The names of the files in a folder.
    fn list(&self, folder: &str) -> Vec<String>;
    /// Seconds since a file was written; `None` when it isn't there.
    fn age(&self, path: &str) -> Option<u64>;
    /// Says which files are read next, for a host that fetches them side by side.
    fn files_ahead(&self, _paths: &[String]) {}

    fn get(&self, url: &str) -> Answer;
    /// Several addresses at once, answered in the order they were asked.
    fn get_all(&self, urls: &[String]) -> Vec<Answer> {
        urls.iter().map(|url| self.get(url)).collect()
    }

    /// A finished match's metadata: the copy kept earlier, or a fresh one that is then kept, as it never changes.
    fn match_json(&self, match_id: u64) -> Result<String, String>;

    /// Whether all that was asked for so far is there, or only noted to be got. Work that takes long and could start
    /// without some of it asks this first, so that it isn't done for nothing.
    fn ready(&self) -> Result<(), String> {
        Ok(())
    }

    /// The answers to queries against a match's replay, as the statistics service sends them. The service reads the
    /// replay for them, which takes about a minute.
    fn query_replay(&self, match_id: u64, queries: &[&str]) -> Vec<Result<Vec<u8>, String>>;
}

/// Where a match's metadata is kept.
pub fn match_path(match_id: u64) -> String {
    format!("matches/{match_id}.json")
}
