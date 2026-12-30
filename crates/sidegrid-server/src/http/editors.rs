//! What another PC that edits may write. A page from the internet can be told a value by its address, and a picture that is fetched tells
//! somebody when it is shown. So addresses, web pages and scripts come from the PC that runs Sidegrid alone. What is there already stays,
//! and may be moved.
use super::Shared;
use super::answer::Wrong;
use crate::displays::Caller;
use crate::pc;
use crate::store::{Doc, Kind, Refused, Store};
use axum::http::StatusCode;
use serde_json::{Map, Value};
use sidegrid_formats::piece::Pieces;
use sidegrid_formats::screen::part_folder;
use sidegrid_formats::{Known, piece};
use std::path::Path;
use std::sync::Arc;

/// Why it can't save, copy, delete or bring back such a widget.
const WIDGET: &str = "A widget with a script or a web page in it can only be changed or copied on the PC that runs Sidegrid.";
/// Why it can't give a card such a widget, or have it show something else.
const CARD: &str = "This widget uses a script or web page. You can move it here. Make other changes on the PC running Sidegrid.";
const OUTSIDE: &str = "A new web page or a picture from the internet can only be added on the PC that runs Sidegrid. Pictures of the library work here.";

/// The one that asks for its address by a setting, and fills nothing into it. That address is looked at like any other.
const WEB_PAGE: &str = "sidegrid/web-page";

/// So many bytes stay free on the disk whatever is sent.
const KEEPS_FREE: u64 = 2 << 30;

fn no(why: &str) -> Wrong {
    Wrong::new(StatusCode::FORBIDDEN, "this-pc", why)
}

/// Whether an address of the internet is in this text, wherever it stands: something else can be filled in before it. A browser takes
/// `https:one.example` too, leaves out tabs and line ends, and has its own way to begin for `//one.example`.
fn is_address(text: &str) -> bool {
    let kept = text.chars().filter(|c| !matches!(c, '\t' | '\n' | '\r'));
    let text = kept.collect::<String>().to_ascii_lowercase();
    let slash = ['/', '\\'];
    let rest = text.trim().strip_prefix(slash);
    let is_short = rest.is_some_and(|rest| rest.starts_with(slash))
        && url::Url::parse(&format!("https:{}", text.trim())).is_ok();
    is_short || text.contains("http:") || text.contains("https:")
}

/// Goes through all of it, and stops at the first of which this is true.
fn any<'a>(doc: &'a Value, is: &mut dyn FnMut(&'a Value) -> bool) -> bool {
    is(doc)
        || match doc {
            Value::Array(all) => all.iter().any(|one| any(one, is)),
            Value::Object(all) => all.values().any(|one| any(one, is)),
            _ => false,
        }
}

/// Every text with an address in it, also where the name of something stands.
fn addresses(doc: &Value) -> Vec<&str> {
    let mut found = Vec::new();
    any(doc, &mut |one| {
        match one {
            Value::String(text) => found.push(text.as_str()),
            Value::Object(all) => found.extend(all.keys().map(String::as_str)),
            _ => {}
        }
        false
    });
    found.retain(|text| is_address(text));
    found
}

/// The web pages in the islands of a screen. Values are filled into those, so an address that only stood in a setting is no such page.
fn island_pages(doc: &Value) -> Vec<&Value> {
    let (mut islands, mut found) = (Vec::new(), Vec::new());
    any(doc, &mut |one| {
        islands.extend(one.get("island"));
        false
    });
    for island in islands {
        any(island, &mut |one| {
            found.extend(one.get("web"));
            false
        });
    }
    found
}

/// All that is said of each card, but for its name and where it lies.
fn cards(doc: &Value) -> Vec<(&str, Map<String, Value>)> {
    let mut found = Vec::new();
    any(doc, &mut |one| {
        if let (Some(card), Some(widget)) = (one.as_object(), one["widget"].as_str()) {
            let said = card
                .iter()
                .filter(|(key, _)| !["id", "at"].contains(&key.as_str()));
            found.push((widget, said.map(|(k, v)| (k.clone(), v.clone())).collect()));
        }
        false
    });
    found
}

