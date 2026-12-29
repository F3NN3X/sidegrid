//! What is known of the user's call, and how it is told. Names are told only while nothing is recorded.
use crate::reading::Reading;
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// So many people are told. A stage can have thousands, and all of them are counted.
const MOST: usize = 100;

#[derive(Debug, Clone, PartialEq)]
pub struct Person {
    name: String,
    is_muted: bool,
    is_deafened: bool,
    talks: bool,
}

#[derive(Debug, Default)]
pub struct Room {
    pub id: String,
    pub name: Option<String>,
    pub server: Option<String>,
    /// By their ids. None: Discord doesn't say who is there.
    pub people: Option<BTreeMap<String, Person>>,
}

#[derive(Debug, Default)]
pub struct Call {
    /// The user's own id.
    pub me: String,
    pub muted: Option<bool>,
    pub deafened: Option<bool>,
    /// None: Discord hasn't said whether there is a call. Then: the call, if there is one.
    pub room: Option<Option<Room>>,
}

fn text(value: &Value) -> Option<String> {
    let text = value.as_str().map(str::trim);
    text.filter(|text| !text.is_empty()).map(str::to_string)
}

fn person(said: &Value) -> Option<(String, Person)> {
    let (user, state) = (&said["user"], &said["voice_state"]);
    let is = |names: &[&str]| names.iter().any(|name| state[*name] == true);
    let names = [&said["nick"], &user["global_name"], &user["username"]];
    let person = Person {
        name: names.into_iter().find_map(text).unwrap_or_default(),
        is_muted: is(&["mute", "self_mute", "suppress"]),
        is_deafened: is(&["deaf", "self_deaf"]),
        talks: false,
    };
    Some((text(&user["id"])?, person))
}

/// Those who are there, by their names.
fn sorted(people: &BTreeMap<String, Person>) -> impl Iterator<Item = (&String, &Person)> {
    let mut all: Vec<_> = people.iter().collect();
    all.sort_by_cached_key(|(id, one)| (one.name.to_lowercase(), (*id).clone()));
    all.into_iter().take(MOST)
}

/// The values of a channel that somebody chose, by its id.
const OF_ROOM: [&str; 5] = ["name", "server", "people", "count", "here"];
/// So many of them, from the first on, have names in them.
const NAMED: usize = 3;

fn of_room(id: &str, what: &str) -> String {
    format!("discord.room.{id}.{what}")
}

fn without(id: &str, all: &[&str]) -> Vec<Reading> {
    let none = |what: &&str| Reading::new(of_room(id, what), Value::Null);
    all.iter().map(none).collect()
}

/// Nothing is known of this channel any more, or nobody asks.
pub fn no_room(id: &str) -> Vec<Reading> {
    without(id, &OF_ROOM)
}

/// Takes away only what anybody could be known by.
pub fn no_names(id: &str) -> Vec<Reading> {
    without(id, &OF_ROOM[..NAMED])
}

impl Room {
    /// From what Discord says of a channel. Its server is only said by its id.
    pub fn read(id: &str, channel: &Value, server: Option<String>) -> Self {
        let all = channel["voice_states"].as_array();
        Self {
            id: id.to_string(),
            name: text(&channel["name"]),
            server,
            people: all.map(|all| all.iter().filter_map(person).collect()),
        }
    }

    /// Who talks isn't in it: Discord says that only of the user's own call. `is_here`: that is this one.
    pub fn readings(&self, me: &str, is_here: bool, hides: bool) -> Vec<Reading> {
        let people = self.people.as_ref();
        let rows = people.filter(|_| !hides).map(|people| {
            let row = |(id, one): (&String, &Person)| {
                json!({ "id": id, "name": one.name, "muted": one.is_muted,
                    "deafened": one.is_deafened, "me": *id == me })
            };
            sorted(people).map(row).collect::<Vec<_>>()
        });
        let shown = |text: &Option<String>| text.clone().filter(|_| !hides);
        let one = |what: &str, value: Value| Reading::new(of_room(&self.id, what), value);
        vec![
            one("name", json!(shown(&self.name))),
            one("server", json!(shown(&self.server))),
            one("count", json!(people.map(BTreeMap::len))),
            one("people", json!(rows)),
            one("here", json!(is_here)),
        ]
    }
}

impl Call {
    pub fn room(&self) -> Option<&Room> {
        self.room.as_ref()?.as_ref()
    }

    fn people(&mut self) -> Option<&mut BTreeMap<String, Person>> {
        self.room.as_mut()?.as_mut()?.people.as_mut()
    }

    /// Of the user's own sound. What isn't in it stays as it was.
    pub fn sound(&mut self, said: &Value) {
        self.muted = said["mute"].as_bool().or(self.muted);
        self.deafened = said["deaf"].as_bool().or(self.deafened);
    }

    /// Who is there, all of them.
    pub fn fill(&mut self, channel: &Value) {
        if let Some(room) = self.room.as_mut().and_then(Option::as_mut) {
            *room = Room::read(&room.id, channel, room.server.take());
        }
    }

    /// Somebody came, or is another way now.
    pub fn put(&mut self, said: &Value) {
        let Some(((id, person), people)) = person(said).zip(self.people()) else {
            return;
        };
        let talks = people.get(&id).is_some_and(|was| was.talks) && !person.is_muted;
        people.insert(id, Person { talks, ..person });
    }

    pub fn take(&mut self, said: &Value) {
        if let Some((id, people)) = said["user"]["id"].as_str().zip(self.people()) {
            people.remove(id);
        }
    }

    pub fn talks(&mut self, said: &Value, talks: bool) {
        let id = said["user_id"].as_str();
        let person = id.zip(self.people()).and_then(|(id, all)| all.get_mut(id));
        if let Some(person) = person {
            person.talks = talks;
        }
    }

    pub fn nobody_talks(&mut self) {
        let people = self.people().into_iter().flat_map(|all| all.values_mut());
        people.for_each(|person| person.talks = false);
    }

    /// `hides`: nothing that anybody could be known by is in it.
    pub fn readings(&self, hides: bool) -> Vec<Reading> {
        let room = self.room();
        let shown = room.filter(|_| !hides);
        let people = room.and_then(|room| room.people.as_ref());
        let rows = people.filter(|_| !hides).map(|people| {
            let row = |(id, one): (&String, &Person)| {
                json!({ "id": id, "name": one.name, "talks": one.talks, "muted": one.is_muted,
                    "deafened": one.is_deafened, "me": *id == self.me })
            };
            sorted(people).map(row).collect::<Vec<_>>()
        });
        vec![
            Reading::new("discord.in-call", self.room.as_ref().map(Option::is_some)),
            Reading::new("discord.muted", self.muted),
            Reading::new("discord.deafened", self.deafened),
            Reading::new("discord.channel", shown.and_then(|room| room.name.clone())),
            Reading::new("discord.server", shown.and_then(|room| room.server.clone())),
            Reading::new("discord.count", people.map(BTreeMap::len)),
            Reading::new("discord.hidden", self.room.as_ref().map(|_| hides)),
            Reading::new("discord.people", rows),
        ]
    }
}
