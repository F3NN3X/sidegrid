//! How long some hosts take to answer. Each is a place that the user saved: a host, a port and how often. A try opens a TCP connection
//! and closes it, so it sends nothing, reads nothing and needs no rights. The name is looked up first, and that time isn't counted.
//!
//! A host is tried once when it is saved or the program starts, and after that only while somebody looks at one of its values.
#[cfg(test)]
mod tests;
mod ways;

use crate::host::{Context, Run, Source};
use crate::reading::{Reading, State, finite};
use crate::ticker::every;
use crate::{Connection, Stop};
use futures_util::stream::{FuturesUnordered, StreamExt};
use serde_json::Value;
use std::collections::{BTreeMap, VecDeque};
use std::net::Ipv6Addr;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use tokio::time::Instant;
use ways::{Said, Ways, Windows, probe};

/// The most hosts that are tried, and the most tries in a minute of all of them together.
const MOST: usize = 8;
const TRIES: usize = 240;
const MINUTE: Duration = Duration::from_secs(60);
const PORT: u16 = 443;
/// Seconds between two tries of a host.
const EVERY: (u64, u64) = (2, 60);
const EVERY_UNSAID: u64 = 5;
/// The tries that the average, the jitter and the loss are of.
const WINDOW: usize = 20;
/// How often it is looked which hosts are due, and who looks at them.
const TICK: Duration = Duration::from_secs(1);
/// When there was no tick for this long, the PC slept.
const SLEPT: Duration = Duration::from_secs(10);
/// After that the network has this long to come back before a host counts as gone.
const WAKING: Duration = Duration::from_secs(20);
/// What is published of each host.
const FIELDS: [&str; 6] = ["name", "ms", "mean", "jitter", "lost", "state"];

const NO_HOST: &str = "This is not the name or the address of a host.";
const TOO_MANY: &str = "Only the first eight hosts are tried.";
const BUSY: &str = "Too many tries in a minute. Try again later.";

pub struct Ping<W: Ways = Windows>(Arc<W>);

impl Default for Ping {
    fn default() -> Self {
        Self(Arc::new(Windows))
    }
}

#[derive(Debug, Clone, PartialEq)]
struct Target {
    host: String,
    port: u16,
    every: Duration,
}

impl Target {
    /// None when what was typed is no host. One in a file can be anything.
    fn of(connection: &Connection) -> Option<Self> {
        let host = connection.text("host")?.trim();
        let whole = |field: &str, from: u64, to: u64| {
            let number = connection.number(field)?;
            Some((number.round() as u64).clamp(from, to))
        };
        is_host(host).then(|| Self {
            host: host.to_string(),
            port: whole("port", 1, u64::from(u16::MAX)).map_or(PORT, |port| port as u16),
            every: Duration::from_secs(whole("every", EVERY.0, EVERY.1).unwrap_or(EVERY_UNSAID)),
        })
    }
}

/// Letters, digits, dashes and dots, or an address: nothing with a path, a port, a password or a space in it.
fn is_host(host: &str) -> bool {
    if host.contains(':') {
        return host.parse::<Ipv6Addr>().is_ok();
    }
    let is_part = |part: &str| {
        (1..=63).contains(&part.len())
            && !part.starts_with('-')
            && !part.ends_with('-')
            && part
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
    };
    host.len() <= 253 && host.split('.').all(is_part)
}

/// Whether one more try fits in this minute. Counted when it does.
fn turn() -> bool {
    static TRIED: Mutex<VecDeque<Instant>> = Mutex::new(VecDeque::new());
    let mut tried = TRIED.lock().unwrap_or_else(PoisonError::into_inner);
    while tried.front().is_some_and(|at| at.elapsed() >= MINUTE) {
        tried.pop_front();
    }
    let fits = tried.len() < TRIES;
    if fits {
        tried.push_back(Instant::now());
    }
    fits
}

/// Tries a host once that isn't saved.
pub(crate) async fn attempt(connection: &Connection) -> Result<(), String> {
    let target = Target::of(connection).ok_or(NO_HOST)?;
    if !turn() {
        return Err(BUSY.into());
    }
    match probe(&Windows, &target.host, target.port).await {
        Said::Answer(_) => Ok(()),
        said => Err(say(said).into()),
    }
}

