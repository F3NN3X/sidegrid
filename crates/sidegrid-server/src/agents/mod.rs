//! The coding agents: what is written into their settings, what the program that they start tells, and what somebody answers them on a
//! display. Off until somebody switches it on and has seen what is written where.
mod file;
mod lines;
mod log;
mod of_1x;
pub mod requests;
mod switch;
mod text;

pub use requests::{End, Over, Requests, Waiting};

use crate::came::Came;
use crate::store::{Store, disk};
use crate::values::Values;
use lines::Start;
use log::Answers;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sidegrid_agent::ask::Answered;
use sidegrid_agent::signed::{For, Key, proven, sign};
use sidegrid_agent::{Agent, Said, home, key, shell};
use sidegrid_sources::agents::{SAID, codex_program, login_file};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError, RwLock};
use switch::{Is, Kept, Seen, Switch};

const NO_PROGRAM: &str =
    "A part of Sidegrid that the agents start isn't there. Install Sidegrid again.";
const NOT_SAVED: &str =
    "This couldn't be saved, so nothing was written into the settings of the agents.";

pub struct Agents {
    store: Arc<Store>,
    values: Arc<Values>,
    switch: Switch,
    kept: Mutex<Kept>,
    /// What the program and we know each other by. None while it is switched off, and then nobody is it.
    key: RwLock<Option<Key>>,
    pub answers: Answers,
}

/// Why it wasn't switched.
#[derive(Debug)]
pub enum NotSwitched {
    /// What would be written is something else than what was shown.
    Changed,
    Why(String),
}

fn switch(root: &Path, before: Option<PathBuf>) -> Switch {
    let own = std::env::current_exe().unwrap_or_default();
    // A test runs the server from a folder of its own.
    let set = std::env::var_os("SIDEGRID_HOOK_PROGRAM").filter(|_| cfg!(debug_assertions));
    let beside = || own.with_file_name(lines::PROGRAM);
    Switch {
        home: home::home(),
        start: Start {
            program: set.map_or_else(beside, PathBuf::from),
            data: root.to_path_buf(),
            before,
            by_powershell: shell::bash().is_none(),
        },
    }
}

fn read(bytes: Option<Vec<u8>>) -> Kept {
    let kept = bytes.and_then(|b| serde_json::from_slice(&b).ok());
    kept.unwrap_or_default()
}

fn written(kept: &Kept) -> Vec<u8> {
    serde_json::to_vec_pretty(kept).unwrap_or_default()
}

impl Agents {
    pub fn open(store: Arc<Store>, values: Arc<Values>) -> Self {
        let kept = read(store.own_file(switch::NAME).ok().flatten());
        let agents = Self {
            switch: switch(store.root(), Came::read(store.root()).map(|came| came.from)),
            kept: Mutex::new(kept.clone()),
            store,
            values,
            key: RwLock::default(),
            answers: Answers::default(),
        };
        if kept.on && agents.begin(kept.asked()).is_err() {
            crate::log::say("the coding agents are switched on, but there is no key for them");
        }
        agents
    }

    /// Has a key for the program, and the source read.
    fn begin(&self, limits: Vec<Agent>) -> Result<(), String> {
        let Some(home) = self.switch.home.clone() else {
            return Ok(());
        };
        let there = self.store.own_file(key::NAME).ok().flatten();
        let key = match there.and_then(|sealed| key::open(&sealed)) {
            Some(key) => key,
            None => {
                let (key, sealed) = key::make().map_err(|_| NOT_SAVED)?;
                let done = self.store.write_own_file(key::NAME, &sealed);
                done.map_err(|_| NOT_SAVED)?;
                key
            }
        };
        *self.key.write().unwrap_or_else(PoisonError::into_inner) = Some(key);
        self.values.set_agents(Some(home), limits);
        Ok(())
    }

    fn end(&self) {
        *self.key.write().unwrap_or_else(PoisonError::into_inner) = None;
        self.values.set_agents(None, Vec::new());
        let _ = self.store.remove_own_file(key::NAME);
    }

    fn key(&self) -> Option<Key> {
        let key = self.key.read().unwrap_or_else(PoisonError::into_inner);
        key.clone()
    }

    /// What the program sends, when it is it that asks: the word that its answer is signed over.
    pub fn proven(&self, path: &str, proof: &str) -> Option<String> {
        let nonce = proven(&self.key()?, path, proof, crate::clock::millis())?;
        Some(nonce.to_string())
    }

    /// Passes on what an agent did.
    pub fn hear(&self, said: &Said) {
        if let Ok(Value::Object(said)) = serde_json::to_value(said) {
            // One that doesn't read now has nothing to show either.
            let _ = self.values.command("agents", SAID, said);
        }
    }

