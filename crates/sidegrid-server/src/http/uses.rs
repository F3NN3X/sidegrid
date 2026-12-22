//! What of the user's own uses a value, or anything of a connection. As the library says it of a file.
use super::answer::{Answer, Wrong, json};
use super::library::used;
use super::{Shared, asked};
use crate::store::Use;
use axum::extract::{Path, State};
use axum::http::{StatusCode, Uri};
use serde_json::json as value;
use std::sync::Arc;

type App = State<Arc<Shared>>;

fn told((uses, unsure): (Vec<Use>, Vec<Use>)) -> Answer {
    let all = |uses: Vec<Use>| uses.iter().map(used).collect::<Vec<_>>();
    let told = value!({ "uses": all(uses), "unsure": all(unsure) });
    Ok(json(StatusCode::OK, &told))
}

pub async fn of_value(State(shared): App, uri: Uri) -> Answer {
    let name = asked(&uri, "name").filter(|name| !name.is_empty());
    let name = name.ok_or_else(Wrong::missing)?;
    let values = Arc::clone(&shared.values);
    let look = shared.files(move |store| store.value_uses(&|used| values.is_part(used, &name)));
    told(look.await?)
}

pub async fn of_package(State(shared): App, Path(id): Path<String>) -> Answer {
    told(shared.files(move |store| store.package_uses(&id)).await?)
}

pub async fn of_connection(State(shared): App, Path(id): Path<String>) -> Answer {
    let is_read = shared.values.read_with(&id).ok_or_else(Wrong::missing)?;
    told(
        shared
            .files(move |store| store.value_uses(&is_read))
            .await?,
    )
}
