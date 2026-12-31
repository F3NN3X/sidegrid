//! `/api/market`: the packages on Themely, for the studio. Installing one goes on as with a file: `/api/package-offers`.
use super::answer::{Answer, Wrong, json, raw_json};
use super::display::{chosen, is_drawn};
use super::{Shared, asked, pages};
use crate::logic::{SCRIPT, script_in};
use crate::market::{Not, Tried};
use crate::store::{Refused, Store};
use crate::themes;
use axum::extract::{Path, State};
use axum::http::{StatusCode, Uri, header};
use axum::response::IntoResponse;
use sidegrid_sources::asking::Pace;
use std::sync::Arc;

type App = State<Arc<Shared>>;

impl From<Not> for Wrong {
    fn from(why: Not) -> Self {
        let (status, code) = match why {
            Not::Package(why) => return why.into(),
            Not::Failed => return Self::failed(),
            Not::Away(_) | Not::Often | Not::Wait => (StatusCode::SERVICE_UNAVAILABLE, "away"),
            Not::Limit(_) => (StatusCode::UNPROCESSABLE_ENTITY, "limit"),
            Not::Wrong(_) => (StatusCode::BAD_GATEWAY, "not-believed"),
            Not::Old => (StatusCode::SERVICE_UNAVAILABLE, "old"),
            Not::Missing => (StatusCode::NOT_FOUND, "missing"),
            Not::SignIn(_) | Not::SignInAgain(_) => (StatusCode::UNPROCESSABLE_ENTITY, "sign-in"),
            Not::Buy(_) => (StatusCode::UNPROCESSABLE_ENTITY, "buy"),
            Not::Back(_) => (StatusCode::UNPROCESSABLE_ENTITY, "paid-back"),
            Not::Pulled(_) => (StatusCode::UNPROCESSABLE_ENTITY, "pulled"),
            Not::Unsigned { .. } => (StatusCode::UNPROCESSABLE_ENTITY, "unsigned"),
            Not::NoSender => (StatusCode::UNPROCESSABLE_ENTITY, "send-sign-in"),
            Not::NoLook(_) => (StatusCode::CONFLICT, "send-look"),
            Not::IsNext(_) => (StatusCode::CONFLICT, "send-next"),
            Not::Say(_) => (StatusCode::UNPROCESSABLE_ENTITY, "package"),
        };
        Self::new(status, code, why.to_string())
    }
}

/// With `?now=true` Themely is asked again, however it went before. With `?kept=true` it isn't asked at all.
pub async fn all(State(shared): App, uri: Uri) -> Answer {
    if asked(&uri, "kept").is_some_and(|kept| kept == "true") {
        return Ok(json(StatusCode::OK, &shared.market.told_as_kept().await));
    }
    let is_now = asked(&uri, "now").is_some_and(|now| now == "true");
    Ok(json(StatusCode::OK, &shared.market.told(is_now).await))
}

/// Whether somebody is signed in, and what they bought. With `?now=true` Themely is asked for that.
pub async fn account(State(shared): App, uri: Uri) -> Answer {
    let is_now = asked(&uri, "now").is_some_and(|now| now == "true");
    Ok(json(StatusCode::OK, &shared.market.account(is_now).await?))
}

pub async fn sign_in(State(shared): App) -> Answer {
    Ok(json(StatusCode::OK, &shared.market.sign_in().await?))
}

pub async fn sign_out(State(shared): App) -> Answer {
    Ok(json(StatusCode::OK, &shared.market.sign_out().await?))
}

/// Gets a package with what it needs. Nothing is installed before the user says yes.
pub async fn offer(State(shared): App, Path(id): Path<String>) -> Answer {
    let told = shared.market.offer(&shared.packages, &id).await?;
    Ok(json(StatusCode::CREATED, &told))
}

/// Gets a package to be tried before it is installed. The one that was tried until now goes.
pub async fn try_out(State(shared): App, Path(id): Path<String>) -> Answer {
    let told = shared.market.try_out(&shared.packages, &id).await?;
    Ok(json(StatusCode::CREATED, &told))
}

pub async fn end_trying(State(shared): App, Path(id): Path<String>) -> Answer {
    shared.market.end_trying(&id);
    Ok(StatusCode::NO_CONTENT.into_response())
}

