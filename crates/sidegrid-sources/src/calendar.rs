//! One private iCalendar feed per connection. The server gets only the next fortnight,
//! never a subscription address or a parser error containing part of the calendar.
mod ical;
mod month;

use crate::connection::{Connection, Secret};
use crate::host::{Context, Run, Source};
use crate::net::{Answer, Net, Reach, Validators};
use crate::reading::{Reading, State, Stop};
use crate::ticker::every;
use crate::wake::Wakes;
use futures_util::{StreamExt, stream};
use ical::{DAY_MS, LocalZone, Occurrence, midnight};
use jiff::Timestamp;
use serde_json::{Value, json};
use std::sync::Arc;
use std::time::Duration;
use tokio::time::{Instant, MissedTickBehavior};
use url::Url;

const LIMIT: usize = 10_000_000;
const MINUTE: Duration = Duration::from_secs(60);
const FETCH: Duration = Duration::from_secs(900);
/// How often it is looked which months are shown: a touch on a card brings another one.
const LOOK: Duration = Duration::from_millis(250);
/// How far ahead the values look.
const WINDOW: i64 = 14 * DAY_MS;

pub struct Calendar;

impl Source for Calendar {
    fn id(&self) -> &'static str {
        "calendar"
    }
    fn declares(&self) -> &'static [&'static str] {
        &["calendar"]
    }
    fn run<'a>(&'a self, context: &'a Context) -> Run<'a> {
        Box::pin(serve(context))
    }
}

#[derive(Default)]
struct Feed {
    id: String,
    address: Option<Secret>,
    saves: u64,
    /// Somebody saved it, and waits to see whether it works.
    by_person: bool,
    known: Option<Validators>,
    events: Option<Arc<Vec<ical::Event>>>,
    upcoming: Vec<Occurrence>,
    /// A repeat was too big to work out all the way.
    ran_out: bool,
    due: Option<Instant>,
    failed: bool,
    /// Why, when it failed.
    why: String,
}

impl Feed {
    fn state(&self) -> State {
        if self.failed {
            State::Stopped {
                code: "calendar.fetch".into(),
                say: self.why.clone(),
            }
        } else if self.due.is_none() {
            State::Waiting
        } else {
            State::Ok { note: None }
        }
    }
}

/// What a fetch brought: the events, and what the host said about them.
struct Fetched {
    events: Arc<Vec<ical::Event>>,
    known: Validators,
}

const NO_LINK: &str = "Enter a valid calendar URL.";
const NO_CALENDAR: &str = "Use an iCal calendar link, usually ending in .ics.";

/// Asks once for a calendar that isn't saved.
pub(crate) async fn attempt(connection: &Connection) -> Result<(), String> {
    let net = Net::shared()?;
    let done = fetch(&net, connection.address.clone(), None, None, true).await;
    done.map(|_| ()).map_err(|(why, _)| why)
}

/// Asks for a feed. After a failure: why, and how long until it is tried again, which is the net's own wait (longer after each
/// failure).
async fn fetch(
    net: &Net,
    address: Option<Secret>,
    known: Option<Validators>,
    events: Option<Arc<Vec<ical::Event>>>,
    by_person: bool,
) -> Result<Fetched, (String, Duration)> {
    let no = |why: &str| (why.to_string(), FETCH);
    let url = address.and_then(|a| Url::parse(a.expose()).ok());
    let url = url.ok_or_else(|| no(NO_LINK))?;
    let (reach, accept, known_now) = (Reach::Typed, "text/calendar", known.as_ref());
    let answer = if by_person {
        net.get_now(&url, reach, accept, known_now, LIMIT).await
    } else {
        net.get(&url, reach, accept, known_now, LIMIT).await
    };
    let answer = answer.map_err(|fail| (fail.plain(), net.waiting(&url).unwrap_or(FETCH)))?;
    match answer {
        Answer::Same { .. } => Ok(Fetched {
            events: events.ok_or_else(|| no(NO_CALENDAR))?,
            known: known.ok_or_else(|| no(NO_CALENDAR))?,
        }),
        Answer::New(got) => {
            let events = tokio::task::spawn_blocking(move || read(&got.body))
                .await
                .ok()
                .flatten()
                .ok_or_else(|| no(NO_CALENDAR))?;
            Ok(Fetched {
                events,
                known: got.validators,
            })
        }
    }
}

/// The events of a feed, or nothing when it is not a calendar.
fn read(body: &[u8]) -> Option<Arc<Vec<ical::Event>>> {
    let text = std::str::from_utf8(body)
        .ok()?
        .trim_start_matches('\u{feff}');
    let has = |line: &str| text.lines().any(|l| l.eq_ignore_ascii_case(line));
    (has("BEGIN:VCALENDAR") && has("END:VCALENDAR")).then(|| Arc::new(ical::parse_ics(text)))
}

