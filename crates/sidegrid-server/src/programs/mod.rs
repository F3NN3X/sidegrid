//! Starting programs and games from a key. Whoever asks names an entry of the list in the settings, or a game that is on this PC, and
//! nothing else; what is started is what the list or the game's shop says at that moment. Here is the only place that starts one.
pub mod start;

use crate::clock;
use crate::store::Store;
use serde_json::{Value, json};
use sidegrid_formats::types::{Program, SafetySettings};
use sidegrid_sources::games::{self, Start};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError, TryLockError};
use std::time::{Duration, Instant};

/// The command, and what it is given.
pub const START: &str = "programs.start";
pub const PROGRAM: &str = "program";
/// The same for a game.
pub use sidegrid_formats::foreign::START_GAME;
pub const GAME: &str = "game";

const LOG: &str = "program-starts.json";
const MOST: usize = 200;
const STARTED: &str = "started";
/// Windows took the address of a shop. Whether the shop then starts the game, nobody here hears.
const HANDED: &str = "handed";
/// Pressed again within this time it is the same press: it is done once, and nothing waits.
const ONCE: Duration = Duration::from_secs(2);
/// After a game was started no other one is within this time, whichever it is.
const ONE_GAME: Duration = Duration::from_secs(5);

const OFF: &str = "Program launches disabled. Check Settings › Safety.";
const UNKNOWN: &str = "Program not approved on this PC. Review the button in Studio.";
const GAMES_OFF: &str = "Game launches disabled. Check Settings › Safety.";
const NO_GAME: &str = "Game not found on this PC. Check that it's still installed.";
const NOT_ALLOWED: &str = "This game's program isn't allowed. Check Settings › Safety.";
const ODD_GAME: &str = "Can't start this game. Its shop doesn't provide a usable address.";
const SOON: &str = "A game was started a moment ago. Try again in a few seconds.";
const BUSY: &str = "Another game is starting. Try again in a few seconds.";
const TRIED: &str = "Test mode. Logged without launching. See Settings › Safety.";

type Went = Result<(), String>;

/// Who asked for what.
struct Asked<'a> {
    id: &'a str,
    /// What it is called, when it is known here.
    title: Option<String>,
    display: Option<&'a str>,
}

/// A program, and what it is started with.
struct Run {
    run: String,
    with: Vec<String>,
    /// It is Windows that is given something to open, and what comes of that is up to others.
    is_handed: bool,
}

fn run_of(entry: &Program) -> Run {
    Run {
        run: entry.run.to_string(),
        with: entry.with.iter().map(ToString::to_string).collect(),
        is_handed: false,
    }
}

fn approved<'a>(safety: Option<&'a SafetySettings>, id: &str) -> Option<&'a Program> {
    let mut all = safety.into_iter().flat_map(|safety| &safety.approved);
    all.find(|entry| *entry.id == *id)
}

fn is_start(came: &str) -> bool {
    came == STARTED || came == HANDED
}

fn is_game_refused(line: &Value) -> bool {
    let came = line["came"].as_str().unwrap_or_default();
    ["off", "gone"].contains(&came) && line["program"].as_str().is_some_and(games::is_id)
}

fn is_trial(safety: Option<&SafetySettings>) -> bool {
    safety.and_then(|safety| safety.try_) == Some(true)
}

