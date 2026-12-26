//! InfoPanel 2, the other program that the sensors can come from. It has an interface of its own: a list of what there is, and the
//! readings apart from it, each asked for with a key. What it says becomes the same as Rust Panel's, and everything after that is one.
//!
//! It is asked only on this PC, and only a program called `InfoPanel.exe` gets the key: its port is another one at each start.
mod names;
mod pasted;

use super::programs::{Client, Miss, Not, get};
use super::wire::{Answer, MOST, PARSED_APART, Sensor};
use crate::connection::{Connection, Secret};
use crate::host::Context;
use crate::reading::{State, Stop};
use names::Entry;
use pasted::Pasted;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// What its connection belongs to, and the secret in it.
pub const ID: &str = "infopanel";
pub const KEY: &str = "key";
/// Where it is, in the settings and in the list of programs. Its port changes, and this name stays: it is always this PC.
pub(super) const PLACE: &str = "http://infopanel-2.localhost";
/// Other ports to look at, for stand-ins: `5000,5001`.
const GIVEN: &str = "SIDEGRID_INFOPANEL_PORTS";
#[cfg(windows)]
const PROGRAM: &str = "InfoPanel.exe";
/// What the token is called in InfoPanel.
const TOKEN: &str = "Sidegrid";
/// The version of its interface that is known here. It only goes up when an older program can't go on.
const PROTOCOL: u64 = 2;
/// How long a reading that InfoPanel calls old is still shown: as long as one that doesn't come at all.
const KEPT: Duration = Duration::from_secs(12);
/// How often it is asked how its own sources are doing, and whether what is gone from the readings is gone from the list.
const SELDOM: Duration = Duration::from_secs(60);

const NOT_RUNNING: &str =
    "InfoPanel 2 isn't running on this PC. Start it, and Sidegrid connects by itself.";
const REFUSED: &str = "InfoPanel 2 doesn't take Sidegrid's key any more. Open InfoPanel 2 under Connections, and paste a new link.";
const OTHER_VERSION: &str = "This InfoPanel speaks in another way than Sidegrid knows. Look whether there is a newer Sidegrid.";
const NONSENSE: &str = "InfoPanel 2 answers, and Sidegrid can't read what it says.";
const NOT_CONNECTED: &str =
    "InfoPanel 2 is the main one, and isn't connected. Connect it under Connections.";
const MADE_UP: &str = "InfoPanel 2 was started to try it out: its readings are made up.";
const OLD: &str = "InfoPanel 2 has nothing new of some readings, and they are left out.";

/// The ports that a stand-in listens on now. None: the real program is looked for.
pub type StandIns = Option<Arc<Mutex<Vec<u16>>>>;

/// As with the others, a debug build never looks for the real program by itself.
async fn ports(stand_ins: &StandIns) -> Vec<u16> {
    if let Some(all) = stand_ins {
        return all.lock().unwrap_or_else(PoisonError::into_inner).clone();
    }
    if let Some(given) = std::env::var_os(GIVEN) {
        let given = given.to_string_lossy();
        let all = given.split(',').filter_map(|port| port.trim().parse().ok());
        return all.collect();
    }
    if cfg!(any(debug_assertions, test, feature = "stand-in")) {
        return Vec::new();
    }
    running().await
}

#[cfg(windows)]
async fn running() -> Vec<u16> {
    let found = tokio::task::spawn_blocking(|| crate::win::ports::of(PROGRAM)).await;
    found.unwrap_or_default()
}

#[cfg(not(windows))]
async fn running() -> Vec<u16> {
    Vec::new()
}

/// The one connection there can be.
pub(super) fn connection(context: &Context) -> Option<Connection> {
    context.connections_of(ID).into_iter().next()
}

fn at(port: u16, path: &str) -> String {
    format!("http://127.0.0.1:{port}{path}")
}

fn read(body: &[u8]) -> Result<Value, Miss> {
    serde_json::from_slice(body).map_err(|_| Miss::Nonsense)
}

async fn ask(client: &Client, port: u16, path: &str, key: &Secret) -> Result<Vec<u8>, Miss> {
    get(client, at(port, path), Some(key)).await
}