    /// That a display may answer, for the program to know that it is us who say so.
    pub fn wanted(&self, nonce: &str) -> Option<String> {
        Some(sign(&self.key()?, For::Wanted, &[nonce]))
    }

    /// What the program is told of a request. None: nothing, and the agent asks at the PC. `asked` stands for the request as it came: the
    /// program takes the answer only when that is what it sent.
    pub fn answered(&self, nonce: &str, asked: &str, id: &str, end: &End) -> Option<Answered> {
        let answer = match end {
            End::Allowed(_) => "allow",
            End::Denied(_) => "deny",
            End::Silent | End::Gone => return None,
        };
        let signature = sign(&self.key()?, For::Answer, &[nonce, asked, id, answer]);
        Some(Answered {
            id: id.to_string(),
            answer: answer.to_string(),
            signature,
        })
    }

    fn look(&self, kept: &Kept) -> Vec<Seen> {
        let look = |agent| self.switch.look(agent, kept);
        Agent::ALL.into_iter().map(look).collect()
    }

    /// As `WireAgents`. It reads files, so it is never called from a task. The settings of the agents are only among them while this is
    /// switched on, or when somebody asks to see the lines.
    pub fn view(&self, with_lines: bool) -> Value {
        let kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        if kept.on || with_lines {
            return self.told(&kept, &[]);
        }
        let answers = self.answers.all(&self.store);
        let mut view = json!({ "on": false, "answers": answers });
        self.with_limits(&mut view, &kept);
        self.with_copies(view)
    }

    /// Says where the copies of the settings are. They stay when this is switched off.
    fn with_copies(&self, mut view: Value) -> Value {
        if let Some(folder) = self.switch.copies() {
            view["copies"] = folder.to_string_lossy().into();
        }
        view
    }

    /// Whether the limits of each are asked for directly, how that goes, and which file is read or which program is started for it. Neither
    /// is touched here.
    fn with_limits(&self, view: &mut Value, kept: &Kept) {
        let asked = kept.asked();
        for (agent, name) in [(Agent::Claude, "limits"), (Agent::Codex, "codex")] {
            let on = asked.contains(&agent);
            let mut limits = json!({ "on": on });
            let file = self.switch.home.as_ref().and_then(|home| match agent {
                Agent::Claude => Some(login_file(home)),
                Agent::Codex => codex_program(home),
            });
            if let Some(file) = file {
                limits["file"] = file.to_string_lossy().into();
            }
            if let Some(say) = self.values.agent_said(agent).filter(|_| on) {
                limits["say"] = say.into();
            }
            view[name] = limits;
        }
    }

    /// Switches that for one of them. It goes with the rest when the agents are switched off, and doesn't come back by itself.
    pub fn turn_limits(&self, agent: Agent, on: bool) -> Result<Value, NotSwitched> {
        let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        let why = |why: &str| NotSwitched::Why(why.to_string());
        if on && !kept.on {
            return Err(why("Switch the coding agents on first."));
        }
        let was = std::mem::replace(kept.limits_of(agent), on);
        if !on {
            // Whatever comes of saving it, nothing is asked from here on.
            self.set_limits(&kept);
        }
        let done = self.store.write_own_file(switch::NAME, &written(&kept));
        if done.is_err() {
            *kept.limits_of(agent) = was && on;
            return Err(why(
                "This couldn't be saved. It is off until the next start.",
            ));
        }
        self.set_limits(&kept);
        Ok(self.told(&kept, &[]))
    }

    fn set_limits(&self, kept: &Kept) {
        let home = self.switch.home.clone().filter(|_| kept.on);
        self.values.set_agents(home, kept.asked());
    }

    fn told(&self, kept: &Kept, why: &[(Agent, String)]) -> Value {
        let all = self.look(kept);
        let seen = stands_for(&all);
        let file = |mut one: Seen| {
            if let Some((_, why)) = why.iter().find(|(agent, _)| *agent == one.agent) {
                one.say = Some(why.clone());
            }
            as_file(one)
        };
        let files: Vec<Value> = all.into_iter().map(file).collect();
        let mut view = json!({
            "on": kept.on, "seen": seen, "files": files, "answers": self.answers.all(&self.store),
        });
        self.with_limits(&mut view, kept);
        self.with_copies(view)
    }

