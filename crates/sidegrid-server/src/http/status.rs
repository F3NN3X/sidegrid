//! `/api/status`: that the server runs, and which version. How it is doing is only told to the app and the studio.
use super::Shared;
use super::answer::{Answer, json};
use super::table::is_app;
use crate::listen::Way;
use axum::extract::{ConnectInfo, Extension, State};
use axum::http::{HeaderMap, StatusCode};
use sidegrid_formats::types::{
    WireAside, WireBackupTrouble, WireCopy, WireData, WireLater, WireStatus,
};
use std::net::SocketAddr;
use std::sync::Arc;

pub async fn status(
    State(shared): State<Arc<Shared>>,
    ConnectInfo(from): ConnectInfo<SocketAddr>,
    Extension(way): Extension<Way>,
    headers: HeaderMap,
) -> Answer {
    let mut status = WireStatus {
        version: env!("CARGO_PKG_VERSION").to_string(),
        started: None,
        data: None,
    };
    if is_app(from.ip(), &headers, &way.token) {
        status.started = Some(shared.started.clone());
        let data = shared.files(|store| {
            let told = |a: crate::store::Aside| WireAside {
                file: a.file,
                why: a.why,
                now: a.now,
            };
            let copy = |c: crate::store::Copy| WireCopy {
                file: c.file,
                now: c.now,
            };
            let later = |l: crate::store::Later| WireLater {
                file: l.file,
                by: l.by,
            };
            Ok(WireData {
                copies: store.copies().into_iter().map(copy).collect(),
                state: store.state(),
                folder: store.root().display().to_string(),
                notes: store.notes(),
                backup: store.trouble().map(|own| WireBackupTrouble {
                    since: own.since,
                    say: own.say,
                }),
                aside: store.aside().into_iter().map(told).collect(),
                later: store.later().into_iter().map(later).collect(),
            })
        });
        status.data = Some(data.await?);
    }
    Ok(json(StatusCode::OK, &status))
}