/// What it says of itself at this port, with this key. Nobody gets the key who doesn't say that all is well first.
async fn session(client: &Client, port: u16, key: &Secret) -> Result<Value, Miss> {
    let health = get(client, at(port, "/healthz"), None).await?;
    if health != b"ok" {
        return Err(Miss::Nonsense);
    }
    read(&ask(client, port, "/api/session", key).await?)
}

/// Where it answers to this key, and what it says of itself. Else what is wrong, of the port that says most.
async fn find(client: &Client, all: Vec<u16>, key: &Secret) -> Result<(u16, Value), Stop> {
    let mut not = Not::Nobody;
    for port in all {
        match session(client, port, key).await {
            Ok(own) if own["protocol"] == PROTOCOL => return Ok((port, own)),
            Ok(own) if own["protocol"].is_u64() => {
                return Err(Stop::new("other-version", OTHER_VERSION));
            }
            Ok(_) => not = not.max(Not::Nonsense),
            Err(miss) => not = not.max(Not::from(&miss)),
        }
    }
    // Something that is no InfoPanel 2 is as good as nothing: 1.x has the same name.
    Err(match not {
        Not::Shut => Stop::new("refused", REFUSED),
        Not::Nobody | Not::Nonsense => Stop::new("not-running", NOT_RUNNING),
    })
}

fn title(own: &Value) -> String {
    let version = own["engineVersion"].as_str().unwrap_or("2");
    let version = version.chars().filter(|c| !c.is_control()).take(40);
    format!("InfoPanel {}", version.collect::<String>())
}

/// What it calls itself, when it answers.
pub(super) async fn title_of(client: &Client, connection: Option<&Connection>) -> Option<String> {
    let key = connection?.secrets.get(KEY)?;
    let (_, own) = find(client, ports(&None).await, key).await.ok()?;
    Some(title(&own))
}

/// Its list, with the names that the sensors have here.
struct List {
    /// The key and the name here, and the unit and whether it is a number, by its own key. None: it isn't for us, such as a picture.
    all: HashMap<String, Option<Listed>>,
    asked: Instant,
    /// How many readings there were then.
    readings: usize,
}

struct Listed {
    key: String,
    name: String,
    unit: String,
    is_number: bool,
}

fn text(of: &Value, key: &str) -> String {
    of[key].as_str().unwrap_or_default().to_string()
}

fn listed(list: &Value) -> Result<HashMap<String, Option<Listed>>, Miss> {
    let list = list.as_array().ok_or(Miss::Nonsense)?;
    let entry = |of: &Value| Entry {
        key: text(of, "key"),
        group: text(of, "group"),
        name: text(of, "name"),
    };
    let entries: Vec<_> = list.iter().map(entry).collect();
    let named = names::all(&entries).into_iter().zip(list);
    let one = |(named, of): (Option<(String, String)>, &Value)| {
        let (key, name) = named?;
        let kind = of["type"].as_str().unwrap_or_default();
        // A kind that isn't known is a number.
        (kind != "image").then(|| Listed {
            key,
            name,
            unit: text(of, "unit").trim().to_string(),
            is_number: !matches!(kind, "text" | "table"),
        })
    };
    let all = entries.iter().map(|e| e.key.clone()).zip(named.map(one));
    Ok(all.collect())
}

/// One answer: what came, and what was made of it.
pub(super) struct Told {
    body: Vec<u8>,
    pub answer: Arc<Answer>,
    /// Some of it is too old, or soon will be, so the same body can mean something else later.
    has_old: bool,
}

impl PartialEq for Told {
    fn eq(&self, other: &Self) -> bool {
        !self.has_old && self.body == other.body
    }
}

/// InfoPanel 2 at one port, for as long as it answers there.
pub(super) struct Reader {
    pub connection: Connection,
    key: Secret,
    port: u16,
    is_made_up: bool,
    list: Option<List>,
    /// Keys that have a reading and are in no list, as it was when that was asked for last.
    missing: HashSet<String>,
    /// What is wrong with its own sources.
    trouble: Option<&'static str>,
    looked: Option<Instant>,
    /// When a reading was last a new one.
    live: HashMap<String, Instant>,
}

