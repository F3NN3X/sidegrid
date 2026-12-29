//! Reads devices that speak SNMP: a NAS, a switch, a router, a UPS. Only for plugins, and only what their plugin.json lists.
//!
//! It can't change anything on a device: the only messages it can write are Get, GetNext and GetBulk ([`ber`]). A device is asked only on the
//! user's own network ([`crate::net`]), one question after the other, and what is never answered ends by itself.
#[cfg(any(test, feature = "stand-in"))]
pub mod agent;
pub mod ber;
mod rates;
mod talk;
pub mod usm;

pub use rates::Rates;

use crate::connection::Secret;
use crate::net::{Fail as NetFail, Net};
use ber::{Oid, Value};
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;
use talk::{Ask, Engine, Talk};
use tokio::sync::{Mutex, Semaphore};
use tokio::time::timeout;
use usm::{Seal, Sign};

/// Where devices listen, unless somebody typed another one.
pub const PORT: u16 = 161;
/// So many devices are asked at once.
const AT_ONCE: usize = 8;
static TURNS: Semaphore = Semaphore::const_new(AT_ONCE);
/// So many values go in a question, and so many rows. Devices with little memory can do no more.
const VALUES: usize = 32;
const ROWS: usize = 25;
const VALUES_OF_ROWS: usize = 128;
/// All that is kept of a table, in bytes. As much as is read of an answer of the web.
const LARGEST: usize = 4 * 1024 * 1024;
/// The longest that a table may take.
const TABLE: Duration = Duration::from_secs(10);
/// How long the device has been on, which every rate needs: `sysUpTime`, without its last part.
const UPTIME: [u32; 8] = [1, 3, 6, 1, 2, 1, 1, 3];
/// The largest number that every script can hold as it is.
const LARGEST_NUMBER: u64 = 1 << 53;

pub struct User {
    pub name: String,
    pub sign: (Sign, Secret),
    pub seal: Option<(Seal, Secret)>,
}

/// Who asks.
pub enum Who {
    /// v2c: a word that anybody on the network can read.
    Community(Secret),
    /// v3.
    User(User),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fail {
    /// The name isn't found.
    NoName,
    /// It isn't on the user's own network.
    Elsewhere,
    Silent,
    /// It doesn't know the user, or the passwords aren't right.
    User,
    NotAllowed,
    /// It answers with something that is of no use.
    Broken,
    /// It is too much for one answer.
    Large,
    /// It doesn't have this one, counted from the first that was asked for.
    Lacks(usize),
}

/// A value, and how long the device had been on, when that was asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub value: Value,
    pub at: Option<u32>,
}

const NOTHING: Found = Found {
    value: Value::None,
    at: None,
};

impl Found {
    /// About how many bytes it takes.
    fn size(&self) -> usize {
        let more = match &self.value {
            Value::Octets(bytes) | Value::Opaque(bytes) => bytes.len(),
            Value::Oid(parts) => size_of_val(&parts[..]),
            _ => 0,
        };
        size_of::<Self>() + more
    }

    /// As a script gets it. What the device doesn't have is null, and never a zero.
    pub fn told(&self) -> Json {
        match &self.value {
            Value::Integer(n) => match n.unsigned_abs() > LARGEST_NUMBER {
                true => n.to_string().into(),
                false => json!(n),
            },
            Value::Counter(n) | Value::Gauge(n) => json!(n),
            Value::LargeCounter(n) if *n > LARGEST_NUMBER => n.to_string().into(),
            Value::LargeCounter(n) => json!(n),
            Value::Ticks(n) => json!(f64::from(*n) / 100.0),
            Value::Octets(bytes) => text(bytes),
            Value::Opaque(bytes) => hex(bytes),
            Value::Oid(parts) => dotted(parts).into(),
            Value::Address(bytes) => std::net::Ipv4Addr::from(*bytes).to_string().into(),
            Value::Null | Value::None | Value::End => Json::Null,
        }
    }
}

fn hex(bytes: &[u8]) -> Json {
    let hex: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    json!({ "hex": hex })
}

