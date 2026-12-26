//! How many tokens each day took, by model and project, counted from the agents' own records. Each file is read on from where the last
//! count ended, a line at a time, and nothing of it is kept but numbers and names.
use super::codex::Tokens;
use super::files::{self, File};
use super::tokens::Parts;
use super::{codex, tokens};
use jiff::civil::Date;
use jiff::tz::TimeZone;
use jiff::{Timestamp, ToSpan};
use sidegrid_agent::Agent;
use sidegrid_agent::event::model;
use sidegrid_agent::home::project;
use sidegrid_agent::numbers::Limit;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::hash::{BuildHasher, RandomState};
use std::io::{BufRead, BufReader, Read as _, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime};

/// So many days are shown, with today.
const DAYS: i64 = 30;
const WEEK: i64 = 7;
/// Files that were not written to for longer are not opened.
const OLDEST_DAY: i64 = 35;
const OLDEST: Duration = Duration::from_secs(OLDEST_DAY as u64 * 86_400);
/// The list of projects has the largest ones.
const PROJECTS: usize = 5;
const MODELS: usize = 8;
/// A line of a record can have a whole picture in it. A longer one is passed over.
const LONGEST: u64 = 32 * 1024 * 1024;

/// How far a file was read, and what was known there.
#[derive(Default)]
struct Read {
    to: u64,
    project: Option<String>,
    model: Option<String>,
    codex: Session,
}

/// A record of Codex up to a place in it.
#[derive(Default)]
struct Session {
    id: Option<String>,
    /// The tokens up to there.
    total: Parts,
    /// Stands for every count up to there.
    counts: u64,
    /// It can begin with what another record has, written once more: it goes on from another session, or was written anew.
    repeats: bool,
}

impl Session {
    /// A session that goes on from another one has the beginning of that too, with the times it was copied at.
    fn begins(&mut self, id: Option<String>, is_fork: bool) {
        let is_other = self.id.is_some() && id.is_some() && self.id != id;
        self.repeats |= is_fork || is_other;
        self.id = self.id.take().or(id);
    }
}

type Key = (Agent, Date, Option<String>, Option<String>);

pub struct Usage {
    home: PathBuf,
    zone: TimeZone,
    files: HashMap<PathBuf, Read>,
    /// By agent, day, model and project.
    counted: BTreeMap<Key, Parts>,
    /// What was counted for each answer: it can be there more than once, also in a session that was taken up again.
    answers: HashMap<u64, Parts>,
    /// Each count of Codex, with all that came before it in its record.
    counts: HashSet<u64>,
    hasher: RandomState,
    /// Of the last session of Codex that said them.
    limits: Option<(u64, Vec<Limit>)>,
    /// Which agents are here at all.
    are_here: [bool; 2],
    stop: Arc<AtomicBool>,
}

/// What is shown of one agent.
pub struct Sum {
    pub today: Parts,
    pub week: u64,
    /// When each day began, in ms, and its tokens.
    pub days: Vec<(i64, u64)>,
    pub models: Vec<(String, u64)>,
    pub projects: Vec<(String, u64)>,
}

pub fn today() -> Date {
    Timestamp::now().to_zoned(TimeZone::system()).date()
}

impl Usage {
    /// `stop` has a count that goes on end soon.
    pub fn new(home: &Path, stop: Arc<AtomicBool>) -> Self {
        Self {
            home: home.to_path_buf(),
            zone: TimeZone::system(),
            files: HashMap::new(),
            counted: BTreeMap::new(),
            answers: HashMap::new(),
            counts: HashSet::new(),
            hasher: RandomState::new(),
            limits: None,
            are_here: [false; 2],
            stop,
        }
    }

    pub fn codex_limits(&self) -> Option<(u64, Vec<Limit>)> {
        self.limits.clone()
    }

    /// Reads what is new in all records.
    pub fn count(&mut self) {
        let oldest = SystemTime::now().checked_sub(OLDEST);
        for (i, agent) in Agent::ALL.into_iter().enumerate() {
            let (folder, deep) = match agent {
                Agent::Claude => (".claude/projects", 4),
                Agent::Codex => (".codex/sessions", 3),
            };
            let folder = self.home.join(folder);
            self.are_here[i] = folder.is_dir();
            for file in files::within(&self.home, &folder, deep) {
                if self.stop.load(Ordering::Relaxed) {
                    return;
                }
                let is_record = file.path.extension().is_some_and(|e| e == "jsonl");
                if is_record && file.changed >= oldest {
                    self.read(agent, &file);
                }
            }
        }
        let first = today().saturating_sub(OLDEST_DAY.days());
        self.counted.retain(|(_, day, ..), _| *day >= first);
    }

