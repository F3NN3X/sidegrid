//! What only Windows knows about this PC: how long it has been on, its network cards, its main display, and the programs that use
//! the most and which of them is in front. The calls are made on threads that may wait (`win/system.rs`), and what they say is turned into values here.
pub mod front;
mod programs;
#[cfg(test)]
mod tests;

use crate::blocking::Calls;
use crate::host::{Context, Run, Source, turned};
use crate::reading::{Reading, State};
use crate::ticker::every;
use front::Front;
use programs::Sampler;
use serde_json::{Value, json};
use std::sync::Arc;
use std::time::Duration;
use tokio::time::Instant;

/// Every name this source publishes. No other source publishes one of them.
pub const NAMES: [&str; 9] = [
    "pc.uptime",
    "net.cards",
    "net.kind",
    "programs",
    "programs.count",
    "programs.threads",
    "programs.front",
    "display.size",
    "display.hz",
];

/// The uptime is published this often: the server lets a value go empty that is not published again within 12 s.
const UPTIME_EVERY: Duration = Duration::from_secs(5);
/// The cards and the display are looked at, and published again from what was read last, this often while a page wants them.
const NETWORK_EVERY: Duration = Duration::from_secs(3);
/// What was read last is still said for this long when a look fails; then it is empty.
const LAST_GOOD: Duration = Duration::from_secs(60);
const PROGRAMS_EVERY: Duration = Duration::from_secs(2);
/// The first look knows no percentages yet, and somebody waits for them.
const PROGRAMS_AGAIN: Duration = Duration::from_secs(1);
/// Another program in front is said at once; the one that is there is said again this often, while somebody wants it.
const FRONT_EVERY: Duration = Duration::from_secs(3);
const COUNTS_EVERY: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    Wifi,
    Cable,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Card {
    pub name: String,
    /// The hardware, as its driver calls it.
    pub description: Option<String>,
    /// None for one that is neither, such as a mobile one.
    pub kind: Option<Way>,
    /// It is hardware of its own, and no switch or VPN.
    pub is_real: bool,
    /// How dear it is to go out by it, for one that has a gateway. Windows takes the lowest.
    pub cost: Option<u32>,
    pub up: bool,
    /// Bits a second.
    pub speed: Option<u64>,
    pub ip4: Option<String>,
    pub ip6: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Display {
    pub width: u32,
    pub height: u32,
    pub hz: Option<f64>,
}

/// One process, as one look at all of them says.
#[derive(Debug, Clone, PartialEq)]
pub struct Process {
    pub pid: u32,
    /// When it began: a process id that comes again is another process.
    pub create: u64,
    /// The file's name, as Windows lists it.
    pub image: String,
    /// Processor time used so far, in 100 ns.
    pub cpu: u64,
    /// The memory that only this process holds.
    pub memory: u64,
    pub threads: u32,
}

/// What Windows is asked. Each call may take a while, and is made where it can wait.
pub trait Pc: Send + Sync + 'static {
    /// Seconds since the PC started, counting the time it slept.
    fn uptime(&self) -> Option<f64>;
    /// The cards that a person would call one; None when the call failed.
    fn cards(&self) -> Option<Vec<Card>>;
    fn display(&self) -> Option<Display>;
    /// Every process, in one call.
    fn processes(&self) -> Option<Vec<Process>>;
    /// What a program is called, and where its file is when that is known, by one of its processes.
    fn identify(&self, process: &Process) -> (String, Option<String>);
    /// Follows which program is in front. None when that can't be.
    fn front(&self) -> Option<Front> {
        None
    }
    /// How many processors the PC has, in all its groups.
    fn cores(&self) -> f64 {
        std::thread::available_parallelism().map_or(1.0, |n| n.get() as f64)
    }
}

pub type System = crate::win::system::System;

pub struct Machine<P: Pc = System> {
    pc: Arc<P>,
    calls: Calls,
}

impl Default for Machine {
    fn default() -> Self {
        Self::on(System::default())
    }
}

impl<P: Pc> Machine<P> {
    pub fn on(pc: P) -> Self {
        Self {
            pc: Arc::new(pc),
            calls: Calls::default(),
        }
    }

    /// A call into Windows where it may wait; None when it did not come back, or one before it has not.
    async fn ask<T: Send + 'static>(
        &self,
        call: impl FnOnce(&P) -> T + Send + 'static,
    ) -> Option<T> {
        self.calls.ask(&self.pc, call).await
    }
}