fn word(said: Said) -> &'static str {
    match said {
        Said::Answer(_) => "ok",
        Said::Nothing => "no-answer",
        Said::NoName | Said::Unknown => "not-found",
        Said::NoNetwork => "no-network",
    }
}

fn say(said: Said) -> &'static str {
    match said {
        Said::Answer(_) => "",
        Said::Nothing => "It doesn't answer on this port. It may be off, or nothing listens there.",
        Said::NoName => "There is no host by this name.",
        Said::Unknown => "This name couldn't be looked up.",
        Said::NoNetwork => "This PC has no working network right now.",
    }
}

/// A host that is tried, and what came of it.
struct Host {
    connection: Connection,
    target: Target,
    /// The last tries that reached for the host. None: it didn't answer.
    window: VecDeque<Option<f64>>,
    said: Option<Said>,
    next: Instant,
    /// It is tried also when nobody looks.
    is_new: bool,
    is_out: bool,
}

impl Host {
    fn new(connection: &Connection, target: Target) -> Self {
        Self {
            connection: connection.clone(),
            target,
            window: VecDeque::new(),
            said: None,
            next: Instant::now(),
            is_new: true,
            is_out: false,
        }
    }

    /// What was before the PC slept says nothing of now.
    fn wake(&mut self) {
        self.window.clear();
        self.said = None;
        self.next = Instant::now();
    }

    fn take(&mut self, said: Said) {
        self.said = Some(said);
        // Without a network or a name nobody tried the host, so it isn't lost either.
        match said {
            Said::Answer(ms) => self.window.push_back(Some(ms)),
            Said::Nothing => self.window.push_back(None),
            Said::NoName | Said::Unknown | Said::NoNetwork => {}
        }
        while self.window.len() > WINDOW {
            self.window.pop_front();
        }
    }

    fn value(&self, field: &str) -> Value {
        let mean = |all: Vec<f64>| {
            let count = all.len() as f64;
            (!all.is_empty()).then(|| all.iter().sum::<f64>() / count)
        };
        let number = match field {
            "name" => return self.connection.title.as_str().into(),
            "state" => return self.said.map_or("waiting", word).into(),
            "ms" => match self.said {
                Some(Said::Answer(ms)) => Some(ms),
                _ => None,
            },
            "mean" => mean(self.window.iter().flatten().copied().collect()),
            // How much two answers in a row differ.
            "jitter" => {
                let pairs = self.window.iter().zip(self.window.iter().skip(1));
                mean(
                    pairs
                        .filter_map(|(a, b)| Some((*a)? - (*b)?))
                        .map(f64::abs)
                        .collect(),
                )
            }
            _ => mean(
                self.window
                    .iter()
                    .map(|one| if one.is_none() { 100.0 } else { 0.0 })
                    .collect(),
            ),
        };
        number.map_or(Value::Null, |n| finite((n * 10.0).round() / 10.0))
    }
}

/// The hosts that are saved. One that is the same as before goes on.
fn hosts_of(connections: &[Connection], mut old: Vec<Host>, context: &Context) -> Vec<Host> {
    let mut hosts = Vec::new();
    for connection in connections {
        let no = |code: &str, say: &str| {
            let (code, say) = (code.to_string(), say.to_string());
            context.connection(&connection.id, State::Stopped { code, say });
        };
        let Some(target) = Target::of(connection) else {
            no("ping.host", NO_HOST);
            continue;
        };
        if hosts.len() == MOST {
            no("ping.most", TOO_MANY);
            continue;
        }
        let same = old.iter().position(|h| h.connection == *connection);
        hosts.push(match same {
            Some(at) => old.swap_remove(at),
            None => Host::new(connection, target),
        });
    }
    hosts
}

/// What all of them publish, with the id of the host that each is of: each as `ping.<id>.*`, and the first also as `ping.*`.
fn values_of(hosts: &[Host]) -> BTreeMap<String, (&str, Value)> {
    let mut all = BTreeMap::new();
    for (i, host) in hosts.iter().enumerate() {
        let id = host.connection.id.as_str();
        for field in FIELDS {
            let value = host.value(field);
            if i == 0 {
                all.insert(format!("ping.{field}"), (id, value.clone()));
            }
            all.insert(format!("ping.{id}.{field}"), (id, value));
        }
    }
    all
}

