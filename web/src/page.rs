//! What the commands are given in a browser. A command can't wait there for the web or for a kept file, so it runs with
//! what it has; what it misses is noted, the page gets it and runs the command again. Only the run that missed nothing
//! counts: what the others answered or wrote is thrown away.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};

use backend::host::{match_path, Answer, Failure, Host};
use backend::service::{text, SERVICE};

/// Seconds since 1970.
type Time = u64;

/// What the page is asked for and answers by: a letter for its kind, and what it is.
pub fn file(path: &str) -> String {
    format!("F{path}")
}
pub fn address(url: &str) -> String {
    format!("U{url}")
}
pub fn replay(match_id: u64, query: &str) -> String {
    format!("R{match_id} {query}")
}

#[derive(Default)]
struct State {
    now: Time,
    /// The kept files, and when each was written.
    files: BTreeMap<String, Time>,
    /// What each unfinished command was given so far, by the command's number.
    given: HashMap<u32, HashMap<String, Answer>>,
    running: u32,
    missed: Vec<String>,
    /// What the running command wrote (or removed), by path.
    written: BTreeMap<String, Option<String>>,
}

impl State {
    /// What the page gave for a question; noted as missed when it hasn't yet.
    fn ask(&mut self, question: String) -> Option<Answer> {
        let given = self.given.get(&self.running).and_then(|g| g.get(&question)).cloned();
        if given.is_none() && !self.missed.contains(&question) {
            self.missed.push(question);
        }
        given
    }

    /// Whether a kept file is missed. What the command asks of the web then may be in that file: it is asked for once
    /// the file is there.
    fn lacks_file(&self) -> bool {
        self.missed.iter().any(|q| q.starts_with('F'))
    }
}

/// The files and answers of this page, shared with the host the commands run on.
#[derive(Clone, Default)]
pub struct Page(Arc<Mutex<State>>);

/// What a run of a command came to.
pub enum Run<T> {
    /// It misses these.
    Misses(Vec<String>),
    /// It is done, and wrote these files (`None`: removed them).
    Done(T, BTreeMap<String, Option<String>>),
}

impl Page {
    pub fn new(files: BTreeMap<String, Time>) -> Page {
        Page(Arc::new(Mutex::new(State { files, ..Default::default() })))
    }

    pub fn give(&self, command: u32, question: String, answer: Answer) {
        self.0.lock().unwrap().given.entry(command).or_default().insert(question, answer);
    }

    /// Runs a command, or a part of one, with what it was given so far.
    pub fn run<T>(&self, command: u32, now: Time, work: impl FnOnce() -> T) -> Run<T> {
        {
            let mut s = self.0.lock().unwrap();
            (s.now, s.running) = (now, command);
            s.missed.clear();
            s.written.clear();
        }
        let answer = work();
        let mut s = self.0.lock().unwrap();
        let (missed, written) = (std::mem::take(&mut s.missed), std::mem::take(&mut s.written));
        if !missed.is_empty() {
            return Run::Misses(missed);
        }
        s.given.remove(&command);
        for (path, text) in &written {
            match text {
                Some(_) => s.files.insert(path.clone(), now),
                None => s.files.remove(path),
            };
        }
        Run::Done(answer, written)
    }
}

const WAITING: &str = "Not there yet";

impl Host for Page {
    fn now(&self) -> u64 {
        self.0.lock().unwrap().now
    }

    fn read(&self, path: &str) -> Option<String> {
        let mut s = self.0.lock().unwrap();
        if let Some(text) = s.written.get(path) {
            return text.clone();
        }
        s.files.get(path)?;
        String::from_utf8(s.ask(file(path))?.ok()?).ok()
    }

    fn write(&self, path: &str, text: &str) -> Result<(), String> {
        self.0.lock().unwrap().written.insert(path.into(), Some(text.into()));
        Ok(())
    }

    fn remove(&self, path: &str) -> Result<(), String> {
        self.0.lock().unwrap().written.insert(path.into(), None);
        Ok(())
    }

    fn list(&self, folder: &str) -> Vec<String> {
        let s = self.0.lock().unwrap();
        let start = format!("{folder}/");
        let kept = s.files.keys().filter(|path| !s.written.contains_key(*path));
        let new = s.written.iter().filter(|(_, text)| text.is_some()).map(|(path, _)| path);
        kept.chain(new).filter_map(|path| path.strip_prefix(&start)).filter(|name| !name.contains('/')).map(String::from).collect()
    }

    fn age(&self, path: &str) -> Option<u64> {
        let s = self.0.lock().unwrap();
        match s.written.get(path) {
            Some(text) => text.as_ref().map(|_| 0),
            None => s.files.get(path).map(|written| s.now.saturating_sub(*written)),
        }
    }

    fn files_ahead(&self, paths: &[String]) {
        let mut s = self.0.lock().unwrap();
        for path in paths.iter().filter(|path| !s.written.contains_key(*path) && s.files.contains_key(*path)).cloned().collect::<Vec<_>>() {
            s.ask(file(&path));
        }
    }

    fn get(&self, url: &str) -> Answer {
        let mut s = self.0.lock().unwrap();
        if s.lacks_file() {
            return Err(Failure::Unreachable(WAITING.into()));
        }
        s.ask(address(url)).unwrap_or_else(|| Err(Failure::Unreachable(WAITING.into())))
    }

    fn match_json(&self, match_id: u64) -> Result<String, String> {
        let path = match_path(match_id);
        if self.age(&path).is_some() {
            if let Some(json) = self.read(&path) {
                return Ok(json);
            }
        }
        // The file as Valve packed it: a tenth of the size of the service's own answer.
        let packed = self.get(&format!("{SERVICE}/matches/{match_id}/metadata/raw"));
        let json = match packed {
            Ok(file) => engine::cached_meta::metadata_json(&file)?,
            Err(e) => text(Err(e), "Match not found. Very recent matches can take a while to become available.")?,
        };
        let _ = self.write(&path, &json);
        Ok(json)
    }

    fn ready(&self) -> Result<(), String> {
        if self.0.lock().unwrap().missed.is_empty() { Ok(()) } else { Err(WAITING.into()) }
    }

    fn query_replay(&self, match_id: u64, queries: &[&str]) -> Vec<Result<Vec<u8>, String>> {
        let mut s = self.0.lock().unwrap();
        queries
            .iter()
            .map(|query| match s.ask(replay(match_id, query)) {
                Some(Ok(file)) => Ok(file),
                // The page says what went wrong in the app's own words.
                Some(Err(Failure::Unreachable(why) | Failure::Hidden(why))) => Err(why),
                Some(Err(Failure::Status(code))) => Err(format!("Download failed: status code {code}")),
                None => Err(WAITING.into()),
            })
            .collect()
    }
}