    fn read(&mut self, agent: Agent, file: &File) {
        let mut read = self.files.remove(&file.path).unwrap_or_default();
        if file.size < read.to {
            // It was written anew. What was counted of it is known, so it isn't counted again.
            read.to = 0;
            read.codex = Session {
                repeats: true,
                ..Session::default()
            };
        }
        if file.size > read.to {
            let stop = Arc::clone(&self.stop);
            let from = read.to;
            let end = lines(&file.path, from, &stop, |line| match agent {
                Agent::Claude => self.claude(&mut read, line),
                Agent::Codex => self.codex(&mut read, line),
            });
            // One that can't be read now is read on the next time.
            read.to = end.unwrap_or(from);
        }
        self.files.insert(file.path.clone(), read);
    }

    fn add(&mut self, agent: Agent, at: Timestamp, read: &Read, tokens: Parts) {
        let day = at.to_zoned(self.zone.clone()).date();
        let key = (agent, day, read.model.clone(), read.project.clone());
        let counted = self.counted.entry(key).or_default();
        *counted = counted.and(tokens);
    }

    fn claude(&mut self, read: &mut Read, line: &[u8]) {
        let Some(answer) = tokens::may_have(line)
            .then(|| tokens::answer(line))
            .flatten()
        else {
            return;
        };
        if read.project.is_none() {
            read.project = answer.folder.as_deref().and_then(project);
        }
        read.model = answer.model.as_deref().and_then(model);
        // One that doesn't say which answer it is, is known by all that is in it.
        let id = match answer.request {
            Some(request) => self.hasher.hash_one(request),
            None => self.hasher.hash_one(line),
        };
        let before = self.answers.entry(id).or_default();
        let new = answer.tokens.without(*before);
        *before = answer.tokens.most(*before);
        if new.all() > 0 {
            self.add(Agent::Claude, answer.at, read, new);
        }
    }

    fn codex(&mut self, read: &mut Read, line: &[u8]) {
        let Some(told) = codex::may_have(line).then(|| codex::told(line)).flatten() else {
            return;
        };
        read.codex.begins(told.session, told.is_fork);
        if read.project.is_none() {
            read.project = told.folder.as_deref().and_then(project);
        }
        if let Some(name) = told.model.as_deref().and_then(model) {
            read.model = Some(name);
        }
        if let Some(limits) = told.limits.filter(|l| !l.is_empty()) {
            let at = told.at.as_millisecond().max(0) as u64;
            if self.limits.as_ref().is_none_or(|(before, _)| *before <= at) {
                self.limits = Some((at, limits));
            }
        }
        if let Some(total) = told.tokens {
            let new = self.new_of(&mut read.codex, total, told.last);
            if new.all() > 0 {
                self.add(Agent::Codex, told.at, read, new);
            }
        }
    }

    /// How many tokens a count has that weren't counted yet.
    fn new_of(&mut self, session: &mut Session, total: Tokens, last: Option<Tokens>) -> Parts {
        session.counts = self.hasher.hash_one((session.counts, total));
        let is_new = self.counts.insert(session.counts);
        let before = session.total;
        session.total = total.parts().most(before);
        if session.repeats && !is_new {
            return Parts::default();
        }
        let new = total.parts().without(before);
        // It can also begin with the sum of the other one, without how that came about.
        let last = last.filter(|_| session.repeats && before == Parts::default());
        let last = last.map(Tokens::parts);
        last.filter(|last| last.all() < new.all()).unwrap_or(new)
    }