/// Works the next fortnight out again from what was fetched last: each minute, and whether the host is up or not.
async fn work_out(feed: &mut Feed) {
    let Some(events) = feed.events.clone() else {
        return;
    };
    let now = Timestamp::now().as_millisecond();
    let worked = tokio::task::spawn_blocking(move || {
        ical::occurrences(&events, now, now + WINDOW, LocalZone::System)
    })
    .await;
    if let Ok(expanded) = worked {
        feed.upcoming = expanded.list;
        feed.ran_out = expanded.ran_out;
    }
}

/// Whether the feeds are still those of the connections, in the same order.
fn same(connections: &[Connection], feeds: &[Feed]) -> bool {
    connections.len() == feeds.len()
        && connections
            .iter()
            .zip(feeds)
            .all(|(c, f)| c.id == f.id && c.address == f.address && c.saves == f.saves)
}

/// The feeds of these connections. One that is there already goes on with what it has. Saved again it keeps its events, and is asked
/// right away.
fn feeds_of(connections: Vec<Connection>, mut old: Vec<Feed>, is_start: bool) -> Vec<Feed> {
    let feed = |connection: Connection| {
        let is_it = |f: &Feed| f.id == connection.id && f.address == connection.address;
        let known = old.iter().position(is_it).map(|i| old.swap_remove(i));
        match known {
            Some(feed) if feed.saves == connection.saves => feed,
            Some(feed) => Feed {
                saves: connection.saves,
                by_person: true,
                due: None,
                failed: false,
                ..feed
            },
            None => Feed {
                id: connection.id,
                address: connection.address,
                saves: connection.saves,
                by_person: !is_start,
                ..Feed::default()
            },
        }
    };
    connections.into_iter().map(feed).collect()
}

async fn serve(context: &Context) -> Result<(), Stop> {
    let net = Net::shared().map_err(|why| Stop::new("calendar.client", why))?;
    let mut feeds: Vec<Feed> = Vec::new();
    let mut tick = tokio::time::interval(MINUTE);
    tick.set_missed_tick_behavior(MissedTickBehavior::Skip);
    let epoch = tick.tick().await;
    let mut looks = every(LOOK);
    let mut months = Vec::new();
    let mut is_start = true;
    let mut wakes = Wakes::default();
    loop {
        feeds = feeds_of(context.connections(), feeds, is_start);
        is_start = false;
        publish(context, &feeds, &months).await;
        // A slow subscription must not keep the other calendars or the countdown waiting.
        let started = Instant::now();
        let requests: Vec<_> = feeds
            .iter()
            .enumerate()
            .filter(|(_, f)| f.due.is_none_or(|t| t <= Instant::now()))
            .map(|(i, f)| {
                let (known, events) = (f.known.clone(), f.events.clone());
                (i, f.address.clone(), known, events, f.by_person)
            })
            .collect();
        let mut pending = stream::iter(requests)
            .map(|(i, address, known, events, by_person)| {
                let net = net.clone();
                async move { (i, fetch(&net, address, known, events, by_person).await) }
            })
            .buffer_unordered(3)
            .fuse();
        loop {
            tokio::select! {
                () = context.stopped() => return Ok(()),
                () = context.changed() => {
                    if !same(&context.connections(), &feeds) {
                        break;
                    }
                    // Only a setting changed (how near is near): nothing is asked again.
                    publish(context, &feeds, &months).await;
                }
                () = wakes.next() => {
                    for feed in feeds.iter_mut().filter(|feed| feed.failed) {
                        feed.due = None;
                    }
                    break;
                }
                _ = looks.tick() => {
                    let shown = month::shown(context, Timestamp::now().as_millisecond());
                    if shown != months {
                        months = shown;
                        month::publish(context, &feeds, &months).await;
                    }
                }
                Some((i, result)) = pending.next() => {
                    let feed = &mut feeds[i];
                    feed.by_person = false;
                    match result {
                        Ok(got) => {
                            // Keep the cadence aligned to the minute tick despite scheduling jitter.
                            let elapsed = started.duration_since(epoch).as_secs();
                            feed.due = Some(epoch + Duration::from_secs(elapsed - elapsed % 60) + FETCH);
                            feed.failed = false;
                            feed.known = Some(got.known);
                            feed.events = Some(got.events);
                        }
                        Err((why, wait)) => {
                            feed.due = Some(Instant::now() + wait);
                            feed.failed = true;
                            feed.why = why;
                        }
                    }
                    work_out(feed).await;
                    publish(context, &feeds, &months).await;
                }
                _ = tick.tick() => {
                    for feed in &mut feeds {
                        work_out(feed).await;
                    }
                    publish(context, &feeds, &months).await;
                    if futures_util::stream::FusedStream::is_terminated(&pending) {break;}
                }
            }
        }
    }
}

