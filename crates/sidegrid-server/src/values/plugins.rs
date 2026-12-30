//! The values of the plugins. Each connection of one is a source of its own, that comes and goes while the server runs.
use super::about::{fits, named};
use super::commands::declared;
use super::held::{Held, Told};
use super::pattern::Asked;
use super::{APP, Values, lock};
use crate::connections::kinds::Plugins;
use crate::displays::may::May;
use serde_json::{Map, Value, json};
use sidegrid_formats::installed::Brought;

use sidegrid_sources::{Connection, Host, Reading, State};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

/// So many things that pages show are told to a plugin.
const MOST_WATCHED: usize = 50;

/// Whether it is what a page makes of the key of a row, and of what is in a setting: see `safe` in web/engine/values/names.ts.
fn is_key(part: &str) -> bool {
    let is_fine = |c: char| matches!(c, 'a'..='z' | '0'..='9' | '-');
    !part.is_empty() && part.chars().all(is_fine)
}

/// What pages show, by the name that is watched.
pub type Watched = BTreeMap<String, BTreeSet<String>>;

/// What one page shows of these names, each with the part that stands for its `*`, always in the same order.
fn shown_of(page: &Asked, source: &str, names: &[String]) -> BTreeSet<(String, String)> {
    let mut found = BTreeSet::new();
    let own = page.names().filter_map(|name| name.strip_prefix(source));
    for path in own.filter_map(|path| path.strip_prefix('.')) {
        for name in names.iter().filter(|name| fits(name, path)) {
            let mut parts = name.split('.').zip(path.split('.'));
            let part = parts.find(|(own, _)| *own == "*").map(|(_, part)| part);
            let part = part.filter(|part| is_key(part));
            found.extend(part.map(|part| (name.clone(), part.to_string())));
        }
    }
    found
}

/// A connection as a source: `pkg.publisher.name.connection`.
pub fn source_id(package: &str, connection: &str) -> String {
    format!("pkg.{package}.{connection}")
}

/// What is known of the plugins beside their values.
#[derive(Default)]
pub struct OfPlugins {
    /// What the user calls each connection that is read, by the id of its source.
    titles: BTreeMap<String, String>,
    brought: BTreeMap<String, Arc<Brought>>,
}

impl OfPlugins {
    pub fn title(&self, source: &str) -> Option<&str> {
        self.titles.get(source).map(String::as_str)
    }
}

/// An end of a scale, or a step, that is another value of the plugin's, by the whole name of that.
fn end(value: &Value, source: &str) -> Option<Value> {
    let own = value.as_str()?.strip_prefix("this.")?;
    Some(format!("{source}.{own}").into())
}

/// What a value is, as `WireValue` has it.
fn told(source: &str, path: &str, def: &Value) -> Value {
    let mut told = def.as_object().cloned().unwrap_or_default();
    for key in ["min", "max", "step"] {
        if let Some(end) = told.get(key).and_then(|value| end(value, source)) {
            told.insert(key.into(), end);
        }
    }
    told.insert("id".into(), format!("{source}.{path}").into());
    told.insert("source".into(), source.into());
    told.entry("type").or_insert_with(|| "number".into());
    told.entry("label").or_insert_with(|| path.into());
    told.into()
}

impl Values {
    /// From here on these are the plugins there are. False when their connections can't be read now, so this has to be said again.
    pub fn brings(&self, plugins: &Plugins) -> bool {
        let all = plugins.iter().map(|(id, brought)| (id, &brought.plugin));
        self.about.brings(all);
        lock(&self.of_plugins).brought = plugins.clone();
        // One that was open can be private now, and whoever reads it has to lose it.
        self.slow.send_replace(());
        self.saved.brings(plugins.clone())
    }

    /// The plugins were looked at, so nobody waits for one that isn't there.
    pub fn plugins_are_known(&self) {
        self.knows_plugins.store(true, Ordering::Release);
    }

    /// A connection of a plugin is read from now on.
    pub fn come(&self, source: &str, title: &str) {
        let mut of_plugins = lock(&self.of_plugins);
        of_plugins.titles.insert(source.into(), title.into());
        drop(of_plugins);
        self.change(|held, now| {
            held.come(source, now);
            self.again(held, Told::default(), now)
        });
    }

    /// It is read no more, and its values are empty at once.
    pub fn go(&self, source: &str) {
        self.change(|held, now| {
            let told = held.go(source);
            self.again(held, told, now)
        });
        lock(&self.of_plugins).titles.remove(source);
    }

    /// The services as they are now, said together with what came before.
    pub(super) fn again(&self, held: &mut Held, told: Told, now: Instant) -> Told {
        let services = self.services(held);
        let mut all = held.publish(APP, services, now);
        all.keep.extend(told.keep);
        Told { slow: true, ..all }
    }

    pub fn publish_for(&self, source: &str, readings: Vec<Reading>, keep: Duration) {
        self.change(|held, now| held.publish_for(source, readings, Some(keep), now));
    }

    /// These values of a source, by their names there, are still what they were.
    pub fn still(&self, source: &str, names: &BTreeSet<String>) {
        self.change(|held, now| held.still(source, names, now));
    }

    /// Whether these are still so isn't known from now on. `keep`: how long they are shown yet.
    pub fn lose(&self, source: &str, names: &BTreeSet<String>, keep: Duration) {
        self.change(|held, now| {
            held.lose(source, names, keep, now);
            Told::default()
        });
    }

    /// Whether anybody reads a value of this source. A page that only lists all there are doesn't.
    pub fn is_looked_at(&self, source: &str) -> bool {
        self.wanted(source, &format!("{source}.*"))
    }