    /// None when the agent has no records here.
    pub fn sum(&self, agent: Agent, today: Date) -> Option<Sum> {
        self.are_here[agent as usize].then_some(())?;
        let first = |days: i64| today.saturating_sub((days - 1).days());
        let own = self.counted.iter().filter(|((of, ..), _)| *of == agent);
        let mut by_day: BTreeMap<Date, Parts> = BTreeMap::new();
        let (mut models, mut projects) = (HashMap::new(), HashMap::new());
        for ((_, day, model, project), tokens) in own {
            let of_day = by_day.entry(*day).or_default();
            *of_day = of_day.and(*tokens);
            let tokens = tokens.all();
            if (first(WEEK)..=today).contains(day) {
                let name = |of: &Option<String>| of.clone().unwrap_or_else(|| "Other".into());
                more(models.entry(name(model)).or_default(), tokens);
                more(projects.entry(name(project)).or_default(), tokens);
            }
        }
        let of = |day: Date| by_day.get(&day).map_or(0, |parts| parts.all());
        let days = first(DAYS).series(1.day()).take_while(|day| *day <= today);
        let began = |day: Date| {
            let at = day.to_zoned(self.zone.clone()).ok()?;
            Some((at.timestamp().as_millisecond(), of(day)))
        };
        let week = first(WEEK).series(1.day()).take_while(|day| *day <= today);
        Some(Sum {
            today: by_day.get(&today).copied().unwrap_or_default(),
            week: week.map(of).fold(0, u64::saturating_add),
            days: days.filter_map(began).collect(),
            models: largest(models, MODELS),
            projects: largest(projects, PROJECTS),
        })
    }
}

fn more(sum: &mut u64, tokens: u64) {
    *sum = sum.saturating_add(tokens);
}

fn largest(all: HashMap<String, u64>, most: usize) -> Vec<(String, u64)> {
    let mut all: Vec<_> = all.into_iter().collect();
    all.sort_by(|(a, m), (b, n)| n.cmp(m).then_with(|| a.cmp(b)));
    all.truncate(most);
    all
}