/// Whether this widget has a web page in it, or a script. Either can carry a value somewhere else. Nobody is asked what a widget of the
/// user's own may do, so those are made on this PC alone.
fn carries(doc: &Value) -> bool {
    any(doc, &mut |one| {
        let is_one = |key: &str| one.get(key).is_some_and(|one| !one.is_object());
        is_one("web") || is_one("script")
    })
}

fn shared_parts(root: &Path) -> Pieces {
    Known::read(&root.join("mine"), "mine").pieces
}

/// The same with what is in its shared parts. One that isn't there can be any when it is back.
fn carries_with(doc: &Value, pieces: &Pieces) -> bool {
    carries(doc) || !piece::is_whole(doc, pieces) || carries(&piece::filled_in(doc.clone(), pieces))
}

/// The same of the one with this name. One that can't be read can be any when it is back.
fn is_carrier(store: &Store, name: &str, pieces: &Pieces) -> bool {
    let doc = match name.split_once('/') {
        Some(("sidegrid", id)) => Known::builtin().widgets.get(id).cloned(),
        Some(("mine", id)) => stored(store, Kind::Widgets, id).ok().flatten(),
        _ => store.within(|root| {
            let file = part_folder(root, name, "widgets")?.join("widget.json");
            serde_json::from_slice(&std::fs::read(file).ok()?).ok()
        }),
    };
    doc.is_none_or(|doc| carries_with(&doc, pieces))
}

/// Whether it is what a widget draws, or a part of that.
fn is_drawn(kind: Kind) -> bool {
    matches!(kind, Kind::Widgets | Kind::Pieces)
}

fn stored(store: &Store, kind: Kind, id: &str) -> Result<Option<Value>, Refused> {
    now(store, &Doc::new(kind, Some(id))?)
}

/// What is saved of it. None when it isn't there, or is no document.
fn now(store: &Store, doc: &Doc) -> Result<Option<Value>, Refused> {
    match store.read(doc) {
        Ok(read) => Ok(serde_json::from_slice(&read.json).ok()),
        Err(Refused::Missing | Refused::NoTheme | Refused::Broken(..) | Refused::OfLater(..)) => {
            Ok(None)
        }
        Err(why) => Err(why),
    }
}

/// Why this can't be what is saved of it from now on.
fn why_not(store: &Store, doc: &Doc, new: &Value) -> Result<Option<&'static str>, Refused> {
    let old = now(store, doc)?.unwrap_or_default();
    if is_drawn(doc.kind) && (carries(new) || carries(&old)) {
        return Ok(Some(WIDGET));
    }
    // One with a shared part has what that has, and says there which address it is.
    if doc.kind == Kind::Widgets {
        let pieces = store.within(shared_parts);
        if [new, &old].iter().any(|own| carries_with(own, &pieces)) {
            return Ok(Some(WIDGET));
        }
    }
    let had = addresses(&old);
    if !addresses(new).iter().all(|one| had.contains(one)) {
        return Ok(Some(OUTSIDE));
    }
    if doc.kind != Kind::Screens {
        return Ok(None);
    }
    let had = island_pages(&old);
    if !island_pages(new).iter().all(|one| had.contains(one)) {
        return Ok(Some(OUTSIDE));
    }
    let had = cards(&old);
    let others = cards(new).into_iter().filter(|card| !had.contains(card));
    let mut others = others.filter(|(widget, _)| *widget != WEB_PAGE).peekable();
    if others.peek().is_none() {
        return Ok(None);
    }
    let pieces = store.within(shared_parts);
    let is_new = others.any(|(widget, _)| is_carrier(store, widget, &pieces));
    Ok(is_new.then_some(CARD))
}