    /// Switches it, and says how it is then. A file that couldn't be changed says why, and the rest goes on. `instead`: what 1.x wrote goes.
    pub fn turn(&self, on: bool, seen: Option<&str>, instead: bool) -> Result<Value, NotSwitched> {
        let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        let why = |why: &str| NotSwitched::Why(why.to_string());
        let save = |kept: &Kept| {
            let done = self.store.write_own_file(switch::NAME, &written(kept));
            done.map_err(|_| NOT_SAVED.to_string())
        };
        let all = if on { self.look(&kept) } else { Vec::new() };
        if on {
            if self.switch.home.is_none() {
                return Err(why(switch::NO_HOME));
            }
            if !self.switch.start.program.is_file() {
                return Err(why(NO_PROGRAM));
            }
            if seen != Some(&stands_for(&all)) {
                return Err(NotSwitched::Changed);
            }
        }
        let was = std::mem::replace(&mut kept.on, on);
        let limits = (kept.limits, kept.codex_limits);
        kept.limits &= on;
        kept.codex_limits &= on;
        if let Err(say) = save(&kept) {
            kept.on = was;
            (kept.limits, kept.codex_limits) = limits;
            return Err(NotSwitched::Why(say));
        }
        if on {
            if let Err(say) = self.begin(kept.asked()) {
                kept.on = was;
                let _ = save(&kept);
                return Err(NotSwitched::Why(say));
            }
        } else {
            // Before the files: whatever comes of those, nothing is read from here on.
            self.end();
        }
        let mut not_done = Vec::new();
        let root = self.store.root();
        for agent in Agent::ALL {
            let done = match all.iter().find(|one| one.agent == agent) {
                Some(shown) => self.switch.put_in(shown, instead, &mut kept, &save, root),
                None => self.switch.take_out(agent, &mut kept, &save, root),
            };
            not_done.extend(done.err().map(|why| (agent, why)));
        }
        Ok(self.told(&kept, &not_done))
    }
}

/// All files and lines that are shown, in a word, and all that is in those files besides.
fn stands_for(all: &[Seen]) -> String {
    let mut hash = Sha256::new();
    for one in all {
        hash.update(format!("{:?} {:?} {}\n", one.agent, one.file, one.print));
        let of_old = |old: &'_ switch::Old| [old.goes.clone(), old.comes.clone()].concat();
        let old = one.old.as_ref().map(of_old).unwrap_or_default();
        for line in one.lines.iter().chain(&old) {
            hash.update(format!("{}: {}\n", line.name, line.text));
        }
    }
    disk::hex(&hash.finalize()[..16])
}

fn as_file(one: Seen) -> Value {
    let line = |line: &lines::Line| json!({ "name": line.name, "text": line.text });
    let all = |lines: &[lines::Line]| lines.iter().map(line).collect::<Vec<_>>();
    let mut file = json!({
        "agent": one.agent, "title": one.agent.title(),
        "state": match one.is {
            Is::Missing => "missing",
            Is::Closed => "closed",
            Is::Without => "without",
            Is::With => "with",
            Is::Other => "other",
        },
        "lines": all(&one.lines),
    });
    if let Some(path) = one.file {
        file["file"] = path.to_string_lossy().into();
    }
    if let Some(old) = one.old {
        let (goes, comes) = (all(&old.goes), all(&old.comes));
        file["old"] = json!({ "goes": goes, "comes": comes, "gone": old.is_gone });
        if let Some(own) = old.own {
            file["old"]["own"] = own.into();
        }
    }
    if let Some(copy) = one.copy {
        file["copy"] = json!({ "file": copy.file.to_string_lossy(), "gone": copy.is_gone });
    }
    if let Some(say) = one.say {
        file["say"] = say.into();
    }
    file
}

/// Takes everything of ours out of the agents' settings, without a server: Sidegrid is about to be taken off this PC. What couldn't be
/// done, in sentences.
pub fn forget(root: &Path) -> Vec<String> {
    let file = root.join("state").join(switch::NAME);
    let mut kept = read(disk::read(root, &file).ok().flatten());
    kept.on = false;
    (kept.limits, kept.codex_limits) = (false, false);
    let save = |kept: &Kept| {
        let done = disk::write(root, &file, &written(kept));
        done.map_err(|e| format!("{} can't be written: {e}", file.display()))
    };
    // What the preview wrote goes with the preview.
    let switch = switch(root, None);
    let _ = disk::remove(root, &key::file(root));
    let mut not_done: Vec<String> = Vec::new();
    for agent in Agent::ALL {
        if let Err(why) = switch.take_out(agent, &mut kept, &save, root) {
            not_done.push(format!("{}: {why}", agent.title()));
        }
    }
    if !disk::is_missing(&file) {
        not_done.extend(save(&kept).err());
    }
    not_done
}
