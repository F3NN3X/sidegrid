//! `/api/export`: something of the user's own for others. The first call says what is in it and what isn't, and the second gives the file.
use super::answer::{Answer, json};
use super::packages::files;
use super::{Shared, said};
use crate::packages::{Wanted, Which};
use crate::store::Kind;
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::{StatusCode, header};
use axum::response::IntoResponse;
use sidegrid_formats::types::{WireMakeExport, WireMakeExportAlerts, WireMakeExportKind};
use std::sync::Arc;

type App = State<Arc<Shared>>;

pub async fn make(State(shared): App, body: Bytes) -> Answer {
    let asked: WireMakeExport = said(&body)?;
    let wanted = Wanted {
        page: asked.page.map(|page| page.to_string()),
        name: asked.name.to_string(),
        kind: match asked.kind {
            WireMakeExportKind::Screen => Kind::Screens,
            WireMakeExportKind::Theme => Kind::Themes,
            WireMakeExportKind::Widget => Kind::Widgets,
        },
        alerts: asked.alerts.map(|which| match which {
            WireMakeExportAlerts::Own => Which::Own,
            WireMakeExportAlerts::All => Which::All,
        }),
        title: asked.title.map(|title| title.to_string()),
        author: asked.author.map(|author| author.to_string()),
        chosen: None,
    };
    let pc = shared.here.pc.clone();
    let told = files(&shared, move |packages| packages.give(&wanted, &pc)).await?;
    Ok(json(StatusCode::CREATED, &told))
}

pub async fn fetch(State(shared): App, Path(name): Path<String>) -> Answer {
    let (file, bytes) = files(&shared, move |packages| packages.given(&name)).await?;
    let headers = [
        (header::CONTENT_TYPE, "application/octet-stream".to_string()),
        (
            header::CONTENT_DISPOSITION,
            format!("attachment; filename=\"{file}\""),
        ),
    ];
    Ok((headers, bytes).into_response())
}