impl Reader {
    /// Looks for it, and asks for everything once.
    pub async fn open(
        client: &Client,
        connection: Option<Connection>,
        stand_ins: &StandIns,
    ) -> Result<(Self, Arc<Told>), Stop> {
        let connection = connection.ok_or_else(|| Stop::new("not-connected", NOT_CONNECTED))?;
        let key = connection.secrets.get(KEY).cloned();
        let key = key.ok_or_else(|| Stop::new("refused", REFUSED))?;
        let (port, own) = find(client, ports(stand_ins).await, &key).await?;
        let mut reader = Self {
            connection,
            key,
            port,
            is_made_up: own["mock"] == true,
            list: None,
            missing: HashSet::new(),
            trouble: None,
            looked: None,
            live: HashMap::new(),
        };
        match reader.next(client).await {
            Ok(told) => Ok((reader, told)),
            Err(miss) => Err(match Not::from(&miss) {
                Not::Nobody => Stop::new("not-running", NOT_RUNNING),
                Not::Shut => Stop::new("refused", REFUSED),
                Not::Nonsense => Stop::new("unreadable", NONSENSE),
            }),
        }
    }

    /// The readings as they are now. The list is only asked for when they have something that isn't in it, or for some time less.
    pub async fn next(&mut self, client: &Client) -> Result<Arc<Told>, Miss> {
        let body = ask(client, self.port, "/api/sensors/values", &self.key).await?;
        let (body, values) = values(body).await?;
        let is_new = |v: &Value| {
            let key = v["key"].as_str().unwrap_or_default();
            let list = self.list.as_ref();
            !self.missing.contains(key) && list.is_none_or(|list| !list.all.contains_key(key))
        };
        let has_less = |list: &List| values.len() < list.readings && list.asked.elapsed() >= SELDOM;
        let is_other = self.list.as_ref().is_none_or(has_less) || values.iter().any(is_new);
        if is_other {
            let list = ask(client, self.port, "/api/sensors", &self.key).await?;
            let all = listed(&read(&list)?)?;
            let keys = values.iter().filter_map(|v| v["key"].as_str());
            let missing = keys.filter(|key| !all.contains_key(*key));
            self.missing = missing.map(str::to_string).collect();
            self.list = Some(List {
                all,
                asked: Instant::now(),
                readings: values.len(),
            });
        }
        if self.looked.is_none_or(|at| at.elapsed() >= SELDOM) {
            self.looked = Some(Instant::now());
            let sources = ask(client, self.port, "/api/sensors/sources", &self.key).await;
            // The readings are good without it.
            let sources = sources.and_then(|body| read(&body));
            self.trouble = sources.ok().and_then(|all| trouble(&all));
        }
        let (answer, has_old) = self.answer(&values, Instant::now());
        Ok(Arc::new(Told {
            body,
            answer: Arc::new(answer),
            has_old,
        }))
    }

    fn answer(&mut self, values: &[Value], now: Instant) -> (Answer, bool) {
        let mut answer = Answer::default();
        let mut has_old = false;
        let Some(list) = &self.list else {
            return (answer, has_old);
        };
        let by_key: HashMap<&str, &Value> = values
            .iter()
            .filter_map(|v| Some((v["key"].as_str()?, v)))
            .collect();
        let mut all: Vec<_> = list
            .all
            .iter()
            .filter_map(|(own, listed)| Some((own, listed.as_ref()?)))
            .collect();
        all.sort_by(|(_, a), (_, b)| a.key.cmp(&b.key));
        self.live.retain(|key, _| list.all.contains_key(key));
        for (own, listed) in all {
            let value = by_key.get(own.as_str()).copied();
            let value = value.filter(|v| match v["status"].as_str() {
                Some("live" | "simulated") => {
                    self.live.insert(own.clone(), now);
                    true
                }
                // The last one that it had.
                Some("stale") => {
                    has_old = true;
                    let last = self.live.get(own);
                    last.is_some_and(|last| now.duration_since(*last) < KEPT)
                }
                _ => false,
            });
            let (number, words) = match listed.is_number {
                true => (value.and_then(|v| v["now"].as_f64()), None),
                false => (None, value.map(|v| text(v, "text"))),
            };
            // A text that isn't there is no reading: it would be taken for a number that can't be read.
            if !listed.is_number && words.is_none() {
                answer.skipped += 1;
                continue;
            }
            if answer.sensors.len() >= MOST {
                answer.cut += 1;
                continue;
            }
            // Rust Panel says this of bytes a second. Here it is what it says.
            let (unit, times) = match listed.unit.as_str() {
                "KB/s" => ("B/s", 1024.0),
                unit => (unit, 1.0),
            };
            answer.sensors.push(Sensor {
                key: listed.key.clone(),
                name: listed.name.clone(),
                number: number.map(|n| n * times),
                text: words,
                unit: unit.to_string(),
            });
        }
        let made_up = self.is_made_up.then_some(MADE_UP);
        let notes = [made_up, self.trouble, has_old.then_some(OLD)];
        answer.notes = notes.into_iter().flatten().collect();
        (answer, has_old)
    }
}