async fn publish(context: &Context, feeds: &[Feed], months: &[(String, i32)]) {
    let near = context
        .setting("calendar.near")
        .and_then(|v| v.as_f64())
        .unwrap_or(15.0)
        .max(0.0);
    context.publish(readings(
        feeds,
        near,
        Timestamp::now().as_millisecond(),
        LocalZone::System,
    ));
    context.state(state_of(feeds));
    for feed in feeds {
        context.connection(&feed.id, feed.state());
    }
    month::publish(context, feeds, months).await;
}

/// Whether it goes on for days. One over a single night doesn't.
fn is_long(o: &Occurrence) -> bool {
    o.all_day || o.end - o.start >= DAY_MS
}

/// The day it stands under: the one it begins on, or today when it goes on for days and began before.
fn day_of(o: &Occurrence, now: i64, local: LocalZone) -> i64 {
    let from = if is_long(o) {
        o.start.max(now)
    } else {
        o.start
    };
    midnight(from, local)
}

/// The last day of what goes on for days after the one it stands under.
fn last_of(o: &Occurrence, now: i64, local: LocalZone) -> Option<i64> {
    // It ends before the moment it ends at: a day ends where the next begins.
    let last = midnight(o.end - 1, local);
    (is_long(o) && last > day_of(o, now, local)).then_some(last)
}

/// The values at `now` (ms) for the calendars as they are: `near` is minutes. A calendar that has never answered says nothing, which
/// is not the same as an empty one.
fn readings(feeds: &[Feed], near: f64, now: i64, local: LocalZone) -> Vec<Reading> {
    let mut events: Vec<_> = feeds
        .iter()
        .flat_map(|f| f.upcoming.iter().map(|o| (&f.id, o)))
        .filter(|(_, o)| o.end > now && o.start < now + WINDOW)
        .collect();
    events.sort_by_key(|(_, o)| (day_of(o, now, local), o.start));
    events.truncate(200);
    let rows = if feeds.iter().any(|f| f.events.is_some()) {
        Value::Array(events.iter().map(|(id, o)| json!({
            "id": format!("{id}:{}", o.id), "title": o.title, "place": o.location.as_deref().unwrap_or(""),
            "start": o.start, "end": o.end, "day": day_of(o, now, local), "last": last_of(o, now, local), "allday": o.all_day, "state": if o.start <= now { "on" } else { "ok" }
        })).collect())
    } else {
        Value::Null
    };
    let next = events
        .iter()
        .find(|(_, o)| !o.all_day && o.start >= now)
        .map(|(_, o)| o);
    let progress = next.map(|o| {
        if near == 0.0 {
            0.0
        } else {
            (100.0 * (1.0 - (o.start - now) as f64 / (near * 60_000.0))).clamp(0., 100.)
        }
    });
    vec![
        Reading::new("calendar.events", rows),
        Reading::new("calendar.next", json!(next.map(|o| &o.title))),
        Reading::new("calendar.next.at", json!(next.map(|o| o.start))),
        Reading::new("calendar.next.near", json!(progress)),
    ]
}

fn state_of(feeds: &[Feed]) -> State {
    let failed = feeds.iter().filter(|f| f.failed).count();
    if failed > 0 && failed == feeds.len() {
        return State::Stopped {
            code: "calendar.fetch".into(),
            say: "The calendars could not be updated.".into(),
        };
    }
    if feeds.iter().any(|f| f.due.is_none()) {
        return State::Waiting;
    }
    // An odd event that is over is no reason for a note.
    let now = Timestamp::now().as_millisecond();
    let events = || {
        feeds
            .iter()
            .filter_map(|f| f.events.as_deref())
            .flatten()
            .filter(|e| !e.over(now, LocalZone::System))
    };
    let notes = [
        (failed > 0, "Some calendars could not be updated."),
        (
            events().any(ical::Event::unknown_zone),
            "Unknown calendar time zone. Verify event times against this PC's time zone.",
        ),
        (
            events().any(ical::Event::partial),
            "Unsupported recurrence. Only the first event appears.",
        ),
        (
            feeds.iter().any(|f| f.ran_out),
            "Recurrence limit reached. Some appointments may be missing.",
        ),
    ];
    let said: Vec<_> = notes.iter().filter(|n| n.0).map(|n| n.1).collect();
    State::Ok {
        note: (!said.is_empty()).then(|| said.join(" ")),
    }
}

#[cfg(test)]
mod tests;
