//! Putting our lines into the settings of the agents, and taking them out again. What a file was like before is written down first, so
//! that what comes out later is what was there, also after a stop in between or a new version of Sidegrid.
use super::file::{self, CHANGED, NOT_READ, Settings};
use super::lines::{self, ANYBODY, Added, LINE_IN_1X, Line, Start};
use super::of_1x;
use super::text::Empty;
use crate::pc::private_file;
use crate::store::disk;
use crate::{clock, log};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sidegrid_agent::Agent;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// `state/agents.json`.
#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    pub on: bool,
    /// Claude's limits are asked for directly. Never without the first.
    pub limits: bool,
    /// The same for Codex'.
    pub codex_limits: bool,
    /// The files that have something of ours, by the id of the agent.
    files: BTreeMap<Agent, Written>,
    /// Where the lines of 1.x were taken out: the name of the copy from before that.
    from_1x: BTreeMap<Agent, String>,
}

impl Kept {
    pub fn limits_of(&mut self, agent: Agent) -> &mut bool {
        match agent {
            Agent::Claude => &mut self.limits,
            Agent::Codex => &mut self.codex_limits,
        }
    }

    /// Whose limits are asked for directly.
    pub fn asked(&self) -> Vec<Agent> {
        let all = [
            (Agent::Claude, self.limits),
            (Agent::Codex, self.codex_limits),
        ];
        all.into_iter()
            .filter_map(|(agent, on)| on.then_some(agent))
            .collect()
    }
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
/// Before the name of a copy from which the lines of 1.x were taken out. They are counted apart, so no later one pushes them out.
const FROM_1X: &str = "from-1x-";
/// A file that we make has its brackets on lines of their own.
const NEW: &str = "{\n}\n";

pub const NO_HOME: &str =
    "Sidegrid runs with a data folder of its own here, so it leaves the agents of this PC alone.";
const OLDER: &str = "What Sidegrid wrote in this file is from another version, or was changed. Switch it on again to write it anew.";
const STILL: &str = "Lines of Sidegrid are still in this file. They do nothing now.";

const OF_PREVIEW: &str =
    "Sidegrid Preview has its lines in this file. They go when these are written.";

const LIKE_1X: &str = "A line in it looks like one of InfoPanel Studio's, but isn't as InfoPanel Studio wrote it, so it stays as it is. If you don't know it, look at the file in an editor.";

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
    /// What 1.x has in it, and what taking over from it does.
    pub old: Option<Old>,
    /// The copy from before 1.x's lines were taken out.
    pub copy: Option<Copy>,
    /// Stands for all that is in the file, so that it is known when that isn't what was shown any more.
    pub print: String,
}

/// A file as it was before the lines of 1.x went.
pub struct Copy {
    pub file: PathBuf,
    /// What those lines start isn't on this PC any more, so there is nothing to go back to.
    pub is_gone: bool,
}

/// Taking over from 1.x, in one file.
pub struct Old {
    pub goes: Vec<Line>,
    pub comes: Vec<Line>,
    pub is_gone: bool,
    pub own: Option<String>,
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
    old: Option<MadeOver>,
}

/// The same without what 1.x wrote, when there is something of it.
struct MadeOver {
    taken: of_1x::Taken,
    added: Added,
}

