//! `sidegrid preview`: a page in the browser with the drawings of `sidegrid picture`, drawn anew when a file of the package is saved, and
//! what is wrong in words. What is drawn runs as it does there: in the engine's own page, with made-up values and no way to anybody.
mod serve;

use crate::picture::{Beside, Drawings, shut};
use serde::Serialize;
use serde_json::Value;
use serve::{Answer, Asked};
use sidegrid_formats::{Finding, Report, Setup};
use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, SystemTime};

/// How often it is looked whether a file was saved. It is read once nothing has changed from one look to the next.
const LOOK: Duration = Duration::from_millis(200);
/// How long a page waits for news before it asks again.
const WAITS: Duration = Duration::from_secs(20);
/// So many files are looked at, and so many folders deep.
const MOST: usize = 20_000;
const DEEP: usize = 12;

const PAGE: &str = "default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; frame-src 'self'; \
    base-uri 'none'; form-action 'none'; frame-ancestors 'none'";
/// A drawing is shut in also when somebody opens it by itself. The page in it has more rules of its own.
const DRAWING: &str = "sandbox allow-scripts; frame-ancestors 'self'";

/// What is asked for.
pub struct Wanted<'a> {
    pub root: &'a Path,
    pub with: &'a [PathBuf],
    pub only: Option<&'a str>,
    pub port: u16,
    pub setup: &'a Setup,
}

#[derive(Serialize)]
struct Sheet {
    title: String,
    width: u32,
    height: u32,
}

/// What a page is told.
#[derive(Default, Serialize)]
struct Now {
    /// Goes up with every look that found something new, and `drawn` with every one that could be drawn.
    seen: u64,
    drawn: u64,
    name: String,
    state: String,
    findings: Vec<Finding>,
    drawings: Vec<Sheet>,
    #[serde(skip)]
    of: Option<Arc<Drawings>>,
}

#[derive(Default)]
struct Shared {
    now: Mutex<Now>,
    news: Condvar,
}

impl Shared {
    fn now(&self) -> MutexGuard<'_, Now> {
        self.now.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// What there is once it is newer than this, or after a while.
    fn after(&self, seen: u64) -> Vec<u8> {
        let old = |now: &mut Now| now.seen == seen;
        let waited = self.news.wait_timeout_while(self.now(), WAITS, old);
        let (now, _) = waited.unwrap_or_else(PoisonError::into_inner);
        serde_json::to_vec(&*now).unwrap_or_default()
    }

    /// The drawing at `<which look>/<number>`, as long as it is one of now.
    fn drawing(&self, place: &str) -> Option<(Arc<Drawings>, usize)> {
        let (drawn, i) = place.split_once('/')?;
        let (drawn, i): (u64, usize) = (drawn.parse().ok()?, i.parse().ok()?);
        let now = self.now();
        let is_there = now.drawn == drawn && i < now.drawings.len();
        Some((now.of.clone().filter(|_| is_there)?, i))
    }

    fn answer(&self, asked: &Asked) -> Option<Answer> {
        let page = |kind, body: Vec<u8>| Answer {
            kind,
            rules: PAGE,
            body,
        };
        if asked.is_post {
            let (all, i) = self.drawing(asked.path.strip_prefix("/told/")?)?;
            let told: Value = serde_json::from_slice(&asked.body).ok()?;
            let findings = all.findings(i, &told);
            for line in heard(&told) {
                println!("{}: {line}", all.title(i));
            }
            if !findings.is_empty() {
                print!("{}", report(&all.title(i), findings.clone()).to_text());
            }
            return Some(page(
                "application/json",
                serde_json::to_vec(&findings).ok()?,
            ));
        }
        match asked.path.as_str() {
            "/" => Some(page(
                "text/html; charset=utf-8",
                include_bytes!("page.html").into(),
            )),
            "/page.css" => Some(page("text/css", include_bytes!("page.css").into())),
            "/page.js" => Some(page("text/javascript", include_bytes!("page.js").into())),
            "/now" => {
                let seen = asked.query.strip_prefix("after=")?.parse().ok()?;
                Some(page("application/json", self.after(seen)))
            }
            path => {
                let (all, i) = self.drawing(path.strip_prefix("/draw/")?)?;
                Some(Answer {
                    kind: "text/html; charset=utf-8",
                    rules: DRAWING,
                    body: all.page(i).into_bytes(),
                })
            }
        }
    }
}

