//! What is known now: the values the sources publish, held once, with what each one is. The sources are given [`Values`] as their
//! host, and the live connections take what is new from it.
pub mod about;
pub mod commands;
mod held;
mod kept;
pub mod known;
pub mod message;
mod named;
mod pasts;
pub mod pattern;
mod pictures;
pub mod plugins;
mod rows;
pub mod run;
mod sized;
#[cfg(test)]
mod tests;
mod units;

use crate::agents::Requests;
use crate::clock;
use crate::connections::Saved;
use crate::displays::may::May;
use crate::history::History;
use crate::live::Connections;
use crate::log;
use crate::store::{Place, Store, WIDTHS};
use about::{About, OF_PROGRAM};
use held::{Held, Slot, Told};
use message::Listener;
pub use named::read_with_others;
use pattern::{Asked, Pattern};
use pictures::{Picture, Pictures};
use plugins::OfPlugins;
use serde_json::{Value, json};
use sidegrid_formats::embedded_sources;
use sidegrid_formats::names::is_microphone;
use sidegrid_logic::Called;
use sidegrid_sources::{
    Connection, Described, Host, Notice, PictureFile, Reading, Secret, Source, State, Token,
    Unread, other_pcs,
};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime};
use tokio::sync::{Mutex as Taken, mpsc, watch};

/// What the server itself says, as a source of its own.
const APP: &str = "app";
const FILLS: &[&str] = &["services", "alerts", "programs", "scenes", "app"];
/// So many notifications can wait for the alerts to look at them.
const NOTICES: usize = 32;
/// A line that a source writes in the log is never longer.
const LONGEST_LINE: usize = 300;
/// What a source stops with when what it reads isn't on this PC, or doesn't run.
const NOT_THERE: [&str; 2] = ["not-found", "not-running"];

const FULL_OF_ROWS: &str = "A list has more rows than Sidegrid can keep history for, so some rows have none. Everything else works as usual.";
const FULL: &str = "Your sources give more values than Sidegrid can hold, so the newest ones are left out. To make room, remove connections you don't need in Data sources.";

/// What reads values all the time, without a page.
#[derive(Debug, Clone, Copy, Default)]
pub enum Stands {
    /// The rules, the alerts and the islands.
    #[default]
    Logic,
    /// The scenes that begin by themselves.
    Scenes,
}

