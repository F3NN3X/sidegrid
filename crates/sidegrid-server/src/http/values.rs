//! `/api/values`: what every value is, and a picture of now. And `/api/picture`, for the values that are pictures.
use super::answer::{Answer, Wrong, json, raw_json};
use super::live::{all_on_it, names_in};
use super::{Shared, asked, pages};
use crate::displays::Caller;
use crate::displays::may::May;
use crate::store::{Place, width_for};
use crate::values::known::row_of;
use crate::values::pattern::Pattern;
use axum::extract::{Extension, Path, State};
use axum::http::{StatusCode, Uri, header};
use axum::response::IntoResponse;
use std::sync::Arc;

type App = State<Arc<Shared>>;

/// Another picture has another address. Only who asked for it may keep it.
const FOR_EVER: &str = "private, max-age=31536000, immutable";

/// All of them, or those a display or another PC that edits may see.
pub async fn list(State(shared): App, Extension(caller): Extension<Caller>) -> Answer {
    // The user's names for them are in the settings, and can have been saved just now.
    let values = Arc::clone(&shared.values);
    let is_editor = matches!(caller, Caller::Editor { .. });
    let list = tokio::task::spawn_blocking(move || {
        values.read_settings();
        match is_editor {
            true => values.list_for_editors(),
            false => values.list(),
        }
    });
    let mut list = list.await.map_err(|_| Wrong::failed())?;
    if !is_editor
        && let Some(may) = shared.may(&caller)
        && let Some(values) = list["values"].as_array_mut()
    {
        values.retain(|value| value["id"].as_str().is_some_and(|id| may.value(id)));
        if let Some(sources) = list["sources"].as_array_mut() {
            sources.retain(|source| source["id"].as_str().is_some_and(|id| may.source(id)));
        }
    }
    Ok(json(StatusCode::OK, &list))
}

/// Of the names that are asked for, or of all of them.
pub async fn now(State(shared): App, Extension(caller): Extension<Caller>, uri: Uri) -> Answer {
    let may = shared.may(&caller);
    let names = names_in(&uri)?;
    if let Some(names) = &names {
        all_on_it(may.as_deref(), names)?;
    }
    let names = names.unwrap_or_else(|| vec![Pattern::All]);
    Ok(raw_json(StatusCode::OK, shared.values.now(names, may)))
}

pub async fn picture(
    State(shared): App,
    Extension(caller): Extension<Caller>,
    Path(version): Path<String>,
    uri: Uri,
) -> Answer {
    let may = shared.may(&caller);
    // One in a list is of the list: who may see that, may see it.
    let may = |name: &str| {
        let fits = |may: &Arc<May>| {
            may.value(name) || row_of(name).is_some_and(|(list, ..)| may.value(list))
        };
        may.as_ref().is_none_or(fits)
    };
    let Some(picture) = shared.values.find_picture(&version, may) else {
        let place = shared.values.place_of_picture(&version, may);
        return in_size(shared, &version, place.ok_or_else(Wrong::missing)?, &uri).await;
    };
    let how_long = if picture.may_stay {
        FOR_EVER
    } else {
        "no-store"
    };
    let headers = [
        (header::CONTENT_TYPE, picture.media_type.as_str()),
        (header::CACHE_CONTROL, how_long),
    ];
    Ok((headers, picture.bytes.clone()).into_response())
}

/// One that is a file, made as wide as it is drawn. A wall that is scrolled asks for many and goes on, so each waits for its turn before it
/// is read. When whoever asked has gone, this ends while it waits.
async fn in_size(shared: Arc<Shared>, version: &str, place: Place, uri: &Uri) -> Answer {
    let wide = asked(uri, "wide").and_then(|wide| wide.parse().ok());
    let wide = width_for(wide.unwrap_or(0));
    let values = Arc::clone(&shared.values);
    let (ending, bytes) = match values.sized.find(version, wide) {
        Some(made) => made,
        None => {
            let turn = values.sized.turn().await.ok_or_else(Wrong::failed)?;
            // Somebody before it can have wanted the same.
            match values.sized.find(version, wide) {
                Some(made) => made,
                None => {
                    let read = shared.files(move |store| {
                        // It is held for as long as this works, also when nobody waits any more.
                        let _turn = turn;
                        store.picture_in_size(&place, wide)
                    });
                    let (ending, bytes) = read.await?;
                    let made = (ending, bytes.into());
                    values.sized.keep(version, wide, made.clone());
                    made
                }
            }
        }
    };
    let headers = [
        (header::CONTENT_TYPE, pages::kind(&format!(".{ending}"))),
        (header::CACHE_CONTROL, FOR_EVER),
    ];
    Ok((headers, bytes).into_response())
}
