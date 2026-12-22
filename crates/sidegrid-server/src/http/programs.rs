//! `/api/programs`: the programs the server has met by itself, and their icons for the library. A page never says where a file
//! is. The studio is told, since whoever lets a key start one has to see what that is.
use super::Shared;
use super::answer::{Answer, json};
use crate::store::{Refused, disk};
use axum::extract::{Path, State};
use axum::http::{StatusCode, header};
use axum::response::IntoResponse;
use sidegrid_formats::types::{WireAddedFile, WireProgram, WirePrograms};
use sidegrid_sources::programs::{self, Program};
use std::sync::Arc;

type App = State<Arc<Shared>>;

/// Icons are made this large at the most, in px.
const LARGE: (u32, u32) = (256, 256);

fn id(program: &Program) -> String {
    disk::version(program.path.as_bytes())
}

pub async fn all() -> Answer {
    let one = |program: Program| WireProgram {
        id: id(&program),
        run: program.path,
        title: program.title,
    };
    let programs = programs::met().into_iter().map(one).collect();
    Ok(json(StatusCode::OK, &WirePrograms { programs }))
}

/// What the program is called, and its icon as a PNG.
fn found(wanted: &str) -> Result<(String, Vec<u8>), Refused> {
    let mut all = programs::met().into_iter();
    let program = all.find(|own| id(own) == wanted).ok_or(Refused::Missing)?;
    let icon = programs::icon(&program).ok_or(Refused::Missing)?;
    Ok((program.title, icon))
}

pub async fn icon(State(shared): App, Path(wanted): Path<String>) -> Answer {
    let (_, icon) = shared.files(move |_| found(&wanted)).await?;
    Ok(([(header::CONTENT_TYPE, "image/png")], icon).into_response())
}

/// Puts the icon in the library, as any other picture.
pub async fn add(State(shared): App, Path(wanted): Path<String>) -> Answer {
    let added = shared.files(move |store| {
        let (title, icon) = found(&wanted)?;
        store.add_to_library(&format!("{title}.png"), &icon, LARGE)
    });
    let (name, had) = added.await?;
    let status = if had {
        StatusCode::OK
    } else {
        StatusCode::CREATED
    };
    Ok(json(status, &WireAddedFile { name, had }))
}
