//! Starting programs from a key. Whoever asks names an entry of the list in the settings and nothing else; what is started is what the
//! list says at that moment. Here is the only place that starts one.
pub mod start;

use crate::clock;
use crate::store::Store;
use serde_json::{Value, json};
use sidegrid_formats::types::SafetySettings;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// The command, and what it is given.
pub const START: &str = "programs.start";
pub const PROGRAM: &str = "program";

const LOG: &str = "program-starts.json";
const MOST: usize = 200;
const STARTED: &str = "started";
/// Pressed again within this time it is the same press: it is done once, and nothing waits.
const ONCE: Duration = Duration::from_secs(2);

const OFF: &str = "Starting programs is switched off, in Settings under Safety.";
const UNKNOWN: &str =
    "This program isn't allowed on this PC. Choose it at this key, in the studio.";
const TRIED: &str = "Only written down: Settings has starting programs on trial, under Safety.";

type Went = Result<(), String>;

pub struct Programs {
    store: Arc<Store>,
    /// How each went that was started a moment ago. Held while one starts, so two presses are never two starts.
    last: Mutex<HashMap<String, (Instant, Went)>>,
    /// `state/program-starts.json`, the newest first. None until it was read.
    log: Mutex<Option<Vec<Value>>>,
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Programs {
    pub fn new(store: Arc<Store>) -> Self {
        Self {
            store,
            last: Mutex::default(),
            log: Mutex::default(),
        }
    }

    /// As the file has it now, and not as somebody read it a moment ago.
    fn safety(&self) -> Option<SafetySettings> {
        self.store.settings(Duration::ZERO).0.safety
    }

    /// Starts the one with this id, when it may. `display` is what the display is called that asks; the studio is none. It waits for the
    /// disk, so it is never called from a task.
    pub fn start(&self, id: &str, display: Option<&str>) -> Went {
        let safety = self.safety();
        let entry = safety.iter().flat_map(|safety| &safety.approved);
        let entry = entry.into_iter().find(|entry| *entry.id == *id);
        let title = entry.map(|entry| entry.title.as_str());
        let note = |came: &str, say: Option<&str>| self.note(id, title, display, came, say);
        if safety.as_ref().and_then(|safety| safety.commands) != Some(true) {
            note("off", None);
            return Err(OFF.into());
        }
        let Some(entry) = entry else {
            note("unknown", None);
            return Err(UNKNOWN.into());
        };
        // Before the lock: a disk that doesn't answer holds up no other program.
        let lack = start::lack(&entry.run);
        let mut last = lock(&self.last);
        last.retain(|_, (at, _)| at.elapsed() < ONCE);
        let is_trial = safety.as_ref().and_then(|safety| safety.try_) == Some(true);
        // Another file or other arguments are another program, and a trial was no start.
        let own = json!([id, entry.run.as_str(), entry.with, is_trial]).to_string();
        if let Some((_, went)) = last.get(&own) {
            return went.clone();
        }
        let went = if is_trial {
            note("tried", lack);
            Err(TRIED.to_string())
        } else {
            let with: Vec<String> = entry.with.iter().map(ToString::to_string).collect();
            let went = match lack {
                Some(why) => Err(why.into()),
                None => start::start(&entry.run, &with),
            };
            let came = if went.is_ok() { STARTED } else { "failed" };
            note(came, went.as_ref().err().map(String::as_str));
            went
        };
        last.insert(own, (Instant::now(), went.clone()));
        went
    }

    /// Those on the list that can't be started now, and why, by their ids.
    pub fn lacks(&self) -> HashMap<String, &'static str> {
        let safety = self.safety();
        let all = safety.iter().flat_map(|safety| &safety.approved);
        all.filter_map(|entry| Some((entry.id.to_string(), start::lack(&entry.run)?)))
            .collect()
    }

    pub fn log(&self) -> Vec<Value> {
        self.with_log(|all| all.clone())
    }

    fn with_log<T>(&self, work: impl FnOnce(&mut Vec<Value>) -> T) -> T {
        let mut all = lock(&self.log);
        let read = || {
            let bytes = self.store.own_file(LOG).ok().flatten();
            bytes.and_then(|b| serde_json::from_slice(&b).ok())
        };
        work(all.get_or_insert_with(|| read().unwrap_or_default()))
    }

    fn note(
        &self,
        id: &str,
        title: Option<&str>,
        display: Option<&str>,
        came: &str,
        say: Option<&str>,
    ) {
        let now = clock::millis();
        let mut one = json!({ "at": now, "program": id, "came": came });
        for (key, text) in [("title", title), ("display", display), ("say", say)] {
            if let Some(text) = text {
                one[key] = text.into();
            }
        }
        self.with_log(|all| {
            // Keys that are pressed many times and do nothing are one line each.
            let is_same = |old: &Value| {
                let since = now.abs_diff(old["at"].as_u64().unwrap_or_default());
                since < ONCE.as_millis() as u64
                    && ["program", "came", "display"]
                        .iter()
                        .all(|key| old[key] == one[key])
            };
            if came != STARTED && all.iter().any(is_same) {
                return;
            }
            all.insert(0, one);
            while all.len() > MOST {
                // What was started stays longest. The newest line is always seen.
                let refused = all.iter().rposition(|old| old["came"] != STARTED);
                let goes = refused.filter(|at| *at > 0);
                all.remove(goes.unwrap_or(all.len() - 1));
            }
            let written = serde_json::to_vec_pretty(all).unwrap_or_default();
            // In a folder that can't be written to it is known until the server ends.
            let _ = self.store.write_own_file(LOG, &written);
        });
    }
}