/// Whether it may save this, or leave it as a draft, which is saved on this PC later.
pub async fn may_say(
    shared: &Arc<Shared>,
    caller: &Caller,
    doc: &Doc,
    new: impl FnOnce() -> serde_json::Result<Value>,
) -> Result<(), Wrong> {
    if !matches!(caller, Caller::Editor { .. }) {
        return Ok(());
    }
    let new = new().map_err(|e| Refused::Unusable(format!("This is no document: {e}")))?;
    let doc = doc.clone();
    let look = Arc::clone(shared).files(move |store| why_not(store, &doc, &new));
    look.await?.map_or(Ok(()), |why| Err(no(why)))
}

/// Whether it may delete this. Another one with its name would have cards that were made for that one, once this is back.
pub async fn may_delete(shared: &Arc<Shared>, caller: &Caller, doc: &Doc) -> Result<(), Wrong> {
    if !is_drawn(doc.kind) || !matches!(caller, Caller::Editor { .. }) {
        return Ok(());
    }
    let doc = doc.clone();
    let look = move |store: &Store| {
        let now = now(store, &doc)?;
        Ok(now.is_some_and(|doc| carries_with(&doc, &store.within(shared_parts))))
    };
    match Arc::clone(shared).files(look).await? {
        true => Err(no(WIDGET)),
        false => Ok(()),
    }
}

/// The same for bringing back the one that was thrown away in this version.
pub async fn may_put_back(
    shared: &Arc<Shared>,
    caller: &Caller,
    doc: &Doc,
    version: &str,
    entry: Option<&str>,
) -> Result<(), Wrong> {
    if !is_drawn(doc.kind) || !matches!(caller, Caller::Editor { .. }) {
        return Ok(());
    }
    let (doc, version) = (doc.clone(), version.to_string());
    let entry = entry.map(str::to_string);
    let look = move |store: &Store| {
        let gone = store.thrown_away(&doc, &version, entry.as_deref())?;
        let gone = serde_json::from_slice(&gone);
        Ok(gone.is_ok_and(|doc| !carries_with(&doc, &store.within(shared_parts))))
    };
    match Arc::clone(shared).files(look).await? {
        true => Ok(()),
        false => Err(no(WIDGET)),
    }
}

/// Whether it may call something this. A name that is an address would be one that is there already.
pub fn may_call(title: &str) -> Result<(), Wrong> {
    match is_address(title) {
        true => Err(no(OUTSIDE)),
        false => Ok(()),
    }
}

/// Whether it may have a copy of this. `root`: the user's folder.
pub fn may_copy(root: &Path, kind: Kind, doc: &Value) -> Result<(), Refused> {
    match is_drawn(kind) && carries_with(doc, &shared_parts(root)) {
        true => Err(Refused::Unusable(WIDGET.into())),
        false => Ok(()),
    }
}

/// Whether so many bytes more of it still fit. The PC that runs Sidegrid needs its disk for other things too.
pub async fn may_add(shared: &Arc<Shared>, caller: &Caller, bytes: usize) -> Result<(), Wrong> {
    if !matches!(caller, Caller::Editor { .. }) {
        return Ok(());
    }
    let look = |store: &Store| Ok(store.within(pc::file::free));
    let free = Arc::clone(shared).files(look).await?;
    if free.is_ok_and(|free| free >= KEEPS_FREE + bytes as u64) {
        return Ok(());
    }
    let say = "Free space on the PC running Sidegrid before adding files.";
    Err(Wrong::new(StatusCode::INSUFFICIENT_STORAGE, "full", say))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_is_one_however_it_is_written() {
        for text in [
            "https://evil.example/{calendar.next}",
            "https:evil.example",
            " HTTPS:\\\\evil.example",
            "ht\ttps://evil.example",
            "{set.nothing}https://evil.example",
            "//evil.example/a.png",
            "\\\\evil.example",
            "http://192.168.1.2",
        ] {
            assert!(is_address(text), "{text:?}");
        }
        for text in [
            "mine/desk.webp",
            "files/a.png",
            "// SYSTEM",
            "/ 8 cores",
            "{media.cover}",
            "CPU",
        ] {
            assert!(!is_address(text), "{text:?}");
        }
    }
}
