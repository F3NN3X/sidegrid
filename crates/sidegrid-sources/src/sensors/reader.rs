//! Finding the program that has the readings, and reading it: Rust Panel's sensor API, or InfoPanel 2.
use super::programs::{Client, Miss, Not, candidates, chosen, place, readings};
use super::rust_panel::{self, Api};
use super::{infopanel, units, wire};
use crate::connection::Secret;
use crate::host::Context;
use crate::reading::{State, Stop};
use futures_util::StreamExt;
use std::pin::pin;
use std::sync::Arc;

/// The program that is read.
pub(super) enum Found {
    /// One with the sensor API.
    Api(Api),
    InfoPanel(Box<infopanel::Reader>),
}

impl Found {
    pub fn place(&self) -> &str {
        match self {
            Self::Api(api) => &api.base,
            Self::InfoPanel(_) => infopanel::PLACE,
        }
    }

    pub async fn next(&mut self, client: &Client) -> Result<Body, Miss> {
        Ok(match self {
            Self::Api(api) => Body::Api(Arc::new(
                readings(client, &api.base, api.key.as_ref()).await?,
            )),
            Self::InfoPanel(reader) => Body::InfoPanel(reader.next(client).await?),
        })
    }
}

/// What it answered.
#[derive(Clone, PartialEq)]
pub(super) enum Body {
    Api(Arc<Vec<u8>>),
    InfoPanel(Arc<infopanel::Told>),
}

/// The first that has readings: the one in the settings, or else those that the programs use, and then InfoPanel 2. One that answers
/// and has none is taken when nobody has any. `is_quick`: a port that nothing takes at once is passed over.
pub(super) async fn find(
    context: &Context,
    client: &Client,
    stand_ins: &infopanel::StandIns,
    is_quick: bool,
) -> Result<(Found, Body), Stop> {
    let chosen = chosen(context);
    let is_infopanel = chosen.as_deref() == Some(infopanel::PLACE);
    let mut found = Not::Nobody;
    let mut empty = None;
    let mut bases = pin!(candidates(chosen.as_ref(), is_quick));
    while !is_infopanel && let Some(base) = bases.next().await {
        let key = key_at(chosen.as_deref(), context);
        let not = match readings(client, &base, key.as_ref()).await {
            Ok(body) => {
                let body = Body::Api(Arc::new(body));
                match parse(&body).await {
                    Ok(answer) if !answer.sensors.is_empty() => {
                        return Ok((Found::Api(Api { base, key }), body));
                    }
                    Ok(_) => {
                        empty.get_or_insert((Found::Api(Api { base, key }), body));
                        continue;
                    }
                    Err(_) => Not::Nonsense,
                }
            }
            Err(Miss::Pair) if chosen.is_some() => {
                return Err(rust_panel::refused(key.is_some()));
            }
            Err(miss) => Not::from(&miss),
        };
        found = found.max(not);
    }
    let connection = infopanel::connection(context);
    if is_infopanel || (chosen.is_none() && connection.is_some()) {
        let opened = infopanel::Reader::open(client, connection.clone(), stand_ins).await;
        let state = match &opened {
            Ok(_) => State::Ok { note: None },
            Err(why) => why.clone().into_state(),
        };
        if let Some(connection) = &connection {
            infopanel::say(context, connection, state);
        }
        return match opened {
            Ok((reader, told)) => Ok((Found::InfoPanel(Box::new(reader)), Body::InfoPanel(told))),
            Err(why) => empty.ok_or(why),
        };
    }
    if let Some(empty) = empty {
        return Ok(empty);
    }
    if found == Not::Nobody && chosen.is_none() {
        let say = "No sensor source. Start Rust Panel with Data API enabled, connect InfoPanel 2 or enter another PC's address.";
        return Err(Stop::new("not-found", say));
    }
    Err(found.stop(place(chosen.as_ref())))
}

/// The key for the address that was chosen. One that is found by itself is on this PC and needs none.
pub(super) fn key_at(chosen: Option<&str>, context: &Context) -> Option<Secret> {
    rust_panel::key_for(chosen?, &context.connections_of(rust_panel::ID))
}

/// What is worth saying beside "ok": units that are not known or did not fit, and readings that were left out.
pub(super) fn note(
    unknown: &units::Unknown,
    unfit: &units::Said,
    answer: &wire::Answer,
) -> Option<String> {
    let mut parts: Vec<String> = answer.notes.iter().map(|note| note.to_string()).collect();
    if !unknown.is_empty() {
        parts.push(format!("Unknown units: {}.", unknown.list().join(", ")));
    }
    let unfit = unfit.list();
    if !unfit.is_empty() {
        parts.push(format!("Incompatible units: {}.", unfit.join(", ")));
    }
    if answer.cut > 0 {
        parts.push(format!(
            "Using the first {} readings. {} omitted.",
            wire::MOST,
            answer.cut
        ));
    }
    (!parts.is_empty()).then(|| parts.join(" "))
}

/// A large answer is read on a thread of its own, so that no other source waits for it.
pub(super) async fn parse(body: &Body) -> Result<Arc<wire::Answer>, String> {
    let body = match body {
        Body::Api(body) => body.clone(),
        Body::InfoPanel(told) => return Ok(told.answer.clone()),
    };
    if body.len() <= wire::PARSED_APART {
        return wire::parse(&body).map(Arc::new);
    }
    let parsed = tokio::task::spawn_blocking(move || wire::parse(&body)).await;
    parsed.map_err(|e| e.to_string())?.map(Arc::new)
}
