//! Putting our lines into the settings of the agents, and taking them out again. What a file was like before is written down first, so
//! that what comes out later is what was there, also after a stop in between or a new version of Sidegrid.
use super::file::{self, NOT_READ, Settings};
use super::lines::{self, ANYBODY, Added, LINE_IN_1X, Line, Start};
use super::text::Empty;
use crate::pc::private_file;
use crate::store::disk;
use crate::{clock, log};
use serde::{Deserialize, Serialize};
use sidegrid_agent::Agent;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// `state/agents.json`.
#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    pub on: bool,
    /// Claude's limits are asked for directly. Never without the other.
    pub limits: bool,
    /// The files that have something of ours, by the id of the agent.
    files: BTreeMap<Agent, Written>,
}

/// What a file was like before we wrote in it.
#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(default)]
struct Written {
    /// There was none.
    made: bool,
    empty: Empty,
}

pub const NAME: &str = "agents.json";
/// Where a copy of each file goes before it is changed. Settings can have keys in them, so these are for this user only, and in no backup
/// of Sidegrid.
const BEFORE: &str = "agents-before";
const COPIES: usize = 5;
/// A file that we make has its brackets on lines of their own.
const NEW: &str = "{\n}\n";

pub const NO_HOME: &str =
    "Sidegrid runs with a data folder of its own here, so it leaves the agents of this PC alone.";
const OLDER: &str = "What Sidegrid wrote in this file is from another version, or was changed. Switch it on again to write it anew.";
const STILL: &str = "Lines of Sidegrid are still in this file. They do nothing now.";

/// How a file is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Is {
    /// The agent isn't on this PC.
    Missing,
    /// Our lines can't be put in.
    Closed,
    Without,
    With,
    /// What is in it isn't what would be written now.
    Other,
}

pub struct Seen {
    pub agent: Agent,
    pub file: Option<PathBuf>,
    pub is: Is,
    /// What there is to say about it.
    pub say: Option<String>,
    pub lines: Vec<Line>,
}

pub struct Switch {
    /// The user's folder. None: none was given, and then nothing is read and nothing is written.
    pub home: Option<PathBuf>,
    pub start: Start,
}

/// Writes what is kept down.
pub type Save<'a> = &'a dyn Fn(&Kept) -> Result<(), String>;

/// A file with what would be in it.
struct Made {
    settings: Settings,
    had: bool,
    added: Added,
}

/// Whether there is nothing in a file but its brackets.
fn is_bare(text: &str) -> bool {
    text.chars().all(|c| "{}".contains(c) || c.is_whitespace())
}

/// Whether another Sidegrid made this file, or there is none.
fn is_made(text: Option<&str>) -> bool {
    text.is_none_or(|text| {
        let left = lines::without(text, &Empty::new(), ANYBODY);
        left.is_some_and(|(left, had)| had && is_bare(&left))
    })
}

impl Switch {
    /// Of all lines that start our program, those of this server.
    fn mine(&self) -> impl Fn(&str) -> bool {
        |data| self.start.is_mine(data)
    }