/// A device doesn't say whether something is text. What no text has in it, such as the address of a network card, comes as its bytes.
fn text(bytes: &[u8]) -> Json {
    // Some end a text as C does.
    let end = bytes
        .iter()
        .rposition(|byte| *byte != 0)
        .map_or(0, |at| at + 1);
    let is_odd = |c: char| c.is_control() && !matches!(c, '\t' | '\r' | '\n');
    match std::str::from_utf8(&bytes[..end]) {
        Ok(text) if !text.contains(is_odd) && (end > 0 || bytes.is_empty()) => text.into(),
        _ => hex(bytes),
    }
}

fn dotted(parts: &[u32]) -> String {
    let parts: Vec<_> = parts.iter().map(u32::to_string).collect();
    parts.join(".")
}

/// `1.3.6.1.2.1.1.5.0`, as plugin.json has it.
pub fn parsed(dotted: &str) -> Option<Oid> {
    dotted.split('.').map(|part| part.parse().ok()).collect()
}

/// Why a table ended before the device was done.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cut {
    /// It has more rows than are asked for.
    Most,
    /// It came back to what it had said already.
    Circle,
}

#[derive(Debug, Default)]
pub struct Table {
    /// By what stands behind the column: each has a value for every column that was asked for.
    pub rows: BTreeMap<Oid, Vec<Found>>,
    pub cut: Option<Cut>,
}

impl Table {
    /// The index of a row as a script gets it.
    pub fn index(index: &[u32]) -> String {
        dotted(index)
    }
}

/// The way to one device. No `Debug`: there are keys in it.
pub struct Device {
    net: Arc<Net>,
    host: String,
    port: u16,
    who: Who,
    /// Held for as long as it is asked: never two questions at once.
    known: Mutex<Option<(SocketAddr, Option<Engine>)>>,
}

impl Device {
    pub fn new(net: Arc<Net>, host: &str, port: u16, who: Who) -> Self {
        Self {
            net,
            host: host.to_string(),
            port,
            who,
            known: Mutex::default(),
        }
    }

