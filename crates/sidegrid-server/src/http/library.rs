//! `/api/library`: the user's own pictures, videos and fonts. Only the app lists and changes them. A display gets those its screen names,
//! and is told of no other.
use super::answer::{Answer, Wrong, json};
use super::live::not_on_it;
use super::{Shared, asked, editors, fonts, pages};
use crate::clock;
use crate::displays::Caller;
use crate::store::{InLibrary, Kind, LARGEST_SIDE, Use, disk};
use axum::body::Bytes;
use axum::extract::{Extension, Path, State};
use axum::http::{HeaderMap, StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};
use serde_json::{Value, json as value};
use sidegrid_formats::types::WireAddedFile;
use std::sync::Arc;

type App = State<Arc<Shared>>;

/// What a picture has to fill when nobody says: the usual monitor.
const USUAL: (u32, u32) = (1920, 1080);

pub(super) fn used(own: &Use) -> Value {
    let mut told = value!({ "kind": own.kind });
    if let Some(id) = &own.id {
        told["id"] = id.as_str().into();
    }
    if let Some(title) = &own.title {
        told["title"] = title.as_str().into();
    }
    if own.kind == "screens" {
        told["pages"] = value!(own.pages);
        told["everywhere"] = own.everywhere.into();
        told["template"] = own.template.into();
        if own.rules {
            told["rules"] = true.into();
        }
    }
    told
}

fn file(own: InLibrary) -> Value {
    let uses: Vec<_> = own.uses.iter().map(used).collect();
    let mut told = value!({ "name": own.name, "kind": own.kind, "bytes": own.bytes, "uses": uses });
    if let Some((width, height)) = own.size {
        told["width"] = width.into();
        told["height"] = height.into();
    }
    let texts = [
        ("changed", own.changed.map(clock::iso)),
        ("version", own.version),
        ("same", own.same),
        ("problem", own.problem),
        ("told", own.told),
    ];
    if let Some(first) = own.faces.first() {
        let about = &first.about;
        let faces: Vec<_> = own.faces.iter().map(fonts::told).collect();
        let is_free = own.faces.iter().all(|face| face.about.is_free);
        told["font"] = value!({
            "family": about.family, "google": about.is_google, "faces": faces, "free": is_free, "lacks": about.lacks,
        });
        for (key, text) in [("licence", &about.licence), ("by", &about.by)] {
            if let Some(text) = text {
                told["font"][key] = text.as_str().into();
            }
        }
    }
    for (key, text) in texts {
        if let Some(text) = text {
            told[key] = text.into();
        }
    }
    told
}

/// Another PC that edits isn't told which alert it is that uses a file, only that one does.
fn hidden(own: Use) -> Use {
    let is_its = Kind::named(own.kind).is_ok_and(Kind::is_for_editors);
    if is_its {
        return own;
    }
    Use {
        kind: own.kind,
        ..Use::default()
    }
}

pub async fn all(State(shared): App, Extension(caller): Extension<Caller>) -> Answer {
    let (mut files, mut unsure) = shared.files(|store| store.library()).await?;
    if matches!(caller, Caller::Editor { .. }) {
        for file in &mut files {
            file.uses = std::mem::take(&mut file.uses)
                .into_iter()
                .map(hidden)
                .collect();
        }
        unsure = unsure.into_iter().map(hidden).collect();
    }
    let files: Vec<_> = files.into_iter().map(file).collect();
    let unsure: Vec<_> = unsure.iter().map(used).collect();
    Ok(json(
        StatusCode::OK,
        &value!({ "files": files, "unsure": unsure }),
    ))
}

/// Such as `1920x550`.
fn size(text: &str) -> Option<(u32, u32)> {
    let (width, height) = text.split_once('x')?;
    let side = |text: &str| text.parse().ok().filter(|n| (1..=LARGEST_SIDE).contains(n));
    Some((side(width)?, side(height)?))
}

/// Adds the file that is the body. `?name=` is what it was called, and `?fills=1920x550` how large a picture has to be.
pub async fn add(
    State(shared): App,
    Extension(caller): Extension<Caller>,
    uri: Uri,
    body: Bytes,
) -> Answer {
    editors::may_add(&shared, &caller, body.len()).await?;
    let name = asked(&uri, "name").unwrap_or_default();
    let fills = match asked(&uri, "fills") {
        Some(text) => size(&text).ok_or_else(|| {
            let say = "A size is written like 1920x550.";
            Wrong::new(StatusCode::BAD_REQUEST, "size", say)
        })?,
        None => USUAL,
    };
    let add = shared.files(move |store| store.add_to_library(&name, &body, fills));
    let (name, had) = add.await?;
    let status = if had {
        StatusCode::OK
    } else {
        StatusCode::CREATED
    };
    Ok(json(status, &WireAddedFile { name, had }))
}

fn version(headers: &HeaderMap) -> Result<String, Wrong> {
    let given = headers.get(header::IF_MATCH);
    let given = given.and_then(|v| v.to_str().ok()?.strip_prefix('"')?.strip_suffix('"'));
    given.map(str::to_string).ok_or_else(|| {
        let say = "This doesn't say which version of the file is meant.";
        Wrong::new(StatusCode::PRECONDITION_REQUIRED, "version", say)
    })
}

/// Throws the version of `If-Match` away. What is used goes only with `?told=`, which the list has for each file.
pub async fn delete(
    State(shared): App,
    Path(name): Path<String>,
    uri: Uri,
    headers: HeaderMap,
) -> Answer {
    let (from, told) = (version(&headers)?, asked(&uri, "told"));
    let delete =
        shared.files(move |store| store.delete_from_library(&name, &from, told.as_deref()));
    delete.await?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

/// The one that was thrown away in the version of `If-Match` is there again.
pub async fn put_back(State(shared): App, Path(name): Path<String>, headers: HeaderMap) -> Answer {
    let from = version(&headers)?;
    let put = shared.files(move |store| store.put_back_in_library(&name, &from));
    put.await?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

fn drawn((ending, bytes): (&'static str, Vec<u8>)) -> Response {
    let headers = [
        (header::CONTENT_TYPE, pages::kind(&format!(".{ending}"))),
        (header::CACHE_CONTROL, "no-cache"),
    ];
    (headers, bytes).into_response()
}

/// A picture small, for the studio's list.
pub async fn small(State(shared): App, Path(name): Path<String>) -> Answer {
    let small = shared.files(move |store| store.small_from_library(&name));
    Ok(drawn(small.await?))
}

/// A file that the display's screen or one of its themes names. A page that has it already, as it is now, is only told so: a video can be
/// large, and is asked for each time its page is shown.
pub async fn one(
    State(shared): App,
    Extension(caller): Extension<Caller>,
    Path(name): Path<String>,
    headers: HeaderMap,
) -> Answer {
    if shared.may(&caller).is_some_and(|may| !may.library(&name)) {
        return Err(not_on_it());
    }
    let read = shared.files(move |store| {
        let file = store.library_file(&name)?;
        Ok((format!("\"{}\"", disk::version(&file.1)), file))
    });
    let (tag, file) = read.await?;
    let has = headers.get(header::IF_NONE_MATCH);
    let mut answer = if has.is_some_and(|has| has.as_bytes() == tag.as_bytes()) {
        let headers = [(header::CACHE_CONTROL, "no-cache")];
        (StatusCode::NOT_MODIFIED, headers).into_response()
    } else {
        drawn(file)
    };
    if let Ok(tag) = tag.parse() {
        answer.headers_mut().insert(header::ETAG, tag);
    }
    Ok(answer)
}