/// Publishes what is another value, has those go that are no more, and says all of the host again that was tried. What is known of the
/// others gets old: nobody measured it now.
fn publish(
    context: &Context,
    hosts: &[Host],
    last: &mut BTreeMap<String, Value>,
    tried: Option<&str>,
) {
    let new = values_of(hosts);
    let gone = last.keys().filter(|name| !new.contains_key(*name));
    let mut readings: Vec<Reading> = gone.map(Reading::empty).collect();
    let is_news =
        |name: &str, id: &str, value: &Value| tried == Some(id) || last.get(name) != Some(value);
    let news = new
        .iter()
        .filter(|(name, (id, value))| is_news(name, id, value));
    readings.extend(news.map(|(name, (_, value))| Reading::new(name, value.clone())));
    if !readings.is_empty() {
        context.publish(readings);
    }
    *last = new
        .into_iter()
        .map(|(name, (_, value))| (name, value))
        .collect();
}

fn is_seen(context: &Context, host: &Host, is_first: bool) -> bool {
    context.wanted(&format!("ping.{}.*", host.connection.id))
        || is_first && FIELDS.iter().any(|f| context.wanted(&format!("ping.{f}")))
}

impl<W: Ways> Source for Ping<W> {
    fn id(&self) -> &'static str {
        "ping"
    }

    fn declares(&self) -> &'static [&'static str] {
        &["ping"]
    }

    fn run<'a>(&'a self, context: &'a Context) -> Run<'a> {
        Box::pin(self.read(context))
    }
}

impl<W: Ways> Ping<W> {
    async fn read(&self, context: &Context) -> Result<(), Stop> {
        let mut hosts = hosts_of(&context.connections(), Vec::new(), context);
        let mut last = BTreeMap::new();
        let mut tries = FuturesUnordered::new();
        let mut ticker = every(TICK);
        let mut ticked = Instant::now();
        let mut woke: Option<Instant> = None;
        context.state(State::Ok { note: None });
        publish(context, &hosts, &mut last, None);
        loop {
            tokio::select! {
                _ = ticker.tick() => {}
                () = context.changed() => {
                    hosts = hosts_of(&context.connections(), hosts, context);
                    publish(context, &hosts, &mut last, None);
                }
                Some((connection, started, said)) = tries.next() => {
                    let own = hosts.iter_mut().find(|h| h.connection == connection);
                    let Some(host) = own else { continue };
                    host.is_out = false;
                    // It was out while the PC slept, or the network is only coming back: no answer means nothing then.
                    let is_waking = woke.is_some_and(|at| started - at.min(started) < WAKING);
                    let is_answer = matches!(said, Said::Answer(_));
                    if started.elapsed() >= SLEPT || (is_waking && !is_answer) {
                        continue;
                    }
                    if host.said.map(|s| (word(s), say(s))) != Some((word(said), say(said))) {
                        context.connection(&connection.id, if is_answer {
                            State::Ok { note: None }
                        } else {
                            State::Stopped { code: format!("ping.{}", word(said)), say: say(said).into() }
                        });
                    }
                    host.take(said);
                    publish(context, &hosts, &mut last, Some(&connection.id));
                    continue;
                }
                () = context.stopped() => return Ok(()),
            }
            let now = Instant::now();
            if now - ticked >= SLEPT {
                woke = Some(now);
                hosts.iter_mut().for_each(Host::wake);
                publish(context, &hosts, &mut last, None);
            }
            ticked = now;
            for (i, host) in hosts.iter_mut().enumerate() {
                let is_due = !host.is_out && host.next <= now;
                if !is_due || !(host.is_new || is_seen(context, host, i == 0)) || !turn() {
                    continue;
                }
                // Nobody looked for a while: what was tried before that is not of now.
                if now - host.next >= SLEPT {
                    host.window.clear();
                }
                host.next = now + host.target.every;
                (host.is_new, host.is_out) = (false, true);
                let (ways, target) = (Arc::clone(&self.0), host.target.clone());
                let connection = host.connection.clone();
                tries.push(async move {
                    let said = probe(ways.as_ref(), &target.host, target.port).await;
                    (connection, now, said)
                });
            }
        }
    }
}