impl<P: Pc> Source for Machine<P> {
    fn id(&self) -> &'static str {
        "windows"
    }

    fn declares(&self) -> &'static [&'static str] {
        &["pc"]
    }

    fn run<'a>(&'a self, context: &'a Context) -> Run<'a> {
        Box::pin(async move {
            let (mut uptime, mut network, mut programs) = (
                every(UPTIME_EVERY),
                every(NETWORK_EVERY),
                every(PROGRAMS_EVERY),
            );
            let mut fronts = every(FRONT_EVERY);
            let mut front: Option<Front> = None;
            let mut sampler = Sampler::default();
            // What was read last, and when.
            let mut cards: Option<(Vec<Card>, Instant)> = None;
            let mut display: Option<(Display, Instant)> = None;
            let mut counts: Option<Instant> = None;
            let mut listed = false;
            // Whether the last look made the list, and not only counted.
            let mut has_rows = false;
            let mut looks = context.looks();
            // Whether a call is out that has not come back: said as `waiting`.
            let mut waiting = false;
            context.state(State::Ok { note: None });
            loop {
                let mut call_ok = true;
                tokio::select! {
                    _ = uptime.tick() => {
                        // It cannot wait, and so is not asked where it may.
                        let seconds = self.pc.uptime();
                        context.publish(vec![seconds.map_or_else(|| Reading::empty("pc.uptime"), |s| Reading::number("pc.uptime", s.floor()))]);
                    }
                    _ = network.tick() => {
                        // Each name is asked for whole, and only what is wanted is read and published.
                        let (want_rows, want_kind) = (context.wanted("net.cards"), context.wanted("net.kind"));
                        let want_cards = want_rows || want_kind;
                        let (want_size, want_hz) = ( context.wanted("display.size"), context.wanted("display.hz"));
                        let want_display = want_size || want_hz;
                        if !want_cards {
                            cards = None;
                        }
                        if !want_display {
                            display = None;
                        }
                        if want_cards || want_display {
                            // A look that did not come back, or failed, leaves what was read last.
                            let asked = self
                                .ask(move |pc| (want_cards.then(|| pc.cards()).flatten(), want_display.then(|| pc.display()).flatten()))
                                .await;
                            call_ok = asked.is_some();
                            let (read_cards, read_display) = asked.unwrap_or_default();
                            let at = Instant::now();
                            cards = read_cards.map(|c| (c, at)).or(cards);
                            display = read_display.map(|d| (d, at)).or(display);
                            let current = |at: Instant| at.elapsed() < LAST_GOOD;
                            let mut readings = network_readings(
                                cards.as_ref().filter(|(_, at)| current(*at)).map(|(c, _)| c.as_slice()),
                                display.as_ref().filter(|(_, at)| current(*at)).map(|(d, _)| d),
                            );
                            readings.retain(|r| match r.name.as_str() {
                                "net.cards" => want_rows,
                                "net.kind" => want_kind,
                                "display.size" => want_size,
                                _ => want_hz,
                            });
                            context.publish(readings);
                        }
                    }
                    _ = programs.tick() => {
                        // Each name is asked for whole: a page that shows only `programs.count` wants that and not the list, which
                        // costs the names of the programs, so then the processes are only counted.
                        let (want_rows, want_count, want_threads) = (context.wanted("programs"), context.wanted("programs.count"), context.wanted("programs.threads"));
                        if !(want_rows || want_count || want_threads) {
                            sampler = Sampler::default();
                            (has_rows, counts) = (false, None);
                            if std::mem::take(&mut listed) {
                                context.publish(vec![
                                    Reading::new("programs", Vec::<Value>::new()),
                                    Reading::empty("programs.count"),
                                    Reading::empty("programs.threads"),
                                ]);
                            }
                            continue;
                        }
                        // The look, and the names it asks for, are made where they may wait.
                        let mut taken = std::mem::take(&mut sampler);
                        let made = self
                            .ask(move |pc| {
                                let list = pc.processes()?;
                                Some(if want_rows {
                                    let look = taken.look(Instant::now(), PROGRAMS_EVERY.as_secs_f64(), &list, pc.cores(), |p| pc.identify(p));
                                    (Some(look.rows), look.processes, look.threads, taken)
                                } else {
                                    (None, list.len(), list.iter().map(|p| u64::from(p.threads)).sum(), Sampler::default())
                                })
                            })
                            .await;
                        call_ok = made.is_some();
                        let Some((rows, processes, threads, back)) = made.flatten() else {
                            set_waiting(context, &mut waiting, !call_ok);
                            continue;
                        };
                        sampler = back;
                        listed = true;
                        if !std::mem::replace(&mut has_rows, rows.is_some()) && has_rows {
                            programs.reset_after(PROGRAMS_AGAIN);
                        }
                        let mut readings = Vec::new();
                        if let Some(rows) = rows {
                            readings.push(Reading::new("programs", rows.iter().map(row).collect::<Vec<Value>>()));
                        }
                        if (want_count || want_threads) && counts.is_none_or(|at| at.elapsed() >= COUNTS_EVERY) {
                            counts = Some(Instant::now());
                            if want_count {
                                readings.push(Reading::new("programs.count", processes));
                            }
                            if want_threads {
                                readings.push(Reading::new("programs.threads", threads));
                            }
                        }
                        context.publish(readings);
                    }
                    _ = fronts.tick() => {
                        if !context.wanted("programs.front") {
                            // Nobody listens to Windows any more either.
                            if front.take().is_some() {
                                context.publish(vec![Reading::empty("programs.front")]);
                            }
                            continue;
                        }
                        // The listening can end by itself, and is begun again then.
                        if front.as_ref().is_none_or(|front| front.now.has_changed().is_err()) {
                            front = self.pc.front();
                        }
                        say_front(context, &mut front);
                    }
                    () = front::moved(&mut front) => {
                        say_front(context, &mut front);
                        // When nobody says it any more, the next look begins again.
                        front.take_if(|front| front.now.has_changed().is_err());
                    }
                    // A page was opened: what nobody looked at until now isn't there, and is read at once.
                    () = turned(&mut looks) => {
                        let wants = |names: &[&str]| names.iter().any(|name| context.wanted(name));
                        if (!has_rows && wants(&["programs"])) || (!listed && wants(&["programs.count", "programs.threads"])) {
                            programs.reset_immediately();
                        }
                        if (cards.is_none() && wants(&["net.cards", "net.kind"])) || (display.is_none() && wants(&["display.size", "display.hz"])) {
                            network.reset_immediately();
                        }
                        if front.is_none() && context.wanted("programs.front") {
                            fronts.reset_immediately();
                        }
                    }
                    on = context.pause(Duration::from_secs(3600)) => {
                        if !on {
                            return Ok(());
                        }
                    }
                }
                set_waiting(context, &mut waiting, !call_ok);
            }
        })
    }
}