pub struct Values {
    held: Mutex<Held>,
    about: Arc<About>,
    /// Every source that runs, with the source.json files it fills.
    readers: Vec<(&'static str, &'static [&'static str])>,
    of_plugins: Mutex<OfPlugins>,
    /// The plugins were looked at since the start.
    knows_plugins: AtomicBool,
    described: Mutex<HashMap<String, Arc<Vec<Described>>>>,
    pictures: Pictures,
    /// Those that are files, made as wide as they are drawn.
    pub sized: sized::Sized,
    settings: Mutex<Arc<Value>>,
    /// The file they were read from: when it was written, and how large it is.
    settings_file: Mutex<Option<(SystemTime, u64)>>,
    store: Arc<Store>,
    history: Arc<History>,
    pub connections: Connections,
    /// What the coding agents ask now.
    pub asks: Arc<Requests>,
    /// The user's folder, once the coding agents are switched on.
    agents: Mutex<Option<PathBuf>>,
    /// The Codex that is started to ask it for its limits, once that is switched on.
    codex: Mutex<Option<PathBuf>>,
    /// Why there are none of those now.
    codex_said: Mutex<Option<String>>,
    /// What the user connected, for the sources that need it.
    pub saved: Arc<Saved>,
    /// Held while what a source keeps is written or taken away.
    keeping: Mutex<()>,
    /// The sources that stopped and have not answered since, and how many have answered again.
    away: Mutex<(HashSet<String>, u32)>,
    /// Told when a value or a state is another one, and apart from that when a meter is.
    pub slow: watch::Sender<()>,
    pub fast: watch::Sender<()>,
    /// The names that each of [`Stands`] reads. They are wanted also when no page is open.
    standing: Mutex<[Arc<Asked>; 2]>,
    commands: commands::Commands,
    notices: mpsc::Sender<Notice>,
    /// Taken by whoever looks at them.
    pub new_notices: Arc<Taken<mpsc::Receiver<Notice>>>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Values {
    pub fn new(store: Arc<Store>, history: Arc<History>, sources: &[Arc<dyn Source>]) -> Arc<Self> {
        let about = Arc::new(About::default());
        let mut readers: Vec<_> = sources.iter().map(|s| (s.id(), s.declares())).collect();
        readers.push((APP, FILLS));
        let ids: Vec<_> = readers.iter().map(|(id, _)| *id).collect();
        let (notices, new_notices) = mpsc::channel(NOTICES);
        let values = Arc::new(Self {
            held: Mutex::new(Held::new(Arc::clone(&about), &ids, Instant::now())),
            about,
            readers,
            of_plugins: Mutex::default(),
            knows_plugins: AtomicBool::default(),
            described: Mutex::default(),
            pictures: Pictures::default(),
            sized: sized::Sized::default(),
            settings: Mutex::default(),
            settings_file: Mutex::default(),
            saved: Arc::new(Saved::new(Arc::clone(&store))),
            keeping: Mutex::default(),
            away: Mutex::default(),
            store,
            history,
            connections: Connections::default(),
            asks: Arc::default(),
            agents: Mutex::default(),
            codex: Mutex::default(),
            codex_said: Mutex::default(),
            slow: watch::Sender::new(()),
            fast: watch::Sender::new(()),
            standing: Mutex::default(),
            commands: commands::Commands::default(),
            notices,
            new_notices: Arc::new(Taken::new(new_notices)),
        });
        values.read_settings();
        values.state(APP, State::Ok { note: None });
        // It counts from 0, so that the first return is a change too.
        values.publish(APP, vec![Reading::new("source.returns", 0)]);
        values
    }

    /// Changes what is held, and passes on what came of it.
    fn change(&self, change: impl FnOnce(&mut Held, Instant) -> Told) {
        let mut held = lock(&self.held);
        let (was_full, had_all) = (held.is_full, !held.pasts.is_full());
        let told = change(&mut held, Instant::now());
        let (is_full, has_all) = (held.is_full, !held.pasts.is_full());
        // Still in the lock, so the history gets everything in the order of time.
        if !told.keep.is_empty() {
            self.history.record(clock::millis(), &told.keep);
        }
        drop(held);
        if is_full && !was_full {
            log::say(FULL);
            self.store.note("values", Some(FULL));
        }
        if has_all != had_all {
            let note = (!has_all).then_some(FULL_OF_ROWS);
            self.store.note("history-rows", note);
        }
        if told.slow {
            self.slow.send_replace(());
        }
        if told.fast {
            self.fast.send_replace(());
        }
    }

    /// Empties what is too old. To be called often: that is how fast an old value goes.
    pub fn age(&self) {
        self.change(Held::age);
    }

    /// Has the names go that are empty and that no page asks for. To be called now and then.
    pub fn let_go(&self) {
        let mut pages = self.connections.asked();
        pages.extend(lock(&self.standing).iter().cloned());
        let mut held = lock(&self.held);
        held.let_go(Instant::now(), |name| pages.iter().any(|p| p.fits(name)));
        if !held.is_full {
            self.store.note("values", None);
        }
    }

    /// Reads the settings again when their file is another one. It can wait for the disk.
    pub fn read_settings(&self) {
        let file = std::fs::metadata(self.store.root().join("state/settings.json"));
        let file = file.and_then(|f| Ok((f.modified()?, f.len()))).ok();
        let mut read = lock(&self.settings_file);
        if file.is_some() && *read == file {
            self.saved.forget_late();
            return;
        }
        let (settings, in_use) = self.store.settings(Duration::ZERO);
        *read = file.filter(|_| !in_use);
        let settings = serde_json::to_value(settings).unwrap_or_default();
        let before = std::mem::replace(&mut *lock(&self.settings), Arc::new(settings.clone()));
        if *before != settings {
            log::say_more(settings["debug"] == true);
            // The services say what the user calls each source.
            if before["sources"]["names"] != settings["sources"]["names"] {
                self.change(|held, now| self.again(held, Told::default(), now));
            }
            // The first time too: one may be left that was never chosen before the server ended.
            let chosen = |of: &Value| of["network"]["data"]["address"].clone();
            if before.is_null() || chosen(&before) != chosen(&settings) {
                self.saved.moved();
            }
            self.saved.changed();
        }
    }

    /// How numbers and times are written, as `WireUnits`.
    pub fn units(&self) -> Value {
        units::units(|key| self.setting(&format!("units.{key}")))
    }

    /// Whether the scripts of widgets and effects may run on displays. They may, until the user switches them off.
    pub fn may_run(&self) -> bool {
        self.setting("safety.scripts") != Some(Value::Bool(false))
    }

    /// Looks at everything there is now, with the time it is.
    pub fn look<T>(&self, look: impl FnOnce(&Held, u64, Instant) -> T) -> T {
        let held = lock(&self.held);
        look(&held, clock::millis(), Instant::now())
    }

    /// Has the coding agents read, with the user's folder, or not any more; and this Codex asked for its limits.
    pub fn set_agents(&self, home: Option<PathBuf>, codex: Option<PathBuf>) {
        let codex = codex.filter(|_| home.is_some());
        if codex.is_none() {
            // What was said doesn't come back with it.
            *lock(&self.codex_said) = None;
        }
        *lock(&self.codex) = codex;
        *lock(&self.agents) = home;
        self.saved.changed();
    }

    /// Why there are no limits now, though Codex is asked for them.
    pub fn codex_said(&self) -> Option<String> {
        lock(&self.codex_said).clone()
    }

    /// Has the sources read these all the time.
    pub fn stand(&self, by: Stands, names: Vec<Pattern>) {
        lock(&self.standing)[by as usize] = Arc::new(names.into());
    }

    /// How each source is doing.
    pub fn states(&self) -> Vec<(Arc<str>, State)> {
        self.look(|held, _, _| {
            let all = held.states(0);
            all.map(|(id, s)| (Arc::clone(id), s.clone())).collect()
        })
    }

    /// The source that runs here and reads this value.
    pub fn reader_of(&self, name: &str) -> Option<String> {
        if name.starts_with("pkg.") {
            return self.reader_of_plugin(name);
        }
        let source = about::source_of(name)?;
        let found = self
            .readers
            .iter()
            .find(|(_, fills)| fills.contains(&source));
        found.map(|(id, _)| id.to_string())
    }

    /// The alerts that are open now, and the newest there were, as values of their own.
    pub fn alerts(&self, open: Vec<Value>, were: Vec<Value>) {
        let all = [("alerts", open), ("alerts.history", were)];
        self.publish(APP, all.map(|(name, rows)| Reading::new(name, rows)).into());
    }

    /// The scenes there are and how each is going, as a value of their own.
    pub fn scenes(&self, rows: Vec<Value>) {
        self.publish(APP, vec![Reading::new("scenes.list", rows)]);
    }

    /// The value that says how high this one goes, where another one does.
    pub fn top(&self, name: &str) -> Option<String> {
        let top = self.about.traits(name).top?;
        // A plugin has it by its own name for it.
        let Some(own) = top.strip_prefix("this.") else {
            return Some(top);
        };
        Some(format!("{}.{own}", about::named(name)?.source))
    }

    /// The base unit of a value, or of a field of one of a list by its key.
    pub fn unit(&self, name: &str) -> Option<String> {
        let own = self.about.traits(name).unit;
        let field = || {
            let (list, _, field) = known::row_of(name)?;
            self.about.traits(list).units.get(field).cloned()
        };
        let made = || {
            let described = lock(&self.described);
            let mut made = described.values().flat_map(|all| all.iter());
            made.find(|d| d.name == name)?.unit.map(str::to_string)
        };
        own.or_else(field).or_else(made)
    }

    /// What people call these, by their names. One of a row is called as its row is, and then what it is of that, as `calledIn` in names.ts
    /// has it.
    pub fn called(&self, names: &[String]) -> HashMap<String, Called> {
        let own = self.names_at("names");
        let one = |name: &String| {
            let text = |text: &str| Some(text.to_string());
            let words = self.about.traits(name).words;
            let mut called = Called {
                label: words.label.clone(),
                short: words.short.clone(),
                icon: words.icon.clone(),
            };
            if let Some(own) = own.get(name).and_then(Value::as_str) {
                (called.label, called.short) = (text(own), None);
            } else if called.label.is_none() {
                let described = lock(&self.described);
                let mut made = described.values().flat_map(|all| all.iter());
                called.label = made.find(|d| d.name == *name).map(|d| d.label.clone());
                called.label = called.label.or_else(|| text(about::named(name)?.path));
            }
            if let Some((list, key, field)) =
                known::row_of(name).filter(|_| !self.about.declares(name))
            {
                let list = self.about.traits(list).words;
                if let Some(words) = list.fields.get(field) {
                    let row = self.look(|held, _, _| known::row_name(held, name));
                    let spoken = |name: &str| name.replace(['-', '.'], " ");
                    let of = words.label.clone().unwrap_or_else(|| match field {
                        "temp" => "temperature".into(),
                        "ip4" => "address".into(),
                        field => spoken(field),
                    });
                    let front = row.clone().unwrap_or_else(|| spoken(key));
                    called.label = Some(format!("{front}, {of}"));
                    called.short = row;
                    called.icon = words.icon.clone().or_else(|| list.icon.clone());
                }
            }
            (name.clone(), called)
        };
        names.iter().map(one).collect()
    }

    /// All of now for these names, as `WireLiveValues`. `may` is what a display may see.
    pub fn now(&self, names: Vec<Pattern>, may: Option<Arc<May>>) -> Vec<u8> {
        let mut news = self.look(|held, at, now| {
            let mut listener = Listener::default();
            if let Some(may) = may {
                listener.only(held, may);
            }
            listener.ask(held, Arc::new(names.into()));
            listener.all(held, at, now)
        });
        serde_json::to_vec(&news.values()).unwrap_or_default()
    }

    /// What every value is, as `WireValueList`.
    pub fn list(&self) -> Value {
        let described = lock(&self.described).clone();
        let there = |pattern: &str| {
            self.look(|held, _, _| {
                let names = held.slots().iter().map(|slot| &*slot.name);
                let names = names.filter(|name| about::fits(pattern, name));
                names.map(str::to_string).collect()
            })
        };
        let mut list = about::list(&self.readers, &described, there);
        let of_places = about::of_places(&self.readers, |source| {
            let all = self.saved.of(source).into_iter();
            all.map(|place| (place.id, place.title)).collect()
        });
        let of_pcs = self.saved.of(other_pcs::ID).into_iter();
        about::apart(&mut list, of_pcs.map(|pc| (pc.id, pc.title)).collect());
        for (sources, values) in [of_places, self.list_of_plugins()] {
            for (key, more) in [("sources", sources), ("values", values)] {
                if let Some(all) = list[key].as_array_mut() {
                    all.extend(more);
                }
            }
        }
        if let Some(all) = list["values"].as_array_mut() {
            self.call(all);
        }
        if let Some(all) = list["sources"].as_array_mut() {
            self.call_sources(all);
        }
        list
    }

    /// Every value that a remote may read, as `WireControlValues`: of each only what it needs to show it.
    pub fn list_for_remotes(&self) -> Value {
        let list = self.list();
        let sources = list["sources"].as_array().into_iter().flatten();
        let titles = sources.filter_map(|s| Some((s["id"].as_str()?, &s["title"])));
        let titles: HashMap<_, _> = titles.collect();
        let one = |value: &Value| {
            let name = value["id"].as_str().filter(|name| self.is_open(name))?;
            let from = *titles.get(value["source"].as_str()?)?;
            let mut told = json!({ "name": name, "title": value["label"], "from": from, "type": value["type"] });
            if let Some(unit) = value.get("unit").or_else(|| value.get("suffix")) {
                told["unit"] = unit.clone();
            }
            Some(told)
        };
        let all = list["values"].as_array().into_iter().flatten();
        json!({ "values": all.filter_map(one).collect::<Vec<_>>() })
    }

    /// What every value is that another PC that edits may read, as `WireValueList`, and what brings those.
    pub fn list_for_editors(&self) -> Value {
        let mut list = self.list();
        let mut from = HashSet::new();
        if let Some(values) = list["values"].as_array_mut() {
            values.retain(|value| value["id"].as_str().is_some_and(|name| self.is_open(name)));
            from.extend(values.iter().map(|value| value["source"].clone()));
        }
        if let Some(sources) = list["sources"].as_array_mut() {
            sources.retain(|source| from.contains(&source["id"]));
        }
        list
    }

    /// Whether nothing of this value is private now, nor was when it was read.
    pub fn is_open(&self, name: &str) -> bool {
        let was_open =
            || self.look(|held, _, _| held.find(name).is_none_or(|slot| slot.for_remotes));
        self.is_for_remotes(name) && was_open()
    }

    /// Whether a remote may read this value once the user lets it read any.
    pub fn is_for_remotes(&self, name: &str) -> bool {
        self.about.is_for_remotes(name)
    }

    pub fn has_history(&self, name: &str) -> bool {
        self.about.has_history(name)
    }

    /// Whether it is true or false, and not a number.
    pub fn is_bool(&self, name: &str) -> bool {
        self.about.is_bool(name)
    }

    /// The list, for a field of one of its rows that has a history.
    pub fn list_of<'a>(&self, name: &'a str) -> Option<&'a str> {
        self.about.list_of(name)
    }

    /// How long a reading of this name lasts. One of a row lasts as long as its list.
    pub fn keep(&self, name: &str) -> Option<Duration> {
        let name = self.list_of(name).unwrap_or(name);
        let known = || self.look(|held, _, _| held.find(name).and_then(Slot::keep));
        self.about.traits(name).keep.or_else(known)
    }

    pub fn find_picture(&self, version: &str, may: impl Fn(&str) -> bool) -> Option<Arc<Picture>> {
        self.pictures.find(version, may)
    }

    /// Where a picture is that is a file, by the version in its address.
    pub fn place_of_picture(&self, version: &str, may: impl Fn(&str) -> bool) -> Option<Place> {
        self.pictures.place(version, may)
    }

    /// How many sources have answered again, when this one just has. One that waits was not away. A sensor program that is read beside
    /// the main one comes and goes with who asks for it.
    fn came_back(&self, source: &str, state: &State) -> Option<u32> {
        if source.starts_with(OF_PROGRAM) {
            return None;
        }
        let mut away = lock(&self.away);
        match state {
            State::Ok { .. } if away.0.remove(source) => {
                away.1 += 1;
                Some(away.1)
            }
            State::Stopped { .. } => {
                away.0.insert(source.to_string());
                None
            }
            _ => None,
        }
    }

    /// The sources as values of their own, so a widget can show which ones answer.
    fn services(&self, held: &Held) -> Vec<Reading> {
        // A sensor program that nobody asks for by its name isn't missing.
        let is_resting =
            |id: &str, state: &State| id.starts_with(OF_PROGRAM) && *state == State::Waiting;
        let sources = held.states(0);
        let sources = sources.filter(|(id, state)| ***id != *APP && !is_resting(id, state));
        let rows = sources.map(|(id, state)| service(id, &self.title(id), state));
        let rows: Vec<Value> = rows.collect();
        let answer = rows.iter().filter(|r| r["state"] == "ok").count();
        vec![
            Reading::new("services", rows),
            Reading::new("services.ok", answer),
        ]
    }

    /// What people know a source by: the user's own name for it, or else that of its file. A reader of several source.json files goes by
    /// the last.
    fn title(&self, reader: &str) -> String {
        let fills = self.readers.iter().find(|(id, _)| *id == reader);
        let file = fills.and_then(|(_, fills)| fills.last()).unwrap_or(&reader);
        if let Some(Value::String(own)) = self.names_at("sources.names").remove(*file) {
            return own;
        }
        if let Some(title) = lock(&self.of_plugins).title(reader) {
            return title.to_string();
        }
        let mut all = embedded_sources().iter();
        let found = all.find(|(id, _)| id == file);
        found
            .and_then(|(_, source)| source["title"].as_str())
            .unwrap_or(reader)
            .to_string()
    }
}

fn service(id: &str, name: &str, state: &State) -> Value {
    let (word, note) = match state {
        State::Waiting => ("info", None),
        State::Ok { note } => ("ok", note.as_deref()),
        State::Stopped { code, say } if NOT_THERE.contains(&code.as_str()) => {
            ("off", Some(say.as_str()))
        }
        State::Stopped { say, .. } => ("danger", Some(say.as_str())),
    };
    json!({ "id": id, "name": name, "state": word, "note": note })
}

impl Host for Values {
    fn publish(&self, source: &str, readings: Vec<Reading>) {
        self.change(|held, now| held.publish(source, readings, now));
    }

