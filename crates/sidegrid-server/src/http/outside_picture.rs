//! `/api/outside-picture`: a picture from the internet, by its address. A display is given only one that its own screen names just like that,
//! and the app and another PC that edits one that any screen names: nobody can have the server ask for an address that isn't in a file.
use super::answer::{Answer, Wrong, unless_had};
use super::live::not_on_it;
use super::{Shared, asked};
use crate::displays::Caller;
use crate::store::{Kind, Refused, Store};
use axum::extract::{Extension, State};
use axum::http::{HeaderMap, StatusCode, Uri};
use sidegrid_formats::{Known, screen};
use std::sync::Arc;

/// Whether any screen there is names it: one of the user's, of a package or of Sidegrid.
fn is_named(store: &Store, address: &str) -> Result<bool, Refused> {
    let own = store.list(Kind::Screens)?.into_iter();
    let own = own.map(|screen| format!("mine/{}", screen.id));
    Ok(store.within(|root| {
        let packages = Known::installed(root);
        let theirs = packages.iter().flat_map(|package| {
            let names = package.screens.keys();
            names.map(|name| format!("{}/{name}", package.id))
        });
        let names = |name: String| {
            let shown = screen::screen(root, &name);
            shown.is_some_and(|shown| shown.uses.pictures.contains(address))
        };
        own.chain(theirs).any(names)
    }))
}

pub async fn picture(
    State(shared): State<Arc<Shared>>,
    Extension(caller): Extension<Caller>,
    uri: Uri,
    headers: HeaderMap,
) -> Answer {
    let address = asked(&uri, "address").ok_or_else(Wrong::missing)?;
    let may = shared.may(&caller);
    let may = match may.filter(|_| !matches!(caller, Caller::Editor { .. })) {
        Some(may) => may.picture(&address),
        None => {
            let address = address.clone();
            let looked = Arc::clone(&shared).files(move |store| is_named(store, &address));
            looked.await?
        }
    };
    if !may {
        return Err(not_on_it());
    }
    let found = shared.outside.picture(&address).await;
    let found = found.map_err(|say| Wrong::new(StatusCode::BAD_GATEWAY, "picture", say))?;
    let (kind, bytes) = found;
    shared
        .files(move |_| Ok(unless_had(&headers, kind, bytes)))
        .await
}