pub struct Programs {
    store: Arc<Store>,
    /// How each went that was started a moment ago. Held while one starts, so two presses are never two starts.
    last: Mutex<HashMap<String, (Instant, Went)>>,
    /// The game that was started last. Held while one is looked up and started, so there is only ever one of them.
    game: Mutex<Option<(Instant, String, Went)>>,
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
            game: Mutex::default(),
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
        let entry = approved(safety.as_ref(), id);
        let asked = Asked {
            id,
            title: entry.map(|entry| entry.title.to_string()),
            display,
        };
        if safety.as_ref().and_then(|safety| safety.commands) != Some(true) {
            return self.refused(&asked, "off", OFF);
        }
        let Some(entry) = entry else {
            return self.refused(&asked, "unknown", UNKNOWN);
        };
        self.go(&asked, is_trial(safety.as_ref()), &Ok(run_of(entry)))
    }

    /// Starts the game with this id, when it may: one that is on this PC at this moment, by what its shop has written down here. Nothing of
    /// what was sent is in what is started.
    pub fn start_game(&self, id: &str, display: Option<&str>) -> Went {
        // Anything can be sent here, and what can't be a game isn't worth a line.
        if !games::is_id(id) {
            return Err(NO_GAME.into());
        }
        let settings = self.store.settings(Duration::ZERO).0;
        let own = settings.games.as_ref().map(|games| json!(games.own));
        let own = own.unwrap_or_default();
        let safety = settings.safety.as_ref();
        let is_on =
            |allows: fn(&SafetySettings) -> Option<bool>| safety.and_then(allows) == Some(true);
        let asked = Asked {
            id,
            title: games::name_of(id, &own).or_else(|| self.logged(id)),
            display,
        };
        if !is_on(|safety| safety.commands) {
            return self.refused(&asked, "off", OFF);
        }
        if !is_on(|safety| safety.games) {
            return self.refused(&asked, "off", GAMES_OFF);
        }
        // Before anything is looked up: a page that sends one after the other keeps no disk busy.
        let mut last = match self.game.try_lock() {
            Ok(last) => last,
            Err(TryLockError::Poisoned(last)) => last.into_inner(),
            Err(TryLockError::WouldBlock) => return Err(BUSY.into()),
        };
        if let Some((at, own, went)) = &*last
            && at.elapsed() < ONE_GAME
        {
            return if own == id {
                went.clone()
            } else {
                Err(SOON.into())
            };
        }
        let Some(game) = games::find(id, &own) else {
            return self.refused(&asked, "gone", NO_GAME);
        };
        let run = match &game.start {
            Some(Start::Address(address)) => Ok(Run {
                run: games::opener().to_string_lossy().into_owned(),
                with: vec![address.clone()],
                is_handed: true,
            }),
            Some(Start::Program(program)) => {
                approved(safety, program).map(run_of).ok_or(NOT_ALLOWED)
            }
            None => Err(ODD_GAME),
        };
        let asked = Asked {
            title: Some(game.name),
            ..asked
        };
        let went = self.go(&asked, is_trial(safety), &run);
        if went.is_ok() {
            *last = Some((Instant::now(), id.to_string(), went.clone()));
        }
        went
    }

    /// What it was called the last time it is in the list of starts.
    fn logged(&self, id: &str) -> Option<String> {
        self.with_log(|all| {
            let mut all = all.iter().filter(|line| line["program"] == id);
            all.find_map(|line| line["title"].as_str().map(str::to_string))
        })
    }

    fn refused(&self, asked: &Asked, came: &str, why: &str) -> Went {
        self.note(asked, came, None);
        Err(why.into())
    }

    /// Starts this once, or only writes it down.
    fn go(&self, asked: &Asked, is_trial: bool, run: &Result<Run, &'static str>) -> Went {
        // Before the lock: a disk that doesn't answer holds up no other program.
        let lack = match run {
            Ok(run) => start::lack(&run.run),
            Err(why) => Some(*why),
        };
        let mut last = lock(&self.last);
        last.retain(|_, (at, _)| at.elapsed() < ONCE);
        // Another file or other arguments are another program, and a trial was no start.
        let what = run.as_ref().ok().map(|run| (&run.run, &run.with));
        // The same one is the same start, whichever key or game it is under.
        let id = what.is_none().then_some(asked.id);
        let own = json!([id, what, is_trial]).to_string();
        if let Some((_, went)) = last.get(&own) {
            return went.clone();
        }
        let went = if is_trial {
            self.note(asked, "tried", lack);
            Err(TRIED.to_string())
        } else {
            let went = match (lack, run) {
                (None, Ok(run)) => start::start(&run.run, &run.with),
                (why, _) => Err(why.unwrap_or(UNKNOWN).into()),
            };
            let is_handed = run.as_ref().is_ok_and(|run| run.is_handed);
            let came = match went {
                Ok(()) if is_handed => HANDED,
                Ok(()) => STARTED,
                Err(_) => "failed",
            };
            self.note(asked, came, went.as_ref().err().map(String::as_str));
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

    fn note(&self, asked: &Asked, came: &str, say: Option<&str>) {
        let now = clock::millis();
        let mut one = json!({ "at": now, "program": asked.id, "came": came });
        let title = asked.title.as_deref();
        for (key, text) in [("title", title), ("display", asked.display), ("say", say)] {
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
            if !is_start(came) && all.iter().any(is_same) {
                return;
            }
            // A display can ask for any game, so those it didn't get are one line for each reason: the last of them.
            if is_game_refused(&one) {
                all.retain(|old| {
                    !is_game_refused(old)
                        || old["came"] != one["came"]
                        || old["display"] != one["display"]
                });
            }
            all.insert(0, one);
            while all.len() > MOST {
                // What was started stays longest. The newest line is always seen.
                let mut refused = all.iter();
                let refused = refused.rposition(|old| !old["came"].as_str().is_some_and(is_start));
                let goes = refused.filter(|at| *at > 0);
                all.remove(goes.unwrap_or(all.len() - 1));
            }
            let written = serde_json::to_vec_pretty(all).unwrap_or_default();
            // In a folder that can't be written to it is known until the server ends.
            let _ = self.store.write_own_file(LOG, &written);
        });
    }
}
