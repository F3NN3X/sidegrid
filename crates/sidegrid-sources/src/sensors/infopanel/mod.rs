//! InfoPanel 2, the other program that the sensors can come from. It has an interface of its own: a list of what there is, and the
//! readings apart from it, each asked for with a key. What it says becomes the same as Rust Panel's, and everything after that is one.
//!
//! It is asked only on this PC, and only a program called `InfoPanel.exe` of this Windows user gets the key: its port is
//! another one at each start.
mod door;
mod key;
mod names;
mod pasted;

use super::programs::{Client, Miss, Not};
use super::wire::{Answer, MOST, PARSED_APART, Sensor};
use crate::connection::{Connection, Secret};
use crate::host::Context;
use crate::reading::{State, Stop};
use door::Door;
pub use door::StandIns;
pub use key::{LEFT, attempt, key_of};
use names::Entry;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::task::JoinHandle;

/// What its connection belongs to, and the secret in it.
pub const ID: &str = "infopanel";
pub const KEY: &str = "key";
/// Where it is, in the settings and in the list of programs. Its port changes, and this name stays: it is always this PC.
pub(super) const PLACE: &str = "http://infopanel-2.localhost";
/// The version of its interface that is known here. It only goes up when an older program can't go on.
const PROTOCOL: u64 = 2;
/// How long a reading that InfoPanel calls old is still shown: as long as one that doesn't come at all.
const KEPT: Duration = Duration::from_secs(12);
/// How often it is asked how its own sources are doing, and whether what is gone from the readings is gone from the list.
const SELDOM: Duration = Duration::from_secs(60);
/// The readings wait this long for how its sources are doing, and no longer. What takes the driver is empty until that is known.
const HELD_UP: Duration = Duration::from_millis(300);
/// After this many tries without an answer to that, it is said, and it is asked less often.
const TRIES: u32 = 3;
const LESS_OFTEN: Duration = Duration::from_secs(10);

const NOT_RUNNING: &str =
    "InfoPanel 2 isn't running on this PC. Start it, and Sidegrid connects by itself.";
const REFUSED: &str = "InfoPanel 2 doesn't take Sidegrid's key any more. Open InfoPanel 2 under Connections, and paste a new link.";
const OTHER_VERSION: &str = "This InfoPanel speaks in another way than Sidegrid knows. Look whether there is a newer Sidegrid.";
const NONSENSE: &str = "InfoPanel 2 answers, and Sidegrid can't read what it says.";
const NOT_CONNECTED: &str = "InfoPanel 2 isn't connected. Connect it under Connections.";
const MADE_UP: &str = "InfoPanel 2 was started to try it out: its readings are made up.";
const SILENT: &str = "InfoPanel 2 doesn't say how its sensors are doing.";
const OLD: &str = "InfoPanel 2 has nothing new of some readings, and they are left out.";

/// The one connection there can be.
pub(super) fn connection(context: &Context) -> Option<Connection> {
    context.connections_of(ID).into_iter().next()
}

fn read(body: &[u8]) -> Result<Value, Miss> {
    serde_json::from_slice(body).map_err(|_| Miss::Nonsense)
}

/// What it says of itself, to this key.
async fn session(client: &Client, door: &Door, key: &Secret) -> Result<Value, Miss> {
    door.is_well(client).await?;
    read(&door.ask(client, "/api/session", key).await?)
}

/// Where it answers to this key, and what it says of itself. Else what is wrong, of the port that says most.
async fn find(client: &Client, all: Vec<Door>, key: &Secret) -> Result<(Door, Value), Stop> {
    let mut not = Not::Nobody;
    for door in all {
        match session(client, &door, key).await {
            Ok(own) if own["protocol"] == PROTOCOL => return Ok((door, own)),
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
    let (_, own) = find(client, door::all(&None).await, key).await.ok()?;
    Some(title(&own))
}

/// What it calls itself, and how many readings it has. Else what is wrong.
pub(super) async fn count(
    client: &Client,
    connection: Option<&Connection>,
) -> Result<(String, usize), String> {
    let opened = Reader::open(client, connection.cloned(), &None).await;
    let (_, told) = opened.map_err(|why| why.say)?;
    let title = title_of(client, connection).await;
    let title = title.unwrap_or_else(|| "InfoPanel 2".into());
    Ok((title, told.answer.sensors.len()))
}

/// Its list, with the names that the sensors have here.
struct List {
    /// The key and the name here, and the unit and whether it is a number, by its own key. None: it isn't for us, such as a picture.
    all: HashMap<String, Option<Listed>>,
    asked: Instant,
    /// How many readings there were then.
    readings: usize,
    /// How many of it were too many to be taken.
    cut: usize,
}

struct Listed {
    key: String,
    name: String,
    unit: String,
    is_number: bool,
    /// It takes the driver to read it.
    is_guarded: bool,
}

fn text(of: &Value, key: &str) -> String {
    of[key].as_str().unwrap_or_default().to_string()
}

type Named = HashMap<String, Option<Listed>>;

/// The list by the keys that InfoPanel has, and how many of it were too many.
fn listed(list: &Value) -> Result<(Named, usize), Miss> {
    let list = list.as_array().ok_or(Miss::Nonsense)?;
    let cut = list.len().saturating_sub(MOST);
    let list = &list[..list.len() - cut];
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
            is_guarded: is_guarded(&text(of, "key")),
        })
    };
    let all = entries.iter().map(|e| e.key.clone()).zip(named.map(one));
    Ok((all.collect(), cut))
}

