//! What a plugin can be asked to do: only what its plugin.json lists, with what that says it takes. The app sends it, and never the
//! script.
use super::door::{No, whole as plain};
use super::one::One;
use super::sending::{Sends, at, holds};
use crate::values::about::fits;
use crate::values::commands::{NotDone, check_with};
use serde_json::{Map, Value};
use sidegrid_scripts::clean;

/// No more of what a server says is shown.
const LONGEST: usize = 200;

/// The command a plugin lists under this name, for this kind of connection.
pub fn listed<'a>(one: &'a One, name: &str) -> Option<&'a Value> {
    let own = any(&one.brought.plugin, name)?;
    let kind = own["connection"].as_str();
    kind.is_none_or(|kind| one.kind["id"] == kind)
        .then_some(own)
}

/// The same for whichever kind it is.
pub fn any<'a>(plugin: &'a Value, name: &str) -> Option<&'a Value> {
    let all = plugin["commands"].as_object()?;
    let own = all.get(name);
    own.or_else(|| {
        let mut all = all.iter();
        all.find(|(pattern, _)| fits(pattern, name))
            .map(|(_, def)| def)
    })
}

/// Whether it was done, when the server says so only in what it answers. Else why not, as far as that may be shown.
fn was_done(done: &Value, bytes: &[u8], one: &One) -> Result<(), NotDone> {
    let answer: Value = serde_json::from_slice(bytes).unwrap_or_default();
    if holds(done, &answer) {
        return Ok(());
    }
    let why = done["why"].as_str().or(done["at"].as_str());
    let why = why.and_then(|place| at(&answer, place)?.as_str());
    // A server can repeat what it was asked with, also in pieces of it.
    let may = !one.door.keys().are_in(&String::from_utf8_lossy(bytes));
    let why = why.filter(|_| may).map(clean);
    let why: String = why
        .unwrap_or_default()
        .trim()
        .chars()
        .take(LONGEST)
        .collect();
    Err(NotDone::Failed(match why.is_empty() {
        true => "Server rejected the request. Check permissions.".into(),
        false => why,
    }))
}

/// Sends a command, and waits for what the server says to it. `whole` is its name as a page has it.
pub async fn send(
    one: &One,
    (name, whole): (&str, &str),
    with: Map<String, Value>,
    confirmed: bool,
) -> Result<(), NotDone> {
    let def = listed(one, name).ok_or(NotDone::Unknown)?;
    check_with(def, whole, &with, confirmed)?;
    let mut from = one.door.fields.clone();
    from.extend(with.into_iter().map(|(key, value)| (key, plain(value))));
    let what = &def["send"];
    let failed = |no: No| NotDone::Failed(no.plain());
    let path = what["path"].as_str().unwrap_or_default();
    let url = one.door.url(path, &from).map_err(failed)?;
    let method = what["method"].as_str().unwrap_or_default();
    let sends = Sends::new(method, what, &from);
    let said = tokio::select! {
        () = one.ends() => return Err(NotDone::Stopped),
        done = one.door.command(url, &sends) => done.map_err(failed)?,
    };
    if let Some(done) = def.get("done") {
        was_done(done, &said, one)?;
    }
    if one.door.sends_key() {
        one.waits.commanded();
        one.hurry.notify_one();
    }
    if let Some(ask) = def["refresh"].as_str() {
        one.do_again(ask);
    }
    Ok(())
}
