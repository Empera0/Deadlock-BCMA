//! What the shared commands need, on a computer: the clock, the app's folder on the disk and the web.

use std::fs;
use std::io::Read;
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

use backend::host::{match_path, Answer, Failure, Host};
use backend::service::{get, parse, text, SERVICE};
use engine::parallel;

use crate::steam;

/// How long an address may take.
const TIMEOUT: Duration = Duration::from_secs(90);
/// Addresses asked at once.
const PARALLEL_REQUESTS: usize = 4;

/// How long a replay query may take before giving up, and how often its state is asked for.
const REPLAY_WAIT: Duration = Duration::from_secs(240);
const REPLAY_POLL: Duration = Duration::from_secs(4);

pub struct Computer {
    /// The app's own folder.
    pub folder: PathBuf,
}

/// A web address's answer, whole.
fn answer(asked: Result<ureq::Response, ureq::Error>) -> Answer {
    let response = asked.map_err(|e| match e {
        ureq::Error::Status(code, _) => Failure::Status(code),
        e => Failure::Unreachable(e.to_string()),
    })?;
    let mut bytes = vec![];
    response.into_reader().read_to_end(&mut bytes).map_err(|e| Failure::Unreachable(e.to_string()))?;
    Ok(bytes)
}

impl Host for Computer {
    fn now(&self) -> u64 {
        SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
    }

    fn read(&self, path: &str) -> Option<String> {
        fs::read_to_string(self.folder.join(path)).ok()
    }

    fn write(&self, path: &str, text: &str) -> Result<(), String> {
        let path = self.folder.join(path);
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder).map_err(|e| e.to_string())?;
        }
        fs::write(path, text).map_err(|e| e.to_string())
    }

    fn remove(&self, path: &str) -> Result<(), String> {
        fs::remove_file(self.folder.join(path)).map_err(|e| e.to_string())
    }

    fn list(&self, folder: &str) -> Vec<String> {
        fs::read_dir(self.folder.join(folder)).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect()
    }

    fn age(&self, path: &str) -> Option<u64> {
        let written = fs::metadata(self.folder.join(path)).and_then(|m| m.modified()).ok()?;
        // A clock that was set back makes a file newer than now: it is as good as just written.
        Some(written.elapsed().map_or(0, |age| age.as_secs()))
    }

    fn get(&self, url: &str) -> Answer {
        answer(ureq::get(url).timeout(TIMEOUT).call())
    }

    fn get_all(&self, urls: &[String]) -> Vec<Answer> {
        parallel::map_on(PARALLEL_REQUESTS, urls, |url| self.get(url))
    }

    fn match_json(&self, match_id: u64) -> Result<String, String> {
        let path = match_path(match_id);
        if let Some(json) = self.read(&path) {
            return Ok(json);
        }
        // Opened in the game on this computer: nobody has to be asked. Otherwise the statistics service has it.
        let json = match steam::metadata(match_id) {
            Some(json) => json,
            None => get(self, &format!("{SERVICE}/matches/{match_id}/metadata"), "Match not found. Very recent matches can take a while to become available.")?,
        };
        let _ = self.write(&path, &json);
        Ok(json)
    }

    fn query_replay(&self, match_id: u64, queries: &[&str]) -> Vec<Result<Vec<u8>, String>> {
        parallel::map_on(queries.len(), queries, |query| self.ask_replay(match_id, query))
    }
}

impl Computer {
    /// Hands the service a query, waits while it reads the replay and fetches the answer.
    fn ask_replay(&self, match_id: u64, query: &str) -> Result<Vec<u8>, String> {
        let body = serde_json::json!({ "match_id": match_id, "query": query, "format": "ndjson" }).to_string();
        let submitted = answer(ureq::post(&format!("{SERVICE}/matches/demo/query")).set("content-type", "application/json").timeout(TIMEOUT).send_string(&body));
        if let Err(Failure::Status(429)) = submitted {
            return Err("The replay service is rate limiting requests. Try again in a moment.".into());
        }
        let job: serde_json::Value = parse(&text(submitted, "This match has no replay. Valve keeps the replays of only some matches.")?)?;
        let id = job["job_id"].as_str().ok_or("The statistics service answered in an unexpected form: no job")?;
        let started = Instant::now();
        loop {
            let state: serde_json::Value = parse(&get(self, &format!("{SERVICE}/matches/demo/query/{id}"), "The replay query was lost.")?)?;
            match state["status"].as_str() {
                Some("done") => {
                    let url = state["result_url"].as_str().ok_or("The replay query finished without a result.")?;
                    return self.get(url).map_err(|e| format!("Download failed: {e:?}"));
                }
                Some("failed" | "error") => return Err(format!("The replay couldn't be read: {}", state.get("error").map(|e| e.to_string()).unwrap_or_default())),
                _ if started.elapsed() > REPLAY_WAIT => return Err("The replay took too long to read. Try again in a few minutes.".into()),
                _ => std::thread::sleep(REPLAY_POLL),
            }
        }
    }
}
