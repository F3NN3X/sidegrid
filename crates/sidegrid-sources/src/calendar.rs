//! One private iCalendar feed per connection. The server gets only the next fortnight,
//! never a subscription address or a parser error containing part of the calendar.
mod ical;

use crate::connection::{Connection, Secret};
use crate::host::{Context, Run, Source};
use crate::net::{Answer, Net, Reach, Validators};
use crate::reading::{Reading, State, Stop};
use futures_util::{StreamExt, stream};
use ical::{DAY_MS, LocalZone, Occurrence};
use jiff::Timestamp;
use serde_json::{Value, json};
use std::sync::Arc;
use std::time::Duration;
use tokio::time::{Instant, MissedTickBehavior};
use url::Url;

const LIMIT: usize = 10_000_000;
const MINUTE: Duration = Duration::from_secs(60);
const FETCH: Duration = Duration::from_secs(900);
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
    known: Option<Validators>,
    events: Option<Arc<Vec<ical::Event>>>,
    upcoming: Vec<Occurrence>,
    /// A repeat was too big to work out all the way.
    ran_out: bool,
    due: Option<Instant>,
    failed: bool,
}

/// What a fetch brought: the events, and what the host said about them.
struct Fetched {
    events: Arc<Vec<ical::Event>>,
    known: Validators,
}

/// Asks for a feed. After a failure: how long until it is tried again, which is the net's own wait (longer after each failure).
async fn fetch(
    net: &Net,
    address: Option<Secret>,
    known: Option<Validators>,
    events: Option<Arc<Vec<ical::Event>>>,
) -> Result<Fetched, Duration> {
    let url = address
        .and_then(|a| Url::parse(a.expose()).ok())
        .ok_or(FETCH)?;
    let answer = net
        .get(&url, Reach::Typed, "text/calendar", known.as_ref(), LIMIT)
        .await;
    let Ok(answer) = answer else {
        return Err(net.waiting(&url).unwrap_or(FETCH));
    };
    match answer {
        Answer::Same { .. } => Ok(Fetched {
            events: events.ok_or(FETCH)?,
            known: known.ok_or(FETCH)?,
        }),
        Answer::New(got) => {
            let events = tokio::task::spawn_blocking(move || read(&got.body))
                .await
                .ok()
                .flatten()
                .ok_or(FETCH)?;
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
            .all(|(c, f)| c.id == f.id && c.address == f.address)
}

async fn serve(context: &Context) -> Result<(), Stop> {
    let net = Net::shared().map_err(|why| Stop::new("calendar.client", why))?;
    let mut feeds: Vec<Feed> = Vec::new();
    let mut tick = tokio::time::interval(MINUTE);
    tick.set_missed_tick_behavior(MissedTickBehavior::Skip);
    let epoch = tick.tick().await;
    loop {
        let mut old = std::mem::take(&mut feeds);
        for connection in context.connections() {
            feeds.push(
                match old
                    .iter()
                    .position(|feed| feed.id == connection.id && feed.address == connection.address)
                {
                    Some(index) => old.swap_remove(index),
                    None => Feed {
                        id: connection.id,
                        address: connection.address,
                        ..Feed::default()
                    },
                },
            );
        }
        publish(context, &feeds);
        // A slow subscription must not keep the other calendars or the countdown waiting.
        let started = Instant::now();
        let requests: Vec<_> = feeds
            .iter()
            .enumerate()
            .filter(|(_, f)| f.due.is_none_or(|t| t <= Instant::now()))
            .map(|(i, f)| (i, f.address.clone(), f.known.clone(), f.events.clone()))
            .collect();
        let mut pending = stream::iter(requests)
            .map(|(i, address, known, events)| {
                let net = net.clone();
                async move { (i, fetch(&net, address, known, events).await) }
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
                    publish(context, &feeds);
                }
                Some((i, result)) = pending.next() => {
                    let feed = &mut feeds[i];
                    match result {
                        Ok(got) => {
                            // Keep the cadence aligned to the minute tick despite scheduling jitter.
                            let elapsed = started.duration_since(epoch).as_secs();
                            feed.due = Some(epoch + Duration::from_secs(elapsed - elapsed % 60) + FETCH);
                            feed.failed = false;
                            feed.known = Some(got.known);
                            feed.events = Some(got.events);
                        }
                        Err(wait) => {
                            feed.due = Some(Instant::now() + wait);
                            feed.failed = true;
                        }
                    }
                    work_out(feed).await;
                    publish(context, &feeds);
                }
                _ = tick.tick() => {
                    for feed in &mut feeds {
                        work_out(feed).await;
                    }
                    publish(context, &feeds);
                    if futures_util::stream::FusedStream::is_terminated(&pending) {break;}
                }
            }
        }
    }
}

fn publish(context: &Context, feeds: &[Feed]) {
    let near = context
        .setting("calendar.near")
        .and_then(|v| v.as_f64())
        .unwrap_or(15.0)
        .max(0.0);
    context.publish(readings(feeds, near, Timestamp::now().as_millisecond()));
    context.state(state_of(feeds));
}

/// The values at `now` (ms) for the calendars as they are: `near` is minutes. A calendar that has never answered says nothing, which
/// is not the same as an empty one.
fn readings(feeds: &[Feed], near: f64, now: i64) -> Vec<Reading> {
    let mut events: Vec<_> = feeds
        .iter()
        .flat_map(|f| f.upcoming.iter().map(|o| (&f.id, o)))
        .filter(|(_, o)| o.end > now && o.start < now + WINDOW)
        .collect();
    events.sort_by_key(|(_, o)| o.start);
    events.truncate(200);
    let rows = if feeds.iter().any(|f| f.events.is_some()) {
        Value::Array(events.iter().map(|(id, o)| json!({
            "id": format!("{id}:{}", o.id), "title": o.title, "place": o.location.as_deref().unwrap_or(""),
            "start": o.start, "end": o.end, "state": if o.start <= now { "on" } else { "ok" }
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
            "A calendar names a time zone that is not known: its times are read in this PC's zone.",
        ),
        (
            events().any(ical::Event::partial),
            "A repeat is more than can be shown: only its first time is.",
        ),
        (
            feeds.iter().any(|f| f.ran_out),
            "A repeat is too big to work out: some appointments may be missing.",
        ),
    ];
    let said: Vec<_> = notes.iter().filter(|n| n.0).map(|n| n.1).collect();
    State::Ok {
        note: (!said.is_empty()).then(|| said.join(" ")),
    }
}

#[cfg(test)]
mod tests;