    /// Begins to ask, once it is this one's turn. The name is looked up each time: a device can have another address tomorrow.
    async fn talk<T>(
        &self,
        ask: impl AsyncFnOnce(&mut Talk<'_>) -> Result<T, Fail>,
    ) -> Result<T, Fail> {
        let mut known = self.known.lock().await;
        let _turn = TURNS.acquire().await.map_err(|_| Fail::Silent)?;
        let to = self.net.near(&self.host, self.port).await;
        let to = to.map_err(|fail| match fail {
            NetFail::Error(_) => Fail::NoName,
            _ => Fail::Elsewhere,
        })?;
        if known.as_ref().is_none_or(|(at, _)| *at != to) {
            *known = Some((to, None));
        }
        let (_, engine) = known.get_or_insert((to, None));
        ask(&mut Talk::new(to, &self.who, engine).await?).await
    }

    /// Reads these, each on its own. `timed`: with how long the device has been on.
    pub async fn get(&self, all: &[Oid], timed: bool) -> Result<Vec<Found>, Fail> {
        self.talk(async |talk| get(talk, all, timed).await).await
    }

    /// Reads these columns of a table, at most so many rows.
    pub async fn table(
        &self,
        entry: &[u32],
        columns: &[u32],
        most: usize,
        timed: bool,
    ) -> Result<Table, Fail> {
        self.talk(async |talk| {
            let read = table(talk, entry, columns, most, timed);
            timeout(TABLE, read).await.unwrap_or(Err(Fail::Silent))
        })
        .await
    }
}

/// How long the device has been on, when that is what this is.
fn uptime((name, value): &ber::Bind) -> Option<u32> {
    match value {
        Value::Ticks(ticks) if name.starts_with(&UPTIME) => Some(*ticks),
        _ => None,
    }
}

async fn get(talk: &mut Talk<'_>, all: &[Oid], timed: bool) -> Result<Vec<Found>, Fail> {
    let mut found = vec![NOTHING; all.len()];
    let mut left: Vec<usize> = (0..all.len()).collect();
    let mut at_once = VALUES - 1;
    let mut clock = timed.then(|| [&UPTIME[..], &[0]].concat());
    while !left.is_empty() {
        let some = &left[..left.len().min(at_once)];
        let names = some.iter().map(|at| all[*at].clone());
        let names = clock.iter().cloned().chain(names).collect();
        match talk.ask(Ask::Get(names)).await {
            Ok(binds) => {
                let at = clock.as_ref().and(binds.first()).and_then(uptime);
                for own in some {
                    let bind = binds.iter().find(|(name, _)| *name == all[*own]);
                    if let Some((_, value)) = bind {
                        let value = value.clone();
                        found[*own] = Found { value, at };
                    }
                }
                left.drain(..some.len());
            }
            Err(Fail::Large) if some.len() > 1 => at_once = some.len() / 2,
            Err(Fail::Lacks(which)) => match which.checked_sub(usize::from(clock.is_some())) {
                None => clock = None,
                Some(which) if which < some.len() => {
                    left.remove(which);
                }
                Some(_) => return Err(Fail::Broken),
            },
            Err(fail) => return Err(fail),
        }
    }
    Ok(found)
}

/// One column on the way down.
struct Column {
    whole: Oid,
    /// The last one that was read. None: there is no more.
    at: Option<Oid>,
    rows: usize,
}

async fn table(
    talk: &mut Talk<'_>,
    entry: &[u32],
    columns: &[u32],
    most: usize,
    timed: bool,
) -> Result<Table, Fail> {
    let mut table = Table::default();
    let begin = |column: &u32| {
        let whole = [entry, &[*column]].concat();
        Column {
            at: Some(whole.clone()),
            whole,
            rows: 0,
        }
    };
    let mut all: Vec<Column> = columns.iter().map(begin).collect();
    let mut times = (VALUES_OF_ROWS / columns.len().max(1)).clamp(1, ROWS);
    // A question has no more names than that, so with many columns some wait until others are done.
    let mut widest = VALUES - usize::from(timed);
    let mut size = 0;
    loop {
        let open = (0..all.len()).filter(|own| all[*own].at.is_some());
        let open: Vec<usize> = open.take(widest).collect();
        if open.is_empty() {
            break;
        }
        let ask = Ask::After {
            first: timed.then(|| UPTIME.to_vec()),
            others: open.iter().filter_map(|own| all[*own].at.clone()).collect(),
            times,
        };
        let binds = match talk.ask(ask).await {
            Err(Fail::Large) if times > 1 => {
                times /= 2;
                continue;
            }
            Err(Fail::Large) if open.len() > 1 => {
                widest = open.len() / 2;
                continue;
            }
            // Nothing comes after it.
            Err(Fail::Lacks(which)) => {
                let which = which.checked_sub(usize::from(timed));
                let own = which.and_then(|which| open.get(which));
                all[*own.ok_or(Fail::Broken)?].at = None;
                continue;
            }
            binds => binds?,
        };
        let at = binds.first().filter(|_| timed).and_then(uptime);
        let binds = binds.into_iter().skip(usize::from(timed));
        let mut is_none = true;
        for (own, (name, value)) in open.iter().cycle().zip(binds) {
            is_none = false;
            let place = *own;
            let own = &mut all[place];
            let Some(before) = &own.at else { continue };
            let index = name.strip_prefix(&own.whole[..]);
            let index = index.filter(|index| !index.is_empty() && value != Value::End);
            let Some(index) = index.map(<[u32]>::to_vec) else {
                own.at = None;
                continue;
            };
            if name <= *before {
                table.cut = Some(Cut::Circle);
                own.at = None;
                continue;
            }
            if own.rows == most {
                table.cut = table.cut.or(Some(Cut::Most));
                own.at = None;
                continue;
            }
            own.rows += 1;
            own.at = Some(name);
            let found = Found { value, at };
            size += found.size() + size_of_val(&index[..]);
            if size > LARGEST {
                return Err(Fail::Large);
            }
            let row = table.rows.entry(index);
            row.or_insert_with(|| vec![NOTHING; columns.len()])[place] = found;
        }
        if is_none {
            break;
        }
    }
    while table.rows.len() > most {
        table.cut = table.cut.or(Some(Cut::Most));
        table.rows.pop_last();
    }
    Ok(table)
}

#[cfg(test)]
mod tests;