    fn fresh(&self, source: &str) {
        self.change(|held, now| held.fresh(source, now));
    }

    fn describe(&self, source: &str, values: Vec<Described>) {
        lock(&self.described).insert(source.to_string(), Arc::new(values));
    }

    fn connections(&self, source: &str) -> Vec<Connection> {
        self.saved.of(source)
    }

    fn connection(&self, source: &str, id: &str, state: State) {
        self.saved.say(source, id, state);
    }

    fn token<'a>(&'a self, source: &'a str, id: &'a str, refused: Option<&'a Secret>) -> Token<'a> {
        Box::pin(Arc::clone(&self.saved).token(source, id, refused))
    }

    fn signed_in(&self, _source: &str, id: &str) -> Option<i64> {
        self.saved.signed_in(id)
    }

    fn rights(&self, _source: &str, id: &str) -> Option<String> {
        self.saved.rights(id)
    }

    fn kept(&self, source: &str) -> Result<Option<Value>, Unread> {
        self.read_kept(source)
    }

    fn keep(&self, source: &str, what: &Value) -> bool {
        self.write_kept(source, what)
    }

    fn agents(&self) -> Option<PathBuf> {
        lock(&self.agents).clone()
    }

    fn codex(&self) -> Option<PathBuf> {
        lock(&self.codex).clone()
    }

