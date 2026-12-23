//! `/api/market`: the packages on Themely, for the studio. Installing one goes on as with a file: `/api/package-offers`.
use super::answer::{Answer, Wrong, json};
use super::{Shared, asked};
use crate::market::Not;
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
            Not::Limit(_) => (StatusCode::SERVICE_UNAVAILABLE, "limit"),
            Not::Wrong(_) => (StatusCode::BAD_GATEWAY, "not-believed"),
            Not::Old => (StatusCode::SERVICE_UNAVAILABLE, "old"),
            Not::Missing => (StatusCode::NOT_FOUND, "missing"),
            Not::SignIn(_) | Not::SignInAgain(_) => (StatusCode::UNPROCESSABLE_ENTITY, "sign-in"),
            Not::Buy(_) => (StatusCode::UNPROCESSABLE_ENTITY, "buy"),
            Not::Back(_) => (StatusCode::UNPROCESSABLE_ENTITY, "paid-back"),
            Not::Pulled(_) => (StatusCode::UNPROCESSABLE_ENTITY, "pulled"),
            Not::Unsigned { .. } => (StatusCode::UNPROCESSABLE_ENTITY, "unsigned"),
            Not::Say(_) => (StatusCode::UNPROCESSABLE_ENTITY, "package"),
        };
        Self::new(status, code, why.to_string())
    }
}

/// With `?now=true` Themely is asked again, however it went before.
pub async fn all(State(shared): App, uri: Uri) -> Answer {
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
