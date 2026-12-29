//! Which rows of the lists have a history. Each field that asks for one is kept for each row by the name a page reads it by, such as
//! `gpus.gpu-1.load`. A list can have rows without end, so there is an end here to those that are kept.
use super::about::{About, named};
use super::held::number;
use super::rows::Rows;
use sidegrid_formats::names::safe;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// So many rows of one list have a history: more drives than a PC has letters for.
const ROWS: usize = 32;
/// So many names all rows have together, a row one for each field. Each is about 0.3 MB on the disk after thirty days.
const NAMES: usize = 384;
/// So many of them the plugins can have, so that there is always room for the devices of this PC. And so many one plugin.
const OF_PLUGINS: usize = 192;
const OF_ONE: usize = 128;
/// A row that went keeps its place for this long. One whose key is another one all the time fills the places once a day, and no more.
const HELD: Duration = Duration::from_secs(24 * 3600);

struct Past {
    /// Its names, each with the place of its field.
    names: Vec<(usize, Arc<str>)>,
    seen: Instant,
    is_there: bool,
    /// The reading of the list it was in last.
    turn: u64,
}

#[derive(Default)]
struct List {
    fields: Vec<String>,
    rows: HashMap<String, Past>,
    turn: u64,
    /// There was no room for a row that is there now.
    is_full: bool,
}

impl List {
    fn names(&self) -> usize {
        self.rows.values().map(|row| row.names.len()).sum()
    }

    fn let_go(&mut self, now: Instant) {
        self.rows
            .retain(|_, r| r.is_there || now.saturating_duration_since(r.seen) < HELD);
    }
}

/// What the history is to keep.
type Keep = Vec<(Arc<str>, Option<f64>)>;

#[derive(Default)]
pub struct Pasts {
    lists: HashMap<Arc<str>, List>,
}

impl Pasts {
    /// Whether a row that is there has none, because there are too many.
    pub fn is_full(&self) -> bool {
        self.lists.values().any(|list| list.is_full)
    }

    /// How many more rows this list can have, which isn't among the others now.
    fn room(&mut self, name: &str, own: &mut List, now: Instant) -> usize {
        own.let_go(now);
        self.lists.values_mut().for_each(|list| list.let_go(now));
        self.lists
            .retain(|_, list| list.is_full || !list.rows.is_empty());
        let mut left = NAMES.saturating_sub(own.names());
        let (mut of_plugins, mut of_one) = (OF_PLUGINS, OF_ONE);
        let package = named(name).map(|own| own.package);
        for (other, list) in &self.lists {
            let names = list.names();
            left = left.saturating_sub(names);
            if let Some(other) = named(other) {
                of_plugins = of_plugins.saturating_sub(names);
                let is_same = package == Some(other.package);
                of_one = of_one.saturating_sub(if is_same { names } else { 0 });
            }
        }
        if package.is_some() {
            let plugins = of_plugins.min(of_one).saturating_sub(own.names());
            left = left.min(plugins);
        }
        (left / own.fields.len()).min(ROWS.saturating_sub(own.rows.len()))
    }

    /// A list was read, and these of its fields have a history.
    pub fn read(
        &mut self,
        about: &About,
        (name, fields): (&Arc<str>, &[String]),
        rows: &Rows,
        now: Instant,
        keep: &mut Keep,
    ) {
        if fields.is_empty() {
            return;
        }
        let mut own = self.lists.remove(name).unwrap_or_default();
        if own.fields != fields {
            own = List {
                fields: fields.to_vec(),
                ..List::default()
            };
        }
        own.turn += 1;
        own.is_full = false;
        let mut room = None;
        for (key, row) in rows.each() {
            let key = safe(key);
            if key.is_empty() {
                continue;
            }
            if !own.rows.contains_key(&key) {
                let left = room.get_or_insert_with(|| self.room(name, &mut own, now));
                if *left == 0 {
                    own.is_full = true;
                    continue;
                }
                *left -= 1;
                let names = fields.iter().enumerate();
                let names = names.map(|(at, field)| (at, format!("{name}.{key}.{field}")));
                // A value of its own with this name has that history.
                let names = names.filter(|(_, name)| !about.declares(name));
                let past = Past {
                    names: names.map(|(at, name)| (at, name.into())).collect(),
                    seen: now,
                    is_there: true,
                    turn: 0,
                };
                own.rows.insert(key.clone(), past);
            }
            let Some(past) = own.rows.get_mut(&key).filter(|p| p.turn != own.turn) else {
                // Of two with the same name a page reads the first.
                continue;
            };
            (past.seen, past.is_there, past.turn) = (now, true, own.turn);
            let names = past.names.iter();
            keep.extend(names.map(|(at, name)| (Arc::clone(name), number(&row[&fields[*at]]))));
        }
        let turn = own.turn;
        went(&mut own, |past| past.turn != turn, keep);
        self.lists.insert(Arc::clone(name), own);
    }

    /// The list is empty now.
    pub fn gone(&mut self, name: &str, keep: &mut Keep) {
        if let Some(own) = self.lists.get_mut(name) {
            own.is_full = false;
            went(own, |_| true, keep);
        }
    }
}

/// These rows were there until now.
fn went(list: &mut List, is_it: impl Fn(&Past) -> bool, keep: &mut Keep) {
    for past in list.rows.values_mut().filter(|p| p.is_there && is_it(p)) {
        past.is_there = false;
        keep.extend(past.names.iter().map(|(_, name)| (Arc::clone(name), None)));
    }
}