pub async fn end_tried(State(shared): App, Path(key): Path<String>) -> Answer {
    shared.market.end_tried(&key);
    Ok(StatusCode::NO_CONTENT.into_response())
}

async fn tried(shared: &Shared, key: &str) -> Result<Arc<Tried>, Wrong> {
    let tried = shared.market.tried(key).await;
    tried.ok_or_else(Wrong::missing)
}

/// Reads something of it that can have a script in it. One whose files are others now than those that were checked ends.
async fn unchanged<T: Send + 'static>(
    shared: Arc<Shared>,
    tried: Arc<Tried>,
    key: &str,
    read: impl FnOnce(&Store, &Tried) -> Result<T, Refused> + Send + 'static,
) -> Result<T, Wrong> {
    let found = Arc::clone(&shared).files(move |store| {
        // Its folder stays for as long as it is read.
        let is_it = tried.is_unchanged();
        is_it.then(|| read(store, &tried)).transpose()
    });
    if let Some(found) = found.await? {
        return Ok(found);
    }
    shared.market.end_tried(key);
    Err(Wrong::missing())
}

/// Whether it is still tried, and what is in it.
pub async fn tried_now(State(shared): App, Path(key): Path<String>) -> Answer {
    Ok(json(StatusCode::OK, &tried(&shared, &key).await?.told))
}

/// A theme of it, whole.
pub async fn tried_theme(
    State(shared): App,
    Path((key, package, theme)): Path<(String, String, String)>,
    uri: Uri,
) -> Answer {
    let tried = tried(&shared, &key).await?;
    let folder = tried.theme(&package, &theme).ok_or_else(Wrong::missing)?;
    let (palette, options) = chosen(&uri)?;
    let themes = Arc::clone(&shared.themes);
    let runs = shared.values.may_run();
    let read = unchanged(shared, tried, &key, move |_, tried| {
        themes.whole_in(folder, tried.digest(), palette.as_deref(), &options, runs)
    });
    Ok(raw_json(StatusCode::OK, read.await?))
}

/// A font or a picture of a theme of it.
pub async fn tried_file(
    State(shared): App,
    Path((key, package, theme, file)): Path<(String, String, String, String)>,
) -> Answer {
    let tried = tried(&shared, &key).await?;
    let folder = tried.theme(&package, &theme).ok_or_else(Wrong::missing)?;
    if !pages::is_plain(&file) || !is_drawn(&file) {
        return Err(Wrong::missing());
    }
    let headers = [
        (header::CONTENT_TYPE, pages::kind(&file)),
        (header::CACHE_CONTROL, "no-store"),
    ];
    let read = shared.files(move |_| {
        let _tried = tried;
        themes::file_in(folder, &file).ok_or(Refused::Missing)
    });
    Ok((headers, read.await?).into_response())
}

/// The script of a widget of it, when scripts may run.
pub async fn tried_script(
    State(shared): App,
    Path((key, package, widget)): Path<(String, String, String)>,
) -> Answer {
    let tried = tried(&shared, &key).await?;
    let folder = tried.scripted(&package, &widget);
    let folder = folder.filter(|_| shared.values.may_run());
    let folder = folder.ok_or_else(Wrong::missing)?;
    let read = unchanged(shared, tried, &key, move |store, _| {
        script_in(store.root(), &folder).ok_or(Refused::Missing)
    });
    Ok(([(header::CONTENT_TYPE, pages::kind(SCRIPT))], read.await?).into_response())
}

/// An icon or a picture of a package that is shown now, by its address.
pub async fn picture(State(shared): App, uri: Uri) -> Answer {
    let address = asked(&uri, "address").ok_or_else(Wrong::missing)?;
    let (kind, bytes) = shared.market.picture(&address).await?;
    Ok(([(header::CONTENT_TYPE, kind)], bytes).into_response())
}

/// How the installed packages stand to what is on Themely.
pub async fn updates(State(shared): App) -> Answer {
    Ok(json(StatusCode::OK, &shared.market.updates().await?))
}

/// Somebody wants them looked at now. It goes on by itself, and `GET` says how it is.
pub async fn update(State(shared): App) -> Answer {
    if let Some(looking) = shared.market.begins_to_look() {
        let own = Arc::clone(&shared);
        tokio::spawn(async move {
            let (market, packages) = (&own.market, &own.packages);
            market
                .update(packages, Pace::Person, &own.stop, looking)
                .await
        });
    }
    updates(State(shared)).await
}