/// One answer: what came, and what was made of it.
pub(super) struct Told {
    body: Vec<u8>,
    pub answer: Arc<Answer>,
    /// Some of it is too old, or soon will be, so the same body can mean something else later.
    has_old: bool,
    /// What takes the driver was left out.
    is_shut: bool,
}

impl PartialEq for Told {
    fn eq(&self, other: &Self) -> bool {
        let is_said = self.answer.notes == other.answer.notes;
        !self.has_old && is_said && self.is_shut == other.is_shut && self.body == other.body
    }
}

/// InfoPanel 2 at one port, for as long as it answers there.
pub(super) struct Reader {
    pub connection: Connection,
    key: Secret,
    door: Door,
    stand_ins: StandIns,
    /// The last request failed, so it is looked for again before the next one.
    is_lost: bool,
    is_made_up: bool,
    list: Option<List>,
    /// Keys that have a reading and are in no list, as it was when that was asked for last.
    missing: HashSet<String>,
    /// What is wrong with its own sources.
    trouble: Option<&'static str>,
    /// It has no driver, or that isn't known: what takes one is 0 there and says that it is live.
    is_shut: bool,
    /// The request for how they are doing, while it is on its way.
    asking: Option<JoinHandle<Result<Value, Miss>>>,
    /// How many of those failed, one after the other.
    failed: u32,
    /// Not asked again before this. None: with the next readings.
    looks_at: Option<Instant>,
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
        let (door, own) = find(client, door::all(stand_ins).await, &key).await?;
        let mut reader = Self {
            connection,
            key,
            door,
            stand_ins: stand_ins.clone(),
            is_lost: false,
            is_made_up: own["mock"] == true,
            list: None,
            missing: HashSet::new(),
            trouble: None,
            is_shut: true,
            asking: None,
            failed: 0,
            looks_at: None,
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

    /// The readings as they are now. After one that failed it is looked for again: it can be at another port by then.
    pub async fn next(&mut self, client: &Client) -> Result<Arc<Told>, Miss> {
        if self.is_lost {
            let all = door::all(&self.stand_ins).await;
            // What is wrong is said by who looks for it from the beginning.
            let found = find(client, all, &self.key).await;
            let (door, own) = found.map_err(|_| Miss::Gone("it isn't found".into()))?;
            self.door = door;
            self.is_made_up = own["mock"] == true;
            self.list = None;
            // It can have been started in another way.
            self.is_shut = true;
            self.asking = None;
            self.failed = 0;
            self.looks_at = None;
        }
        let told = self.told(client).await;
        self.is_lost = told.is_err();
        told
    }

    /// The list is only asked for when the readings have something that isn't in it, or for some time less.
    async fn told(&mut self, client: &Client) -> Result<Arc<Told>, Miss> {
        let body = self.ask(client, "/api/sensors/values").await?;
        let (body, values) = values(body).await?;
        let is_new = |v: &Value| {
            let key = v["key"].as_str().unwrap_or_default();
            let list = self.list.as_ref();
            !self.missing.contains(key) && list.is_none_or(|list| !list.all.contains_key(key))
        };
        let has_less = |list: &List| values.len() < list.readings && list.asked.elapsed() >= SELDOM;
        let is_other = self.list.as_ref().is_none_or(has_less) || values.iter().any(is_new);
        if is_other {
            let list = self.ask(client, "/api/sensors").await?;
            let (all, cut) = apart(list.len(), move || listed(&read(&list)?)).await?;
            let keys = values.iter().filter_map(|v| v["key"].as_str());
            let missing = keys.filter(|key| !all.contains_key(*key));
            self.missing = missing.map(str::to_string).collect();
            self.list = Some(List {
                all,
                asked: Instant::now(),
                readings: values.len(),
                cut,
            });
        }
        self.look(client).await;
        let (answer, has_old) = self.answer(&values, Instant::now());
        Ok(Arc::new(Told {
            body,
            answer: Arc::new(answer),
            has_old,
            is_shut: self.is_shut,
        }))
    }

    /// Asks how its sources are doing when it is time. The readings are good without it, but for what takes the driver.
    async fn look(&mut self, client: &Client) {
        if self.asking.is_none() {
            if self.looks_at.is_some_and(|at| Instant::now() < at) {
                return;
            }
            let (client, door, key) = (client.clone(), self.door.clone(), self.key.clone());
            let asking = tokio::spawn(async move {
                read(&door.ask(&client, "/api/sensors/sources", &key).await?)
            });
            // Only the readings that it was asked with wait for it.
            let _ = tokio::time::timeout(HELD_UP, async {
                while !asking.is_finished() {
                    tokio::time::sleep(Duration::from_millis(5)).await;
                }
            })
            .await;
            self.asking = Some(asking);
        }
        let Some(asking) = self.asking.take_if(|asking| asking.is_finished()) else {
            return;
        };
        let Ok(Ok(sources)) = asking.await else {
            self.failed += 1;
            self.looks_at = (self.failed >= TRIES).then(|| Instant::now() + LESS_OFTEN);
            return;
        };
        self.failed = 0;
        // What it has can still be 0 then.
        if libre(&sources).is_some_and(|libre| libre["state"] == "starting") {
            self.looks_at = None;
            return;
        }
        self.looks_at = Some(Instant::now() + SELDOM);
        self.trouble = trouble(&sources);
        self.is_shut = is_shut(&sources);
    }

    async fn ask(&self, client: &Client, path: &str) -> Result<Vec<u8>, Miss> {
        self.door.ask(client, path, &self.key).await
    }

    fn answer(&mut self, values: &[Value], now: Instant) -> (Answer, bool) {
        let mut answer = Answer::default();
        let mut has_old = false;
        // One was old for so long that it isn't shown any more.
        let mut is_gone = false;
        let Some(list) = &self.list else {
            return (answer, has_old);
        };
        answer.cut = list.cut;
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
            let value = value.filter(|_| !(self.is_shut && listed.is_guarded));
            let value = value.filter(|v| match v["status"].as_str() {
                Some("live" | "simulated") => {
                    self.live.insert(own.clone(), now);
                    true
                }
                // The last one that it had.
                Some("stale") => {
                    has_old = true;
                    let last = self.live.get(own);
                    let is_kept = last.is_some_and(|last| now.duration_since(*last) < KEPT);
                    is_gone |= !is_kept;
                    is_kept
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
        let silent = (self.failed >= TRIES).then_some(SILENT);
        let notes = [made_up, self.trouble.or(silent), is_gone.then_some(OLD)];
        answer.notes = notes.into_iter().flatten().collect();
        (answer, has_old)
    }
}

/// The readings, with what they were read from.
async fn values(body: Vec<u8>) -> Result<(Vec<u8>, Vec<Value>), Miss> {
    let length = body.len();
    let work = move || {
        let values = serde_json::from_slice(&body).map_err(|_| Miss::Nonsense)?;
        Ok((body, values))
    };
    apart(length, work).await
}

/// Reads an answer. A large one is read on a thread of its own, so that no other source waits for it.
async fn apart<T: Send + 'static>(
    length: usize,
    work: impl FnOnce() -> Result<T, Miss> + Send + 'static,
) -> Result<T, Miss> {
    if length <= PARSED_APART {
        return work();
    }
    let done = tokio::task::spawn_blocking(work).await;
    done.unwrap_or(Err(Miss::Nonsense))
}

/// The devices that LibreHardwareMonitor reads through its driver, as its identifiers begin: processors, and the chips of the board.
const GUARDED: [&str; 4] = ["amdcpu", "intelcpu", "lpc", "motherboard"];

/// Whether this can only be read with the driver. The loads come from Windows.
fn is_guarded(key: &str) -> bool {
    let mut parts = key.strip_prefix("libre:/").unwrap_or_default().split('/');
    GUARDED.contains(&parts.next().unwrap_or_default()) && !parts.any(|part| part == "load")
}

fn libre(sources: &Value) -> Option<&Value> {
    let mut all = sources.as_array()?.iter();
    all.find(|source| source["id"] == "libre")
}

/// Whether it reads the hardware without its driver.
fn is_shut(sources: &Value) -> bool {
    let code = libre(sources).and_then(|libre| libre["reason"]["code"].as_str());
    let without = [
        "noDriver",
        "driverOutdated",
        "notElevated",
        "driverNotLoaded",
    ];
    code.is_some_and(|code| without.contains(&code))
}

/// What keeps it from reading all of the hardware, in our words: what it says itself goes to every display.
fn trouble(sources: &Value) -> Option<&'static str> {
    let libre = libre(sources)?;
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

/// Says how its connection is doing.
pub(super) fn say(context: &Context, connection: &Connection, state: State) {
    context.connection_of(ID, &connection.id, state);
}