/// Gives each whole line from there on, and where the last one ends. One that is still being written is left for the next time.
fn lines(
    file: &Path,
    from: u64,
    stop: &AtomicBool,
    mut each: impl FnMut(&[u8]),
) -> std::io::Result<u64> {
    let mut file = std::fs::File::open(file)?;
    file.seek(SeekFrom::Start(from))?;
    let mut file = BufReader::with_capacity(256 * 1024, file);
    let (mut line, mut to, mut is_rest) = (Vec::new(), from, false);
    while !stop.load(Ordering::Relaxed) {
        line.clear();
        let read = (&mut file).take(LONGEST).read_until(b'\n', &mut line)? as u64;
        let is_whole = line.ends_with(b"\n");
        if !is_whole && read < LONGEST {
            break;
        }
        to += read;
        if is_whole && !is_rest {
            each(&line);
        }
        is_rest = !is_whole;
    }
    Ok(to)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};
    use std::io::Write;

    struct Home(PathBuf);

    impl Home {
        fn new(name: &str) -> Self {
            let folder = format!("sidegrid-usage-{name}-{}", std::process::id());
            let folder = std::env::temp_dir().join(folder);
            let _ = std::fs::remove_dir_all(&folder);
            Self(folder)
        }

        fn write(&self, file: &str, lines: &[Value]) {
            let file = self.0.join(file);
            std::fs::create_dir_all(file.parent().expect("a folder")).expect("made");
            let open = std::fs::File::options()
                .create(true)
                .append(true)
                .open(file);
            let mut open = open.expect("open");
            for line in lines {
                writeln!(open, "{line}").expect("written");
            }
        }

        fn usage(&self) -> Usage {
            Usage::new(&self.0, Arc::default())
        }
    }

    impl Drop for Home {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// An answer that took ten times this many tokens, some days ago.
    fn claude(request: &str, days: i64, tokens: u64) -> Value {
        let at = Timestamp::now() - (days * 24).hours();
        json!({
            "type": "assistant", "timestamp": at.to_string(), "requestId": request, "cwd": "C:/code/garden",
            "message": { "model": "claude-opus-5-20260101", "content": [{ "text": "\"output_tokens\"" }], "usage": {
                "input_tokens": tokens, "output_tokens": tokens * 2, "cache_creation_input_tokens": tokens * 3,
                "cache_read_input_tokens": tokens * 4 } },
        })
    }

    #[test]
    fn each_answer_is_counted_once() {
        let home = Home::new("claude");
        let mut usage = home.usage();
        usage.count();
        assert!(usage.sum(Agent::Claude, today()).is_none(), "not here");
        // The first line of an answer comes before all of its tokens are known.
        let file = ".claude/projects/C--code-garden/a.jsonl";
        home.write(
            file,
            &[json!({ "type": "user", "message": "x" }), claude("1", 0, 1)],
        );
        home.write(
            file,
            &[claude("1", 0, 5), claude("1", 0, 5), claude("2", 3, 1)],
        );
        let again = ".claude/projects/C--code-garden/a/subagents/b.jsonl";
        home.write(again, &[claude("1", 0, 5), claude("3", 12, 2)]);
        usage.count();
        usage.count();
        let sum = usage.sum(Agent::Claude, today()).expect("here");
        assert_eq!((sum.today.all(), sum.week), (50, 60));
        let (input, output, cache) = (5, 10, 35);
        assert_eq!(
            sum.today,
            Parts {
                input,
                output,
                cache
            }
        );
        assert_eq!(sum.days.len(), 30);
        assert_eq!(sum.days.iter().map(|(_, tokens)| tokens).sum::<u64>(), 80);
        assert_eq!(sum.models, [("opus-5".into(), 60)]);
        assert_eq!(sum.projects, [("garden".into(), 60)]);
        home.write(file, &[claude("4", 0, 1)]);
        usage.count();
        let sum = usage.sum(Agent::Claude, today()).expect("here");
        assert_eq!(sum.today.all(), 60, "only what is new is read");
        // One without a name, in a record that is cut then.
        let nameless = |tokens: u64| {
            let mut one = claude("", 0, tokens);
            one.as_object_mut().expect("an object").remove("requestId");
            one
        };
        let (cut, kept) = (".claude/projects/C--code-garden/c.jsonl", nameless(2));
        home.write(cut, &[kept.clone(), claude("5", 0, 1), claude("6", 0, 1)]);
        usage.count();
        std::fs::remove_file(home.0.join(cut)).expect("removed");
        home.write(cut, &[kept]);
        usage.count();
        let sum = usage.sum(Agent::Claude, today()).expect("here");
        assert_eq!(sum.today.all(), 100, "nothing is counted again");
        let mut most = claude("7", 0, 1);
        most["message"]["usage"]["input_tokens"] = u64::MAX.into();
        home.write(cut, &[most, claude("8", 1, 1)]);
        usage.count();
        let sum = usage.sum(Agent::Claude, today()).expect("here");
        assert_eq!((sum.today.all(), sum.week), (u64::MAX, u64::MAX));
        assert_eq!(sum.days[28].1, 10, "what comes after it counts too");
    }

    #[test]
    fn a_session_of_codex_says_all_its_tokens_each_time() {
        let home = Home::new("codex");
        let line = |kind: &str, payload: Value| {
            let at = Timestamp::now().to_string();
            json!({ "timestamp": at, "type": kind, "payload": payload })
        };
        let count = |tokens: u64| {
            let total = json!({ "input_tokens": tokens, "cached_input_tokens": tokens, "output_tokens": 1 });
            let limit =
                json!({ "used_percent": 9, "window_minutes": 300, "resets_in_seconds": 60 });
            let last = json!({ "input_tokens": 5, "output_tokens": 0 });
            let info = json!({ "total_token_usage": total, "last_token_usage": last });
            let payload =
                json!({ "type": "token_count", "info": info, "rate_limits": { "primary": limit } });
            line("event_msg", payload)
        };
        home.write(
            ".codex/sessions/2026/01/31/rollout-a.jsonl",
            &[
                line(
                    "session_meta",
                    json!({ "cwd": "/code/garden", "instructions": "x" }),
                ),
                line(
                    "turn_context",
                    json!({ "cwd": "/code/garden/src", "model": "gpt-6" }),
                ),
                count(10),
                count(30),
            ],
        );
        let mut usage = home.usage();
        usage.count();
        let sum = usage.sum(Agent::Codex, today()).expect("here");
        assert_eq!(
            (sum.today.all(), sum.projects),
            (31, vec![("garden".into(), 31)])
        );
        let parts = (sum.today.input, sum.today.output, sum.today.cache);
        assert_eq!(parts, (0, 1, 30));
        assert_eq!(sum.models, [("gpt-6".into(), 31)]);
        // Two that go on from it: one has all of it once more, at other times, and one only its sum.
        let fork = |id: &str| {
            line(
                "session_meta",
                json!({ "id": id, "forked_from_id": "a", "cwd": "/code/garden" }),
            )
        };
        let copied = [fork("b"), count(10), count(30), count(40)];
        home.write(".codex/sessions/2026/01/31/rollout-b.jsonl", &copied);
        let referred = [fork("c"), count(34)];
        home.write(".codex/sessions/2026/01/31/rollout-c.jsonl", &referred);
        usage.count();
        let sum = usage.sum(Agent::Codex, today()).expect("here");
        assert_eq!(sum.today.all(), 31 + 10 + 5, "only what is new in them");
        let (_, limits) = usage.codex_limits().expect("said");
        assert_eq!((limits[0].name.as_str(), limits[0].used), ("5 hours", 9.0));
    }
}