/// What scripts and effects said while they were drawn, with nothing in it that a console would obey.
fn heard(told: &Value) -> Vec<String> {
    let all = told["heard"].as_array().into_iter().flatten();
    let clean =
        |line: &str| -> String { line.chars().filter(|c| !c.is_control()).take(500).collect() };
    let mut said: Vec<String> = Vec::new();
    // A widget is there many times, and each says the same.
    for line in all.filter_map(Value::as_str).map(clean) {
        if said.len() < 50 && !said.contains(&line) {
            said.push(line);
        }
    }
    said
}

fn report(package: &str, findings: Vec<Finding>) -> Report {
    Report {
        package: package.to_string(),
        findings,
        access: Vec::new(),
        moves: false,
    }
}

/// Stands for all files in these folders as they are now. A link isn't followed.
fn stamp(folders: &[&Path]) -> u64 {
    let mut hash = DefaultHasher::new();
    let mut left = MOST;
    let mut all: Vec<(PathBuf, usize)> = folders.iter().map(|f| (f.to_path_buf(), 0)).collect();
    while let Some((folder, deep)) = all.pop() {
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            let name = entry.file_name();
            // What the picture command makes in a package, and what belongs to other programs.
            let is_made = ["pictures", "dev/pictures"];
            let is_made = is_made
                .iter()
                .any(|at| folders.iter().any(|f| f.join(at) == entry.path()));
            if left == 0 || is_made || name == ".git" || name == "node_modules" {
                continue;
            }
            left -= 1;
            let Ok(about) = entry.metadata() else {
                continue;
            };
            let when = about.modified().unwrap_or(SystemTime::UNIX_EPOCH);
            (entry.path(), about.len(), when).hash(&mut hash);
            if about.is_dir() && deep < DEEP {
                all.push((entry.path(), deep + 1));
            }
        }
    }
    hash.finish()
}

/// Checks and draws it, and tells the pages. What can't be drawn leaves the drawings from before.
fn look(shared: &Shared, wanted: &Wanted, check: &dyn Fn() -> Result<Report, String>) {
    let checked = check();
    let drawings = match &checked {
        Ok(report) if report.errors() == 0 => {
            let beside = Beside {
                with: wanted.with,
                helper: &wanted.setup.helper,
            };
            Some(Drawings::of(
                wanted.root,
                &report.package,
                beside,
                wanted.only,
            ))
        }
        _ => None,
    };
    let mut now = shared.now();
    now.seen += 1;
    match checked {
        Ok(report) => {
            print!("{}", report.to_text());
            now.name = report.package;
            now.findings = report.findings;
        }
        Err(why) => {
            println!("{why}");
            now.findings = Vec::new();
            now.state = why;
        }
    }
    match drawings {
        Some(Ok(all)) => {
            now.drawn += 1;
            let sheet = |i| {
                let (width, height) = all.size(i);
                let title = all.title(i);
                Sheet {
                    title,
                    width,
                    height,
                }
            };
            now.drawings = (0..all.count()).map(sheet).collect();
            now.of = Some(Arc::new(all));
            now.state = "Drawn anew when you save a file".to_string();
        }
        Some(Err(why)) => {
            println!("{why}");
            now.state = why;
        }
        None if now.findings.is_empty() => {}
        None => {
            let is_first = now.of.is_none();
            let below = if is_first {
                ""
            } else {
                " What you see is from before them."
            };
            now.state = format!("Nothing is drawn until these mistakes are gone.{below}");
        }
    }
    drop(now);
    shared.news.notify_all();
}

/// Shows it until somebody presses Ctrl+C.
pub fn preview(wanted: &Wanted, check: &dyn Fn() -> Result<Report, String>) -> Result<(), String> {
    shut::begin().map_err(|e| format!("cannot make sure that all of it ends together: {e}"))?;
    let shared = Arc::new(Shared::default());
    let own = Arc::clone(&shared);
    let at = serve::begin(wanted.port, move |asked| own.answer(&asked))
        .map_err(|e| format!("cannot listen on port {} of this PC: {e}", wanted.port))?;
    println!("The preview is at http://{at}/ on this PC only. Ctrl+C ends it.");
    let folders: Vec<&Path> = [wanted.root]
        .into_iter()
        .chain(wanted.with.iter().map(PathBuf::as_path))
        .collect();
    let (mut before, mut read) = (stamp(&folders), None);
    while !shut::is_stopped() {
        let now = stamp(&folders);
        if now == before && read != Some(now) {
            look(&shared, wanted, check);
            read = Some(now);
        }
        before = now;
        thread::sleep(LOOK);
    }
    Ok(())
}
