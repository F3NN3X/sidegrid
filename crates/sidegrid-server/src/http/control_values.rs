//! `/api/control/values`: the values that a remote may read once the user has switched that on for it, and never a private one. It says by
//! their names which it wants, and hears them on its live connection.
use super::answer::{Answer, Wrong, json};
use super::control::still;
use super::{Shared, asked, said};
use crate::displays::Caller;
use crate::live::{NotTaken, Reading};
use crate::values::pattern::{Asked, Pattern};
use axum::body::Bytes;
use axum::extract::{Extension, Path, State};
use axum::http::{StatusCode, Uri};
use axum::response::IntoResponse;
use serde_json::json as value;
use sidegrid_formats::types::WireControlNames;
use std::sync::Arc;
use tokio::sync::Semaphore;

type App = State<Arc<Shared>>;

/// The most that one connection or one request can ask for.
const MOST: usize = 200;
/// So many look at the values at a time. The rest wait here.
static AT_ONCE: Semaphore = Semaphore::const_new(4);

/// Whether it is still let in, and may read values.
fn reads(shared: &Shared, caller: &Caller) -> Result<(), Wrong> {
    still(shared, caller)?;
    if shared.displays.reads(caller) {
        return Ok(());
    }
    let say =
        "This remote may not read values. Switch that on beside it in Sidegrid, under Screens.";
    Err(Wrong::new(StatusCode::FORBIDDEN, "values", say))
}

/// Names that are written out. One with a star is refused, so nobody has to say what is below it.
fn names<'a>(texts: impl Iterator<Item = &'a str>) -> Result<Vec<Pattern>, Wrong> {
    let no = |say| Wrong::new(StatusCode::UNPROCESSABLE_ENTITY, "names", say);
    let mut all = Vec::new();
    for text in texts {
        if all.len() == MOST {
            return Err(no(format!("At most {MOST} values can be asked for.")));
        }
        let name = Pattern::read(text).filter(|name| matches!(name, Pattern::Name(_)));
        let say = "The name of a value is written out, without a star or a space.";
        all.push(name.ok_or_else(|| no(say.to_string()))?);
    }
    Ok(all)
}

/// Every one it can ask for.
pub async fn list(State(shared): App, Extension(caller): Extension<Caller>) -> Answer {
    let _turn = AT_ONCE.acquire().await.map_err(|_| Wrong::failed())?;
    reads(&shared, &caller)?;
    let values = Arc::clone(&shared.values);
    let list = tokio::task::spawn_blocking(move || {
        // The user's names for them can have been saved just now.
        values.read_settings();
        values.list_for_remotes()
    });
    let list = list.await.map_err(|_| Wrong::failed())?;
    Ok(json(StatusCode::OK, &list))
}

/// What some of them are now, for who has no live connection.
pub async fn now(State(shared): App, Extension(caller): Extension<Caller>, uri: Uri) -> Answer {
    let _turn = AT_ONCE.acquire().await.map_err(|_| Wrong::failed())?;
    reads(&shared, &caller)?;
    let texts = asked(&uri, "names").unwrap_or_default();
    let names = names(texts.split(',').filter(|name| !name.is_empty()))?;
    if names.is_empty() {
        let say = "Say which values, such as ?names=cpu.temp,cpu.load.";
        return Err(Wrong::new(StatusCode::BAD_REQUEST, "request", say));
    }
    let now = Reading::default().next(&shared.values, &Asked::from(names), true);
    let now = now.unwrap_or_else(|| value!({ "values": {} }));
    Ok(json(StatusCode::OK, &now))
}

/// Has a connection of its own tell it these from here on, in the place of those before.
pub async fn ask(
    State(shared): App,
    Extension(caller): Extension<Caller>,
    Path(connection): Path<String>,
    body: Bytes,
) -> Answer {
    reads(&shared, &caller)?;
    let WireControlNames { names: texts } = said(&body)?;
    let names = names(texts.iter().map(String::as_str))?;
    let connections = &shared.values.connections;
    match connections.ask(&connection, &caller, None, names) {
        Ok(()) => Ok(StatusCode::NO_CONTENT.into_response()),
        Err(NotTaken::Gone | NotTaken::Late(_)) => Err(Wrong::missing()),
    }
}