fn say_front(context: &Context, front: &mut Option<Front>) {
    if let Some(front) = front {
        let name = front.now.borrow_and_update().clone();
        context.publish(vec![Reading::new("programs.front", name)]);
    }
}

/// Says `waiting` when a call into Windows did not come back, and `ok` when they do again.
fn set_waiting(context: &Context, waiting: &mut bool, now: bool) {
    if now != *waiting {
        *waiting = now;
        context.state(if now {
            State::Waiting
        } else {
            State::Ok { note: None }
        });
    }
}

fn row(r: &programs::Row) -> Value {
    json!({
        "name": r.name,
        "cpu": r.cpu.map_or(Value::Null, |c| crate::finite((c * 10.0).round() / 10.0)),
        "memory": r.memory,
        "count": r.count,
    })
}

/// How this PC is connected now: by the card that Windows goes out by. Of a switch or a VPN it is the hardware under it. None when nobody
/// can say.
fn way(cards: &[Card]) -> Option<&'static str> {
    let out = cards.iter().filter(|c| c.up && c.cost.is_some());
    let mut out: Vec<&Card> = out.collect();
    out.sort_by_key(|c| (!c.is_real, c.cost));
    let Some(first) = out.first() else {
        return Some("none");
    };
    let mut under = cards.iter().filter(|c| c.up && c.is_real);
    let own = if first.is_real {
        Some(*first)
    } else {
        under.next()
    };
    Some(match own?.kind? {
        Way::Wifi => "wifi",
        Way::Cable => "cable",
    })
}

fn network_readings(cards: Option<&[Card]>, display: Option<&Display>) -> Vec<Reading> {
    let rows: Option<Vec<Value>> = cards.map(|cards| {
        cards
            .iter()
            .map(|c| {
                json!({
                    "name": c.name,
                    "description": c.description,
                    "state": if c.up { "Up" } else { "Disconnected" },
                    "speed": c.speed,
                    "ip4": c.ip4,
                    "ip6": c.ip6,
                })
            })
            .collect()
    });
    vec![
        rows.map_or_else(
            || Reading::empty("net.cards"),
            |rows| Reading::new("net.cards", rows),
        ),
        Reading::new("net.kind", cards.and_then(way)),
        display.map_or_else(
            || Reading::empty("display.size"),
            |d| Reading::new("display.size", format!("{}x{}", d.width, d.height)),
        ),
        display.and_then(|d| d.hz).map_or_else(
            || Reading::empty("display.hz"),
            |hz| Reading::number("display.hz", (hz * 100.0).round() / 100.0),
        ),
    ]
}