    fn codex_says(&self, say: Option<&str>) {
        *lock(&self.codex_said) = say.map(str::to_string);
    }

    fn changed(&self) -> watch::Receiver<u64> {
        self.saved.changes.subscribe()
    }

    fn state(&self, source: &str, state: State) {
        self.saved.say_source(source, &state);
        let back = self.came_back(source, &state);
        // In one go, so what the services say is never older than what was said before it.
        self.change(|held, now| {
            let word = match &state {
                State::Waiting => "waits",
                State::Ok { .. } => "reads",
                State::Stopped { code, .. } => code.as_str(),
            };
            // Without what it says: an address can be in that.
            let word = format!("{source}: {word}");
            if !held.state(source, state, now) {
                return Told::default();
            }
            log::more(|| word);
            let mut readings = self.services(held);
            if let Some(count) = back {
                readings.push(Reading::new("source.back", self.title(source)));
                readings.push(Reading::new("source.returns", count));
            }
            let told = held.publish(APP, readings, now);
            Told { slow: true, ..told }
        });
    }

    fn setting(&self, path: &str) -> Option<Value> {
        let settings = Arc::clone(&lock(&self.settings));
        let mut parts = path.split('.');
        let found = parts.try_fold(&*settings, |at, part| at.get(part));
        found.filter(|v| !v.is_null()).cloned()
    }

