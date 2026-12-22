//! What the user calls values, from the settings, and which names are of a value or a connection somebody asks about.
use super::Values;
use super::about::{fits, named, source_of};
use crate::displays::may::May;
use serde_json::{Map, Value};
use sidegrid_sources::Host;

/// The chat is read with these.
const CHATS: [&str; 2] = ["twitch", "youtube"];

impl Values {
    fn own_names(&self) -> Map<String, Value> {
        match self.setting("names") {
            Some(Value::Object(names)) => names,
            _ => Map::new(),
        }
    }

    /// Puts the user's own names in the place of those the sources give.
    pub(super) fn call(&self, values: &mut [Value]) {
        let names = self.own_names();
        for value in values.iter_mut().filter(|_| !names.is_empty()) {
            let own = value["id"].as_str().and_then(|id| names.get(id));
            if let Some(own) = own.cloned() {
                value["given"] = std::mem::replace(&mut value["label"], own);
            }
        }
    }

    /// The user's own names of what a display may see. With others its screen is another one, and it asks again what each value is.
    pub fn names_on(&self, may: &May) -> Value {
        let own = self.own_names().into_iter();
        Value::Object(own.filter(|(name, _)| may.value(name)).collect())
    }

    /// Whether a name that something uses is this value, or a part of it when it is a list.
    pub fn is_part(&self, used: &str, value: &str) -> bool {
        let is_inside = || {
            let rest = used.strip_prefix(value);
            rest.is_some_and(|rest| rest.starts_with('.')) && !self.about.declares(used)
        };
        fits(used, value) || is_inside()
    }

    /// Whether readings are kept of this value, or of what is in its rows.
    pub fn keeps_any(&self, name: &str) -> bool {
        self.has_history(name) || !self.about.traits(name).kept.is_empty()
    }

    /// Whether the name of a value or a command is there only with this connection. None: there is no such connection.
    pub fn read_with(&self, id: &str) -> Option<impl Fn(&str) -> bool + use<>> {
        let told = self.saved.told(|_| None);
        let all = told["connections"].as_array().into_iter().flatten();
        let text = |c: &Value, key: &str| c[key].as_str().unwrap_or_default().to_string();
        let all: Vec<_> = all.map(|c| (text(c, "id"), text(c, "for"))).collect();
        let (_, belongs) = all.iter().find(|(own, _)| own == id)?.clone();
        let of = |kind: &str| -> Vec<String> {
            let of_kind = all.iter().filter(|(_, of)| of == kind);
            of_kind.map(|(own, _)| own.clone()).collect()
        };
        let others = of(&belongs);
        // Without a place in its name a value is of the first one. Of what is read together the others still give it.
        let is_place = crate::connections::kinds::own(&belongs).is_some_and(|kind| kind.place);
        let is_first = others.first().is_some_and(|first| first == id);
        let has_plain = others.len() == 1 || (is_place && is_first);
        let chats = CHATS.iter().map(|kind| of(kind).len()).sum::<usize>();
        let has_chat = CHATS.contains(&belongs.as_str()) && chats == 1;
        let id = id.to_string();
        Some(move |used: &str| {
            if let Some((package, _)) = belongs.split_once('/') {
                let is_it = |n: super::about::Named<'_>| {
                    n.package == package && (n.connection == id || n.connection == "*")
                };
                return named(used).is_some_and(is_it);
            }
            let mut parts = used.split('.');
            let (first, second) = (parts.next().unwrap_or_default(), parts.next());
            if first == belongs && second.is_some_and(|part| part == id) {
                return true;
            }
            let source = source_of(used).unwrap_or(first);
            let is_of_other = first == belongs && others.iter().any(|o| Some(o.as_str()) == second);
            (source == belongs && has_plain && !is_of_other) || (source == "chat" && has_chat)
        })
    }
}
