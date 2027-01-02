//! The app's commands in a browser: what the page (src/web/worker.ts) calls. Texts go in and out through the memory the
//! page and the commands share; `room` gives the page a place to write, and what comes back is a list of texts, each
//! with its length before it.

use std::collections::BTreeMap;
use std::sync::Mutex;

use backend::host::{Answer, Failure};
use backend::Backend;

pub mod page;

use page::{Page, Run};

static PAGE: Mutex<Option<Page>> = Mutex::new(None);
static BACKEND: Mutex<Option<Backend>> = Mutex::new(None);
/// What the last call came to, kept until the next one: the page reads it from here.
static OUT: Mutex<Vec<u8>> = Mutex::new(vec![]);

/// A text or a file the page wrote into `room`.
///
/// # Safety
/// `at` and `len` are of a `room` the page has filled and hands over.
unsafe fn taken(at: *mut u8, len: usize) -> Vec<u8> {
    Vec::from_raw_parts(at, len, len)
}

fn text(bytes: Vec<u8>) -> String {
    String::from_utf8(bytes).unwrap_or_default()
}

/// Leaves texts for the page.
fn leave<'a>(texts: impl IntoIterator<Item = &'a str>) {
    let mut out = OUT.lock().unwrap();
    out.clear();
    for t in texts {
        out.extend((t.len() as u32).to_le_bytes());
        out.extend(t.as_bytes());
    }
}

/// What a run came to, for the page: "misses" and what it misses; "done" or "failed", its answer, and the files it wrote
/// as "+path" and its text, or "-path" and nothing.
fn tell(run: Run<Result<String, String>>) {
    match run {
        Run::Misses(questions) => leave(["misses"].into_iter().chain(questions.iter().map(String::as_str))),
        Run::Done(answer, written) => {
            let (how, answer) = match &answer {
                Ok(json) => ("done", json.as_str()),
                Err(why) => ("failed", why.as_str()),
            };
            let files: Vec<(String, &str)> = written.iter().map(|(path, text)| text.as_ref().map_or_else(|| (format!("-{path}"), ""), |t| (format!("+{path}"), t.as_str()))).collect();
            leave([how, answer].into_iter().chain(files.iter().flat_map(|(path, text)| [path.as_str(), *text])))
        }
    }
}

/// A place for the page to write this many bytes.
#[no_mangle]
pub extern "C" fn room(len: usize) -> *mut u8 {
    Box::leak(vec![0u8; len].into_boxed_slice()).as_mut_ptr()
}

/// Where what was left for the page is, and how long it is.
#[no_mangle]
pub extern "C" fn left() -> *const u8 {
    OUT.lock().unwrap().as_ptr()
}
#[no_mangle]
pub extern "C" fn length() -> usize {
    OUT.lock().unwrap().len()
}

/// Names the kept files, one line each: when it was written, a space and its path.
///
/// # Safety
/// The bytes are a filled `room`.
#[no_mangle]
pub unsafe extern "C" fn files(at: *mut u8, len: usize) {
    // What went wrong is left for the page when a command breaks down.
    std::panic::set_hook(Box::new(|info| {
        if let Ok(mut out) = OUT.try_lock() {
            *out = info.to_string().into_bytes();
        }
    }));
    let files: BTreeMap<String, u64> = text(taken(at, len)).lines().filter_map(|line| line.split_once(' ')).filter_map(|(written, path)| Some((path.to_string(), written.parse().ok()?))).collect();
    *PAGE.lock().unwrap() = Some(Page::new(files));
}

/// Gives a command what it misses. Status 200 comes with the bytes, 0 with what the browser says of a failure.
///
/// # Safety
/// The bytes are two filled `room`s.
#[no_mangle]
pub unsafe extern "C" fn give(command: u32, question: *mut u8, question_len: usize, status: u32, at: *mut u8, len: usize) {
    let (question, bytes) = (text(taken(question, question_len)), taken(at, len));
    let answer: Answer = match status {
        200 => Ok(bytes),
        0 => Err(Failure::Hidden(text(bytes))),
        code => Err(Failure::Status(code as u16)),
    };
    if let Some(page) = PAGE.lock().unwrap().as_ref() {
        page.give(command, question, answer);
    }
}

/// Starts with the game data the site came with. Like a command, it may miss kept files at first.
///
/// # Safety
/// The bytes are a filled `room`.
#[no_mangle]
pub unsafe extern "C" fn start(command: u32, now: f64, at: *mut u8, len: usize) {
    let snapshot = text(taken(at, len));
    let page = PAGE.lock().unwrap().clone().unwrap_or_default();
    tell(match page.run(command, now as u64, || Backend::new(Box::new(page.clone()), &snapshot)) {
        Run::Misses(questions) => Run::Misses(questions),
        Run::Done(backend, written) => {
            *BACKEND.lock().unwrap() = Some(backend);
            Run::Done(Ok("null".into()), written)
        }
    })
}

/// Runs a command: its name, a line break, and its arguments as JSON.
///
/// # Safety
/// The bytes are a filled `room`.
#[no_mangle]
pub unsafe extern "C" fn run(command: u32, now: f64, at: *mut u8, len: usize) {
    let asked = text(taken(at, len));
    let (name, args) = asked.split_once('\n').unwrap_or((&asked, "null"));
    let backend = BACKEND.lock().unwrap();
    let Some(backend) = backend.as_ref() else { return leave(["failed", "Not started yet"]) };
    let page = PAGE.lock().unwrap().clone().unwrap_or_default();
    tell(page.run(command, now as u64, || backend.call(name, args)))
}