    fn log(&self, source: &str, line: &str) {
        let line = line.chars().take(LONGEST_LINE);
        let line = line.map(|c| if c.is_control() { ' ' } else { c });
        log::say(&format!("{source}: {}", line.collect::<String>()));
    }

    fn wanted(&self, _source: &str, pattern: &str) -> bool {
        Pattern::read(pattern).is_some_and(|pattern| {
            let for_remotes = |name: &str| self.is_for_remotes(name);
            self.connections.want(&pattern, for_remotes)
                || lock(&self.standing)
                    .iter()
                    .any(|own| own.names_some(&pattern))
        })
    }

    fn named(&self, _source: &str, under: &str) -> Vec<String> {
        let mut asked = self.connections.shown();
        asked.extend(lock(&self.standing).iter().cloned());
        let is_below = |name: &&String| {
            let rest = name.strip_prefix(under);
            rest.is_some_and(|rest| rest.starts_with('.'))
        };
        let names = asked.iter().flat_map(|asked| asked.names());
        names.filter(is_below).cloned().collect()
    }

    fn seen(&self, _source: &str, name: &str) -> bool {
        if is_microphone(name) {
            return self.connections.hears(name);
        }
        let pages = self.connections.shown();
        pages
            .iter()
            .any(|asked| asked.names().any(|own| own == name))
    }

    fn picture(
        &self,
        _source: &str,
        name: &str,
        bytes: Vec<u8>,
        media_type: &str,
    ) -> Option<String> {
        let version = self.pictures.keep(name, bytes, media_type);
        Some(format!("/api/picture/{version}"))
    }

    fn leave_pictures(&self, _source: &str, under: &str, kept: &HashSet<String>) {
        self.pictures.leave(under, kept);
    }

    fn picture_file(&self, _source: &str, name: &str, file: PictureFile) -> Option<String> {
        let (place, stamp) = match file {
            PictureFile::Path(path, stamp) => (Place::File(path.to_path_buf()), stamp),
            PictureFile::Library(name) => (Place::Library(name.strip_prefix("mine/")?.into()), 0),
        };
        let version = self.pictures.point(name, place, stamp);
        // The page writes the width there that it draws it in.
        Some(format!("/api/picture/{version}?wide={}", WIDTHS[2]))
    }

    fn notice(&self, _source: &str, notice: Notice) {
        // One too many at once is left out: nobody could read them all.
        let _ = self.notices.try_send(notice);
    }
}
