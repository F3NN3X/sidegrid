//! A `<video>` and an `<img>` can't send a key. So a page asks with its key for a ticket, which stands in the address of one clip or stream
//! and opens only that, for only that display, and for a minute. What has begun goes on for as long as the display may have it. A ticket is
//! never written down.
use super::answer::{Answer, Wrong, json};
use super::{Shared, plugin_picture, said};
use crate::displays::{Caller, keys};
use axum::body::Bytes;
use axum::extract::{ConnectInfo, Extension, Path, State};
use axum::http::StatusCode;
use serde_json::json as value;
use sidegrid_formats::types::WireStream;
use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

const LASTS: Duration = Duration::from_secs(60);
/// So many of one display's are good at once. The oldest goes first.
const MOST: usize = 24;

#[derive(Clone)]
struct Ticket {
    caller: Caller,
    /// The device it was given to.
    to: IpAddr,
    /// What the plugin's picture is asked for by.
    picture: String,
    since: Instant,
}

/// By the hash of each: what is in memory opens nothing.
#[derive(Default)]
pub struct Tickets(Mutex<HashMap<String, Ticket>>);

impl Tickets {
    fn give(&self, now: Instant, ticket: Ticket) -> Option<String> {
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        all.retain(|_, own| now.saturating_duration_since(own.since) < LASTS);
        let own = all.iter().filter(|(_, own)| own.caller == ticket.caller);
        let mut own: Vec<_> = own.map(|(key, own)| (own.since, key.clone())).collect();
        own.sort();
        for (_, key) in own.iter().rev().skip(MOST - 1) {
            all.remove(key);
        }
        let key = keys::new()?;
        all.insert(keys::hash(&key), ticket);
        Some(key)
    }

    /// Whose it is and what it opens, while it is good.
    fn read(&self, now: Instant, from: IpAddr, ticket: &str) -> Option<(Caller, String)> {
        let all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let found = all.get(&keys::hash(ticket))?;
        let is_good = now.saturating_duration_since(found.since) < LASTS && found.to == from;
        is_good.then(|| (found.caller.clone(), found.picture.clone()))
    }
}

pub async fn ask(
    State(shared): State<Arc<Shared>>,
    ConnectInfo(from): ConnectInfo<SocketAddr>,
    Extension(caller): Extension<Caller>,
    body: Bytes,
) -> Answer {
    let picture = said::<WireStream>(&body)?.picture.to_string();
    let may = shared.may(&caller);
    let may = |name: &str| may.as_ref().is_none_or(|may| may.value(name));
    if !shared.plugins.has_picture(&picture, may) {
        return Err(Wrong::missing());
    }
    let now = Instant::now();
    let ticket = Ticket {
        caller,
        to: keys::one(from.ip()),
        picture,
        since: now,
    };
    let ticket = shared.tickets.give(now, ticket).ok_or_else(Wrong::failed)?;
    let address = format!("/api/stream/{ticket}");
    Ok(json(StatusCode::CREATED, &value!({ "address": address })))
}

/// It is for anyone, because what asks has nothing but the ticket. What the display may see is looked at again, now and while it runs.
pub async fn stream(
    State(shared): State<Arc<Shared>>,
    ConnectInfo(from): ConnectInfo<SocketAddr>,
    Path(ticket): Path<String>,
) -> Answer {
    let found = shared
        .tickets
        .read(Instant::now(), keys::one(from.ip()), &ticket);
    let found = found.filter(|(caller, _)| shared.displays.still(caller));
    let (caller, picture) = found.ok_or_else(Wrong::missing)?;
    plugin_picture::passed_on(shared, caller, &picture).await
}

#[test]
fn a_ticket_is_for_one_device_and_one_minute() {
    let (tickets, now) = (Tickets::default(), Instant::now());
    let [here, there] = [1, 2].map(|n| IpAddr::from([10, 0, 0, n]));
    let give = |picture: &str, now| {
        let ticket = Ticket {
            caller: Caller::App,
            to: here,
            picture: picture.into(),
            since: now,
        };
        tickets.give(now, ticket).expect("random numbers")
    };
    let first = give("a", now);
    let second = give("b", now + LASTS / 2);
    let opens = |ticket: &str, at, from| tickets.read(at, from, ticket).map(|(_, picture)| picture);
    assert_eq!(opens(&first, now, here).as_deref(), Some("a"));
    assert_eq!(opens(&second, now + LASTS, here).as_deref(), Some("b"));
    assert_eq!(opens(&first, now + LASTS, here), None);
    assert_eq!(opens(&second, now, there), None);
    assert_eq!(opens("a", now, here), None);
    for _ in 0..MOST {
        give("c", now + LASTS / 2 + Duration::from_secs(1));
    }
    assert_eq!(opens(&second, now + LASTS, here), None);
}