    /// What stands for the `*` of each of these names of a source's values in the names that pages show now. A display can only ask for
    /// what is on its screen, and of the names of another source nothing is told. When it is too much, each page has as much of it.
    pub fn watched(&self, source: &str, names: &[String]) -> Watched {
        let pages = self.connections.shown();
        let mut pages: Vec<_> = pages
            .iter()
            .map(|page| shown_of(page, source, names).into_iter())
            .collect();
        let mut watched: Watched = names.iter().map(|n| (n.clone(), BTreeSet::new())).collect();
        let mut left = MOST_WATCHED;
        while left > 0 && !pages.is_empty() {
            pages.retain_mut(|page| {
                let Some((name, part)) = page.next().filter(|_| left > 0) else {
                    return false;
                };
                if watched.entry(name).or_default().insert(part) {
                    left -= 1;
                }
                true
            });
        }
        watched
    }

    /// Who reads this value of a plugin. While nobody knows yet which plugins there are, it is taken for one that will be.
    pub(super) fn reader_of_plugin(&self, name: &str) -> Option<String> {
        let source = named(name)?.source;
        let is_known = self.knows_plugins.load(Ordering::Acquire);
        let is_there = || self.look(|held, _, _| held.has_source(source));
        (!is_known || is_there()).then(|| source.to_string())
    }

    /// The sources and the values of the plugins that are read now, as `WireValueList` has them. A name with a `*` stands for those
    /// that came.
    pub(super) fn list_of_plugins(&self) -> (Vec<Value>, Vec<Value>) {
        // Let go of before anything is looked at: who holds the values asks for the titles.
        let (titles, brings) = {
            let of_plugins = lock(&self.of_plugins);
            (of_plugins.titles.clone(), of_plugins.brought.clone())
        };
        let (mut sources, mut values) = (Vec::new(), Vec::new());
        for (source, title) in &titles {
            let package = named(&format!("{source}.")).map(|n| n.package.to_string());
            let Some(brought) = package.and_then(|id| brings.get(&id)) else {
                continue;
            };
            sources.push(json!({ "id": source, "title": title, "reader": source }));
            let none = Map::new();
            let all = brought.plugin["values"].as_object().unwrap_or(&none);
            for (path, def) in all {
                if !path.contains('*') {
                    values.push(told(source, path, def));
                    continue;
                }
                let made = self.look(|held, _, _| {
                    let own = held.slots().iter().filter_map(|slot| {
                        let own = slot.name.strip_prefix(source.as_str())?;
                        own.strip_prefix('.').map(str::to_string)
                    });
                    let own = own.filter(|own| fits(path, own) && !all.contains_key(own));
                    own.collect::<Vec<_>>()
                });
                values.extend(made.iter().map(|own| told(source, own, def)));
            }
        }
        (sources, values)
    }

    /// The connections of plugins that a display may see values or use commands of, in the user's order, as `WireOwnScreen` has them.
    pub fn connections_on(&self, may: &May) -> Value {
        let all = self.saved.of_plugins();
        let one = |(belongs, connection): &(String, Connection)| {
            let package = belongs.split('/').next()?;
            let id = source_id(package, &connection.id);
            let sends = |name: &&str| named(name).is_some_and(|n| fits(n.source, &id));
            let is_on = may.source(&id) || may.commands().iter().any(sends);
            is_on.then(|| json!({ "id": connection.id, "name": connection.title, "of": format!("pkg.{package}") }))
        };
        all.iter().filter_map(one).collect()
    }

    /// How many connections a command of a plugin could be for: those of its package, or of the kind that it says it is for.
    pub fn connections_for(&self, command: &str) -> usize {
        let Some(name) = named(command) else {
            return 0;
        };
        let brought = lock(&self.of_plugins).brought.get(name.package).cloned();
        let kind = brought.and_then(|own| {
            let all = own.plugin["commands"].as_object()?;
            let mut like = all.iter().filter(|(pattern, _)| fits(pattern, name.path));
            let def = all.get(name.path).or_else(|| Some(like.next()?.1))?;
            def["connection"].as_str().map(str::to_string)
        });
        let all = self.saved.of_plugins();
        let is_one = |(belongs, _): &&(String, Connection)| {
            let (package, own) = belongs.split_once('/').unwrap_or_default();
            package == name.package && kind.as_deref().is_none_or(|kind| kind == own)
        };
        all.iter().filter(is_one).count()
    }

    /// What the commands on a screen are: what each needs to know, and whether it has to be held or touched twice.
    pub fn commands_on(&self, may: &May) -> Value {
        let brings = lock(&self.of_plugins).brought.clone();
        let one = |name: &&str| {
            let def = match named(name) {
                None => declared(name)?.1.clone(),
                Some(of) => {
                    let all = brings.get(of.package)?.plugin["commands"].as_object()?;
                    let mut like = all.iter().filter(|(pattern, _)| fits(pattern, of.path));
                    all.get(of.path).or_else(|| Some(like.next()?.1))?.clone()
                }
            };
            let mut told = json!({ "title": def["title"] });
            for key in ["confirm", "ask", "tells"] {
                if let Some(said) = def.get(key) {
                    told[key] = said.clone();
                }
            }
            if let Some(with) = def["with"].as_object() {
                let kind = |def: &Value| def.get("type").unwrap_or(def).clone();
                let with = with.iter().map(|(key, def)| (key.clone(), kind(def)));
                told["with"] = Value::Object(with.collect());
            }
            Some(((*name).to_string(), told))
        };
        Value::Object(may.commands().iter().filter_map(one).collect())
    }

    /// How a connection of a plugin is doing: for the pages, and for the studio's list.
    pub fn say_of_plugin(&self, belongs: &str, connection: &str, source: &str, state: State) {
        self.saved.say(belongs, connection, state.clone());
        self.state(source, state);
    }
}
