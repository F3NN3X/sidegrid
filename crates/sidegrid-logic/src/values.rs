//! What is known of the values: a lookup by name, and what it was at the last look.
use crate::cause::Called;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};

/// A lookup. A value that is `None`, or `null`, is not known: never 0.
pub trait Values {
    fn get(&self, name: &str) -> Option<&Value>;

    /// The base unit of a number, as the value list says. Left empty when nobody knows it.
    fn unit(&self, _name: &str) -> Option<&str> {
        None
    }

    /// The value that says how high it goes, where another one does: the length of what plays.
    fn top(&self, _name: &str) -> Option<&str> {
        None
    }

    /// What people call it, as the value list says.
    fn called(&self, _name: &str) -> Called {
        Called::default()
    }
}

impl Values for BTreeMap<String, Value> {
    fn get(&self, name: &str) -> Option<&Value> {
        BTreeMap::get(self, name)
    }
}

impl Values for HashMap<String, Value> {
    fn get(&self, name: &str) -> Option<&Value> {
        HashMap::get(self, name)
    }
}

/// The value when it is known.
pub fn known(value: Option<&Value>) -> Option<&Value> {
    value.filter(|value| !value.is_null())
}

/// What was known of some names at one look, for `changes`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Seen(BTreeMap<String, Value>);

impl Seen {
    pub fn of(names: &[String], values: &dyn Values) -> Self {
        Self(
            names
                .iter()
                .filter_map(|name| Some((name.clone(), known(values.get(name))?.clone())))
                .collect(),
        )
    }
}

impl Values for Seen {
    fn get(&self, name: &str) -> Option<&Value> {
        self.0.get(name)
    }
}
