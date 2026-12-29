//! `/api/send`: a package of the user's own goes to Themely. Each step is a question of its own, and only the last one sends anything.
//! It is only for this PC, so nobody who edits from another one publishes in the user's name.
use super::answer::{Answer, Wrong, json};
use super::{Shared, asked, said};
use crate::market::{Thing, ToLook};
use crate::packages::{Cover, sent::Names};
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::{StatusCode, Uri};
use sidegrid_formats::types::{WireLookAtSend, WireSendNow};
use std::sync::Arc;

type App = State<Arc<Shared>>;

fn is_now(uri: &Uri) -> bool {
    asked(uri, "now").is_some_and(|now| now == "true")
}

pub async fn who(State(shared): App, uri: Uri) -> Answer {
    let told = shared.market.sender(is_now(&uri)).await;
    Ok(json(StatusCode::OK, &told))
}

pub async fn sign_in(State(shared): App) -> Answer {
    Ok(json(
        StatusCode::OK,
        &shared.market.sign_in_to_send().await?,
    ))
}

pub async fn done(State(shared): App) -> Answer {
    Ok(json(StatusCode::OK, &shared.market.done_sending()))
}

pub async fn about(State(shared): App, uri: Uri) -> Answer {
    let word = |name: &str| asked(&uri, name).unwrap_or_default();
    let thing = Thing::of(&word("kind"), word("name")).ok_or_else(Wrong::missing)?;
    let pc = shared.here.pc.clone();
    let told = shared.market.about_to_send(&shared.packages, thing, pc);
    Ok(json(StatusCode::OK, &told.await?))
}

pub async fn look(State(shared): App, body: Bytes) -> Answer {
    let own: WireLookAtSend = said(&body)?;
    let thing = Thing::of(&own.kind.to_string(), own.name.to_string());
    let cover = Cover {
        id: None,
        title: own.title.trim().to_string(),
        author: String::new(),
        version: own.version.trim().to_string(),
        license: own.license.trim().to_string(),
        about: own.about.trim().to_string(),
        credits: own.credits.iter().map(|line| line.to_string()).collect(),
        names: Names::default(),
    };
    let asked = ToLook {
        thing: thing.ok_or_else(Wrong::missing)?,
        name: own.short.to_string(),
        cover,
        changes: own.changes.trim().to_string(),
        is_next: own.next == Some(true),
        chosen: own
            .chosen
            .iter()
            .map(|one| {
                let by = one.by.as_ref().map(|by| by.to_string());
                (one.id.to_string(), by.unwrap_or_default())
            })
            .collect(),
    };
    let pc = shared.here.pc.clone();
    let told = shared.market.look_at_send(&shared.packages, asked, pc);
    Ok(json(StatusCode::CREATED, &told.await?))
}

pub async fn send(State(shared): App, Path(look): Path<String>, body: Bytes) -> Answer {
    let WireSendNow { mine } = said(&body)?;
    let told = shared.market.send(&look, mine == Some(true));
    Ok(json(StatusCode::OK, &told.await?))
}

pub async fn sent(State(shared): App, uri: Uri) -> Answer {
    let only = asked(&uri, "id");
    let told = shared.market.sent(is_now(&uri), only.as_deref());
    Ok(json(StatusCode::OK, &told.await?))
}