/// The readings. Many are read on a thread of their own, so that no other source waits for them.
async fn values(body: Vec<u8>) -> Result<(Vec<u8>, Vec<Value>), Miss> {
    let is_large = body.len() > PARSED_APART;
    let work = move || {
        let values = serde_json::from_slice::<Vec<Value>>(&body);
        values
            .map(|values| (body, values))
            .map_err(|_| Miss::Nonsense)
    };
    if is_large {
        return tokio::task::spawn_blocking(work)
            .await
            .unwrap_or(Err(Miss::Nonsense));
    }
    work()
}

/// What keeps it from reading all of the hardware, in our words: what it says itself goes to every display.
fn trouble(sources: &Value) -> Option<&'static str> {
    let mut all = sources.as_array()?.iter();
    let libre = all.find(|source| source["id"] == "libre")?;
    let state = libre["state"].as_str().unwrap_or_default();
    if matches!(state, "running" | "starting") {
        return None;
    }
    Some(match libre["reason"]["code"].as_str().unwrap_or_default() {
        "noDriver" | "driverOutdated" => {
            "InfoPanel 2 has no temperature, clock and power of the processor, and no fans of the board: it needs the newest PawnIO driver for them."
        }
        "notElevated" | "driverNotLoaded" => {
            "InfoPanel 2 has no temperature, clock and power of the processor, and no fans of the board: it isn't allowed to read them. Turn on “Read all sensors” in InfoPanel."
        }
        "disabled" => "The reading of the hardware is turned off in InfoPanel 2.",
        _ => "InfoPanel 2 can't read all of the hardware now.",
    })
}

/// Makes the key that is kept from what was pasted: a token that only reads. The one in a link is good for everything, is used for
/// this once and goes nowhere else.
pub async fn key_of(typed: &Secret) -> Result<Secret, String> {
    let pasted = Pasted::read(typed.expose())?;
    if pasted.stays() {
        return Ok(pasted.token);
    }
    let client = super::programs::patient()?;
    let (port, _) = answers(&client, &pasted).await?;
    let asked = json!({ "name": TOKEN, "scopes": ["read"] });
    let made = client.post(at(port, "/api/tokens"), &pasted.token, &asked);
    let made = made.await.and_then(|body| read(&body));
    let made = made.map_err(|_| "InfoPanel 2 answers, and gives Sidegrid no key.")?;
    let token = made["token"].as_str().filter(|token| !token.is_empty());
    Ok(Secret::new(token.ok_or(NONSENSE)?))
}

async fn answers(client: &Client, pasted: &Pasted) -> Result<(u16, Value), String> {
    let all = match pasted.port {
        Some(port) => vec![port],
        None => ports(&None).await,
    };
    let found = find(client, all, &pasted.token).await;
    found.map_err(|why| match (why.code, pasted.stays()) {
        ("refused", false) => {
            "InfoPanel doesn't take this link any more: it is good until InfoPanel ends. Start it from a terminal again, and copy the new one.".into()
        }
        ("refused", true) => "InfoPanel doesn't take this token.".into(),
        _ => why.say,
    })
}

/// Asks once with what was typed, or with the key that is kept. It makes no token.
pub async fn attempt(connection: &Connection) -> Result<(), String> {
    let typed = connection.secrets.get(KEY).ok_or("Paste the link.")?;
    let pasted = Pasted::read(typed.expose())?;
    let client = super::programs::patient()?;
    answers(&client, &pasted).await.map(|_| ())
}

/// Says how its connection is doing.
pub(super) fn say(context: &Context, connection: &Connection, state: State) {
    context.connection_of(ID, &connection.id, state);
}