fn print(bytes: Option<&[u8]>) -> String {
    let print = |bytes| disk::hex(&Sha256::digest(bytes));
    bytes.map_or_else(String::new, print)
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

    fn make(&self, home: &Path, agent: Agent, kept: &Kept) -> Result<Option<Made>, String> {
        let Some(settings) = file::read(home, agent)? else {
            return Ok(None);
        };
        let empty = kept.files.get(&agent).map(|w| w.empty.clone());
        let empty = empty.unwrap_or_default();
        let text = settings.text().unwrap_or(NEW);
        let make = |text: &str| lines::with(agent, text, &empty, &self.start);
        let (added, had) = make(text).ok_or(NOT_READ)?;
        // 1.x's first: it can have our line in its own, but never the other way round.
        let old = match of_1x::without(text, &empty) {
            Some(taken) => {
                let swapped = of_1x::swapped(text, &empty, &self.start.line(None));
                let (added, _) = swapped.and_then(|text| make(&text)).ok_or(NOT_READ)?;
                Some(MadeOver { taken, added })
            }
            None => None,
        };
        Ok(Some(Made {
            settings,
            had,
            added,
            old,
        }))
    }

    pub fn look(&self, agent: Agent, kept: &Kept) -> Seen {
        let mut seen = Seen {
            agent,
            file: self.home.as_ref().map(|home| file::place(home, agent)),
            is: Is::Missing,
            say: None,
            lines: Vec::new(),
            old: None,
            copy: self.copy_from_1x(agent, kept),
            print: String::new(),
        };
        let made = match &self.home {
            None => Err(NO_HOME.to_string()),
            Some(home) => self.make(home, agent, kept),
        };
        let (is, say) = match made {
            Err(say) => (Is::Closed, Some(say)),
            Ok(None) => (Is::Missing, None),
            Ok(Some(made)) => {
                seen.lines = made.added.lines.clone();
                let text = made.settings.text().unwrap_or_default();
                let is_same = || self.is_same(text, &made.added.text);
                seen.print = print(made.settings.bytes());
                let like = |text: &str| of_1x::is_like_it(text).then_some(LIKE_1X);
                let (is, say) = match (made.had, kept.on) {
                    (false, _) if lines::is_in_1x(text, &self.mine()) => {
                        (Is::Other, Some(LINE_IN_1X))
                    }
                    (false, _) => (Is::Without, made.added.note),
                    (true, false) if self.start.is_only_before(text) => {
                        (Is::Without, Some(OF_PREVIEW))
                    }
                    (true, false) => (Is::Other, Some(STILL)),
                    (true, true) if is_same() => (Is::With, made.added.note),
                    (true, true) => (Is::Other, Some(OLDER)),
                };
                let (is, say) = match made.old {
                    None => (is, say.or_else(|| like(text))),
                    Some(MadeOver { taken, added }) => {
                        // They are there, so there is no going back to them.
                        seen.copy = None;
                        // What is still so after it.
                        let say = added.note.or_else(|| like(&taken.text));
                        seen.old = Some(Old {
                            goes: taken.lines,
                            comes: added.lines,
                            is_gone: taken.is_gone,
                            own: taken.own,
                        });
                        (is, say)
                    }
                };
                let goes = lines::beside_ours(text, &self.mine()).map(|set| {
                    format!("There was no line below Claude Code's prompt before ours, so statusLine goes when our lines are taken out, and this with it: {set}.")
                });
                let say: Vec<_> = say.map(str::to_string).into_iter().chain(goes).collect();
                (is, (!say.is_empty()).then(|| say.join(" ")))
            }
        };
        (seen.is, seen.say) = (is, say);
        seen
    }

    fn is_same(&self, a: &str, b: &str) -> bool {
        lines::ours(a, &self.mine()) == lines::ours(b, &self.mine())
    }

    fn copy_from_1x(&self, agent: Agent, kept: &Kept) -> Option<Copy> {
        let file = self.start.data.join(BEFORE).join(kept.from_1x.get(&agent)?);
        let text = std::fs::read_to_string(&file).ok()?;
        let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
        let taken = of_1x::without(text, &Empty::new());
        Some(Copy {
            file,
            is_gone: taken.is_some_and(|taken| taken.is_gone),
        })
    }

    /// The folder with the copies, when there are any.
    pub fn copies(&self) -> Option<PathBuf> {
        let folder = self.start.data.join(BEFORE);
        let mut all = std::fs::read_dir(&folder).ok()?;
        all.next().is_some().then_some(folder)
    }

    /// Puts our lines in the file that was shown. Those that are there already are left as they are. `instead`: what 1.x has in it goes.
    pub fn put_in(
        &self,
        seen: &Seen,
        instead: bool,
        kept: &mut Kept,
        save: Save,
        data: &Path,
    ) -> Result<(), String> {
        let (agent, home) = (seen.agent, self.home.as_ref().ok_or(NO_HOME)?);
        let Some(made) = self.make(home, agent, kept)? else {
            return Ok(());
        };
        if print(made.settings.bytes()) != seen.print {
            return Err(CHANGED.into());
        }
        let old = made.old.filter(|_| instead);
        let text = match &old {
            Some(old) => Some(old.taken.text.as_str()),
            None => made.settings.text(),
        };
        let is_there = || made.had && self.is_same(text.unwrap_or_default(), &made.added.text);
        if old.is_none() && is_there() {
            return Ok(());
        }
        let before = kept.files.get(&agent).filter(|_| made.had);
        let written = Written {
            made: before.map_or_else(|| is_made(text), |w| w.made),
            empty: Empty::new(),
        };
        let is_from_1x = old.is_some();
        let added = old.map_or(made.added, |old| old.added);
        let kind = if is_from_1x { FROM_1X } else { "" };
        let copy = copy(
            data,
            &format!("{kind}{}", agent.id()),
            made.settings.bytes(),
            kept.from_1x.get(&agent),
        )?;
        let empty = added.empty;
        kept.files.insert(agent, Written { empty, ..written });
        if let Some(copy) = copy.filter(|_| is_from_1x) {
            kept.from_1x.insert(agent, copy);
        }
        save(kept)?;
        made.settings.write(&added.text)?;
        log::say(&format!("the settings of {} have our lines", agent.title()));
        if is_from_1x {
            log::say(&format!("those of 1.x are out of {}", agent.title()));
        }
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
                copy(data, agent.id(), settings.bytes(), None)?;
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

/// Keeps the file as it is now in the data folder, and tells the name of that. Without that nothing is written. Of the older ones only some
/// stay, whatever the clock says: never without this one, and the one that is `named` as the way back.
fn copy(
    data: &Path,
    kind: &str,
    bytes: Option<&[u8]>,
    named: Option<&String>,
) -> Result<Option<String>, String> {
    let Some(bytes) = bytes else {
        return Ok(None);
    };
    let folder = data.join(BEFORE);
    let front = format!("{kind}-");
    let no = |_| "No copy of the settings could be made, so nothing was changed.".to_string();
    if disk::has_link(data, &folder) {
        return Err(no(()));
    }
    std::fs::create_dir_all(&folder).map_err(|_| no(()))?;
    let stamp = format!("{front}{}", clock::stamp(clock::now()));
    let made = (1..100).find_map(|n| {
        let name = format!("{stamp}-{n:02}.json");
        let file = folder.join(&name);
        match private_file::create(&file, bytes) {
            Err(_) if !disk::is_missing(&file) => None,
            made => Some(made.map(|()| name)),
        }
    });
    let made = made.and_then(Result::ok).ok_or_else(|| no(()))?;
    let all = disk::names(data, &folder).unwrap_or_default();
    let own: Vec<_> = all.iter().filter(|name| name.starts_with(&front)).collect();
    let too_many = own.len().saturating_sub(COPIES);
    let may_go = own
        .into_iter()
        .filter(|name| **name != made && Some(*name) != named);
    for old in may_go.take(too_many) {
        let _ = disk::remove(data, &folder.join(old));
    }
    Ok(Some(made))
}