    fn make(&self, home: &Path, agent: Agent, kept: &Kept) -> Result<Option<Made>, &'static str> {
        let Some(settings) = file::read(home, agent)? else {
            return Ok(None);
        };
        let empty = kept.files.get(&agent).map(|w| w.empty.clone());
        let text = settings.text().unwrap_or(NEW);
        let found = lines::without(text, &empty.unwrap_or_default(), &self.mine());
        let (before, had) = found.ok_or(NOT_READ)?;
        let added = lines::with(agent, &before, &self.start).ok_or(NOT_READ)?;
        Ok(Some(Made {
            settings,
            had,
            added,
        }))
    }

    pub fn look(&self, agent: Agent, kept: &Kept) -> Seen {
        let mut seen = Seen {
            agent,
            file: self.home.as_ref().map(|home| file::place(home, agent)),
            is: Is::Missing,
            say: None,
            lines: Vec::new(),
        };
        let made = match &self.home {
            None => Err(NO_HOME),
            Some(home) => self.make(home, agent, kept),
        };
        let (is, say) = match made {
            Err(say) => (Is::Closed, Some(say)),
            Ok(None) => (Is::Missing, None),
            Ok(Some(made)) => {
                seen.lines = made.added.lines.clone();
                let text = made.settings.text().unwrap_or_default();
                let is_same = || self.is_same(text, &made.added.text);
                match (made.had, kept.on) {
                    (false, _) if lines::is_in_1x(text, &self.mine()) => {
                        (Is::Other, Some(LINE_IN_1X))
                    }
                    (false, _) => (Is::Without, made.added.note),
                    (true, false) => (Is::Other, Some(STILL)),
                    (true, true) if is_same() => (Is::With, made.added.note),
                    (true, true) => (Is::Other, Some(OLDER)),
                }
            }
        };
        (seen.is, seen.say) = (is, say.map(str::to_string));
        seen
    }

    fn is_same(&self, a: &str, b: &str) -> bool {
        lines::ours(a, &self.mine()) == lines::ours(b, &self.mine())
    }

    /// Puts our lines in. Those that are there already are left as they are.
    pub fn put_in(
        &self,
        agent: Agent,
        kept: &mut Kept,
        save: Save,
        data: &Path,
    ) -> Result<(), String> {
        let home = self.home.as_ref().ok_or(NO_HOME)?;
        let Some(made) = self.make(home, agent, kept)? else {
            return Ok(());
        };
        let text = made.settings.text();
        if made.had && self.is_same(text.unwrap_or_default(), &made.added.text) {
            return Ok(());
        }
        let before = kept.files.get(&agent).filter(|_| made.had);
        let written = Written {
            made: before.map_or_else(|| is_made(text), |w| w.made),
            empty: made.added.empty,
        };
        kept.files.insert(agent, written);
        save(kept)?;
        copy(data, agent, made.settings.bytes())?;
        made.settings.write(&made.added.text)?;
        log::say(&format!("the settings of {} have our lines", agent.title()));
        Ok(())
    }

    /// Takes them out. What we know of the file is kept until that is done, which it isn't as long as 1.x has one in its own.
    pub fn take_out(
        &self,
        agent: Agent,
        kept: &mut Kept,
        save: Save,
        data: &Path,
    ) -> Result<(), String> {
        let home = self.home.as_ref().ok_or(NO_HOME)?;
        let settings = file::read(home, agent)?;
        if let Some((settings, text)) = settings.as_ref().and_then(|s| Some((s, s.text()?))) {
            let written = kept.files.get(&agent).cloned().unwrap_or_default();
            let found = lines::without(text, &written.empty, &self.mine());
            let is_named = text.to_lowercase().contains(lines::PROGRAM);
            let (before, had) = match found {
                Some(found) => found,
                None if is_named => return Err(NOT_READ.into()),
                None => (String::new(), false),
            };
            if had {
                copy(data, agent, settings.bytes())?;
                if written.made && is_bare(&before) {
                    settings.remove()?;
                } else {
                    settings.write(&before)?;
                }
                log::say(&format!(
                    "our lines are out of the settings of {}",
                    agent.title()
                ));
            }
            if lines::is_in_1x(text, &self.mine()) {
                return Err(LINE_IN_1X.into());
            }
        }
        if kept.files.remove(&agent).is_some() {
            save(kept)?;
        }
        Ok(())
    }
}

/// Keeps the file as it is now in the data folder. Without that nothing is written.
fn copy(data: &Path, agent: Agent, bytes: Option<&[u8]>) -> Result<(), String> {
    let Some(bytes) = bytes else {
        return Ok(());
    };
    let folder = data.join(BEFORE);
    let front = format!("{}-", agent.id());
    let no = |_| "No copy of the settings could be made, so nothing was changed.".to_string();
    if disk::has_link(data, &folder) {
        return Err(no(()));
    }
    std::fs::create_dir_all(&folder).map_err(|_| no(()))?;
    let stamp = format!("{front}{}", clock::stamp(clock::now()));
    let made = (1..100).find_map(|n| {
        let file = folder.join(format!("{stamp}-{n:02}.json"));
        match private_file::create(&file, bytes) {
            Err(_) if !disk::is_missing(&file) => None,
            made => Some(made),
        }
    });
    made.unwrap_or(Ok(())).map_err(|_| no(()))?;
    let all = disk::names(data, &folder).unwrap_or_default();
    let own: Vec<_> = all.iter().filter(|name| name.starts_with(&front)).collect();
    for old in own.iter().take(own.len().saturating_sub(COPIES)) {
        let _ = disk::remove(data, &folder.join(old));
    }
    Ok(())
}
