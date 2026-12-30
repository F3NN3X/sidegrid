//! `/api/files`: the user's documents. An answer has the version as its `ETag`, and a change says in `If-Match` which version it was
//! made from, or `If-None-Match: *` when it is new.
use super::answer::{Answer, Wrong, findings, json, raw_json};
use super::{Shared, editors};
use crate::displays::Caller;
use crate::log;
use crate::packages::sent;
use crate::store::{Doc, Kind, MadeFrom, Read, Refused, Saved, Store};
use axum::body::Bytes;
use axum::extract::{Extension, Path, State};
use axum::http::{HeaderMap, HeaderName, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use sidegrid_formats::types::{
    WireChecked, WireFile, WireFiles, WireGuide, WirePicture, WireSaved,
};
use sidegrid_sources::Host;
use std::sync::Arc;

/// Which backup was put back last, in the answer to a read, also when there is no such file. Whoever saves can say which one it knows of, and is told `stale` when there
/// was another one since.
/// What something that was thrown away goes by, to bring back that one and no other.
const THROWN_AWAY: HeaderName = HeaderName::from_static("sidegrid-thrown-away");
const RESTORED: HeaderName = HeaderName::from_static("sidegrid-restored");

type App = State<Arc<Shared>>;
type Name = Path<(String, String)>;

/// What the list of what was sent to Themely calls it.
fn sent_as(kind: Kind, id: &str) -> String {
    format!("{} mine/{id}", kind.word())
}

fn versioned(mut answer: Response, version: Option<String>) -> Response {
    let tag = version.and_then(|v| HeaderValue::try_from(format!("\"{v}\"")).ok());
    if let Some(tag) = tag {
        answer.headers_mut().insert(header::ETAG, tag);
    }
    answer
}

fn made_from(headers: &HeaderMap) -> Result<MadeFrom, Wrong> {
    let text = |name| headers.get(name).and_then(|v| v.to_str().ok());
    let version = text(header::IF_MATCH).and_then(|v| v.strip_prefix('"')?.strip_suffix('"'));
    let new = text(header::IF_NONE_MATCH) == Some("*");
    match version {
        Some(version) => Ok(MadeFrom::Version(version.to_string())),
        None if new => Ok(MadeFrom::Nothing),
        None => Err(Wrong::new(
            StatusCode::PRECONDITION_REQUIRED,
            "version",
            "The change doesn't say which version it was made from.",
        )),
    }
}

async fn read(shared: Arc<Shared>, doc: Doc) -> Answer {
    given(shared, move |store| store.read(&doc)).await
}

async fn given(
    shared: Arc<Shared>,
    read: impl FnOnce(&Store) -> Result<Read, Refused> + Send + 'static,
) -> Answer {
    // Asked before it is read: when one is put back in between, it is only read once more.
    let look = move |store: &Store| Ok((store.restored(), read(store)));
    let (restored, read) = shared.files(look).await?;
    let (mut answer, restored) = match read {
        Ok(read) => {
            let answer = versioned(raw_json(StatusCode::OK, read.json), read.version);
            (answer, read.restored)
        }
        Err(why) => (Wrong::from(why).into_response(), restored),
    };
    let restored = restored.and_then(|r| HeaderValue::try_from(r).ok());
    if let Some(restored) = restored {
        answer.headers_mut().insert(RESTORED, restored);
    }
    Ok(answer)
}

fn knows(headers: &HeaderMap) -> Option<String> {
    let knows = headers.get(RESTORED).and_then(|v| v.to_str().ok());
    knows.map(str::to_string)
}

async fn write(shared: Arc<Shared>, doc: Doc, headers: &HeaderMap, body: Bytes) -> Answer {
    let from = made_from(headers)?;
    let status = match from {
        MadeFrom::Nothing => StatusCode::CREATED,
        MadeFrom::Version(_) => StatusCode::OK,
    };
    let knows = knows(headers);
    let write = Arc::clone(&shared)
        .files(move |store| store.write_knowing(&doc, &body, &from, knows.as_deref()));
    saved(&shared, status, write.await?).await
}

/// Has the displays told of what was saved, and says so.
pub(super) async fn saved(shared: &Shared, status: StatusCode, saved: Saved) -> Answer {
    saved_saying(shared, status, saved, None).await
}

/// The same, with something the user has to know of it.
pub(super) async fn saved_saying(
    shared: &Shared,
    status: StatusCode,
    saved: Saved,
    say: Option<String>,
) -> Answer {
    let Saved {
        version,
        findings: found,
        copy,
        renamed,
    } = saved;
    shared.tell().await.map_err(|late| late.at(&version))?;
    let saved = WireSaved {
        version: version.clone(),
        findings: findings(found),
        copy,
        doc: renamed
            .and_then(|json| serde_json::from_slice(&json).ok())
            .unwrap_or_default(),
        say,
    };
    Ok(versioned(json(status, &saved), Some(version)))
}

/// The one there is of this kind, or the list of them.
pub async fn kind(State(shared): App, Path(kind): Path<String>) -> Answer {
    let kind = Kind::named(&kind)?;
    if !kind.many() {
        return read(shared, Doc::new(kind, None)?).await;
    }
    let listed = shared.files(move |store| store.list(kind)).await?;
    let files = listed.into_iter().map(|f| WireFile {
        id: f.id,
        title: f.title,
        busy: f.version.is_none().then_some(true),
        version: f.version,
    });
    let files = files.collect();
    Ok(json(StatusCode::OK, &WireFiles { files }))
}

pub async fn save_only(
    State(shared): App,
    Extension(caller): Extension<Caller>,
    Path(kind): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> Answer {
    let doc = Doc::new(Kind::named(&kind)?, None)?;
    editors::may_add(&shared, &caller, body.len()).await?;
    editors::may_say(&shared, &caller, &doc, || serde_json::from_slice(&body)).await?;
    write(shared, doc, &headers, body).await
}

pub async fn one(State(shared): App, Path((kind, id)): Name) -> Answer {
    read(shared, Doc::new(Kind::named(&kind)?, Some(&id))?).await
}

pub async fn save(
    State(shared): App,
    Extension(caller): Extension<Caller>,
    Path((kind, id)): Name,
    headers: HeaderMap,
    body: Bytes,
) -> Answer {
    let doc = Doc::new(Kind::named(&kind)?, Some(&id))?;
    editors::may_add(&shared, &caller, body.len()).await?;
    editors::may_say(&shared, &caller, &doc, || serde_json::from_slice(&body)).await?;
    write(shared, doc, &headers, body).await
}

/// Why another PC that edits can't delete this screen: the files that name it are none of its, and can't be saved any more without it.
fn needed(shared: &Shared, screen: &str) -> Result<(), Wrong> {
    let displays = shared.displays.all();
    let say = if displays.iter().any(|d| d["screen"] == screen) {
        "A display is set to show it. Give that one another screen first."
    } else if shared
        .values
        .setting("screen")
        .is_some_and(|usual| usual == screen)
    {
        "Displays without a screen of their own show it. That is chosen on the PC that runs Sidegrid."
    } else {
        return Ok(());
    };
    Err(Wrong::new(StatusCode::CONFLICT, "used", say))
}

pub async fn delete(
    State(shared): App,
    Extension(caller): Extension<Caller>,
    Path((kind, id)): Name,
    headers: HeaderMap,
) -> Answer {
    let doc = Doc::new(Kind::named(&kind)?, Some(&id))?;
    if doc.kind == Kind::Screens && matches!(caller, Caller::Editor { .. }) {
        needed(&shared, &format!("mine/{id}"))?;
    }
    editors::may_delete(&shared, &caller, &doc).await?;
    let (from, thing) = (made_from(&headers)?, sent_as(doc.kind, &id));
    let delete = Arc::clone(&shared).files(move |store| {
        let entry = store.delete(&doc, &from)?;
        if let MadeFrom::Version(version) = &from {
            // It is gone, whether that can be written or not.
            if let Err(why) = sent::deleted(store, &thing, version) {
                log::say(&format!(
                    "that something sent to Themely was deleted isn't written: {why:?}"
                ));
            }
        }
        Ok(entry)
    });
    let entry = delete.await?;
    shared.tell().await?;
    let mut answer = StatusCode::NO_CONTENT.into_response();
    if let Ok(entry) = HeaderValue::from_str(&entry) {
        answer.headers_mut().insert(THROWN_AWAY, entry);
    }
    Ok(answer)
}

/// The one that was thrown away in the version of `If-Match`, as it was, and with this name from now on.
pub async fn put_back(
    State(shared): App,
    Extension(caller): Extension<Caller>,
    Path((kind, id)): Name,
    headers: HeaderMap,
) -> Answer {
    let doc = Doc::new(Kind::named(&kind)?, Some(&id))?;
    let MadeFrom::Version(version) = made_from(&headers)? else {
        return Err(Wrong::missing());
    };
    let entry = headers.get(THROWN_AWAY).and_then(|v| v.to_str().ok());
    let entry = entry.map(str::to_string);
    editors::may_put_back(&shared, &caller, &doc, &version, entry.as_deref()).await?;
    let thing = sent_as(doc.kind, &id);
    let put = Arc::clone(&shared).files(move |store| {
        let put = store.put_back(&doc, &version, entry.as_deref())?;
        // Otherwise the user is asked once more whether it is the same.
        let _ = sent::put_back(store, &thing, &version);
        Ok(put)
    });
    saved(&shared, StatusCode::CREATED, put.await?).await
}

/// The script beside one of the user's own widgets.
pub async fn script(State(shared): App, Path((kind, id)): Name) -> Answer {
    let doc = Doc::new(Kind::named(&kind)?, Some(&id))?;
    given(shared, move |store| store.script(&doc)).await
}

pub async fn save_script(
    State(shared): App,
    Path((kind, id)): Name,
    headers: HeaderMap,
    body: Bytes,
) -> Answer {
    let doc = Doc::new(Kind::named(&kind)?, Some(&id))?;
    let from = made_from(&headers)?;
    let knows = knows(&headers);
    let write = Arc::clone(&shared)
        .files(move |store| store.write_script(&doc, &body, &from, knows.as_deref()));
    saved(&shared, StatusCode::OK, write.await?).await
}

/// The last settings that could be used, in the place of a file that can't be.
pub async fn settings_back(State(shared): App) -> Answer {
    let back = Arc::clone(&shared).files(|store| store.last_good_back());
    saved(&shared, StatusCode::OK, back.await?).await
}

/// What the checker says about it, without saving it.
pub async fn check(State(shared): App, Path((kind, id)): Name, body: Bytes) -> Answer {
    let doc = Doc::new(Kind::named(&kind)?, Some(&id))?;
    let found = shared.files(move |store| store.look(&doc, &body)).await?;
    let findings = findings(found);
    Ok(json(StatusCode::OK, &WireChecked { findings }))
}

/// Makes the folder of one of the user's own themes ready for an agent, and says where it is. No program is started.
pub async fn guide(State(shared): App, Path((kind, id)): Name) -> Answer {
    let doc = Doc::new(Kind::named(&kind)?, Some(&id))?;
    let (folder, aside) = shared.files(move |store| store.guide(&doc)).await?;
    let whole = |path: std::path::PathBuf| {
        let whole = std::path::absolute(&path).unwrap_or(path);
        whole.display().to_string()
    };
    let (folder, aside) = (whole(folder), aside.map(whole));
    Ok(json(StatusCode::OK, &WireGuide { folder, aside }))
}

/// A picture beside a screen: the body is the picture itself.
pub async fn picture(
    State(shared): App,
    Extension(caller): Extension<Caller>,
    Path((kind, id)): Name,
    body: Bytes,
) -> Answer {
    if Kind::named(&kind)? != Kind::Screens {
        return Err(Wrong::missing());
    }
    let screen = Doc::new(Kind::Screens, Some(&id))?;
    editors::may_add(&shared, &caller, body.len()).await?;
    let keep = shared.files(move |store| store.picture(&screen, &body));
    let picture = keep.await?;
    Ok(json(StatusCode::CREATED, &WirePicture { picture }))
}
