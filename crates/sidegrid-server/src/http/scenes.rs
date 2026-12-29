//! Scenes: several actions with one name, done one after another here and not on a page, so the rest is done also when the page is gone.
//! A scene brings no permission of its own: each step is held to what it is held to anywhere.
use super::Shared;
use super::answer::Wrong;
use super::display;
use crate::displays::Caller;
use crate::logic::{Act, No};
use crate::programs::{START, START_GAME};
use crate::store::{Doc, Kind, Refused, Store};
use crate::values::Values;
use crate::values::commands::{NotDone, check, declared};
use crate::values::known::Known;
use axum::http::StatusCode;
use serde_json::{Map, Value, json};
use sidegrid_formats::foreign::{is_bound, is_for_audience};
use sidegrid_formats::types::{Scene, SceneStep, SceneStepElse, Scenes as File};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use tokio::sync::watch;

/// The commands, and what they are given.
pub use sidegrid_formats::foreign::{RUN_SCENE as RUN, STOP_SCENE as STOP};
const SCENE: &str = "scene";
const RUN_ACTION: &str = "streamerbot.run";
/// Whoever runs one hears how it went when that takes no longer. A page waits for ten seconds.
const ANSWERS: Duration = Duration::from_secs(8);
/// That it is done is shown for so long.
const SHOWN: Duration = Duration::from_secs(5);

/// How one came to its end, and what is said of that.
#[derive(Clone, PartialEq)]
enum End {
    Done,
    /// To the end, but some steps failed. It is said until the next time.
    Partly(String),
    Failed(String),
    /// Somebody wanted it to end.
    Stopped(String),
}

/// One that runs now.
struct Run {
    /// The step it is at.
    text: String,
    /// The display it is for.
    on: Option<String>,
    /// Why it is to end before the next step.
    ends: watch::Sender<Option<&'static str>>,
    hears: watch::Receiver<Option<End>>,
}

#[derive(Default)]
struct Inside {
    /// Those there are, as they were last read.
    all: Vec<Scene>,
    /// Those that run, by their ids. One stays here until it has ended, also when it isn't in the file any more: it can come back there.
    running: HashMap<String, Run>,
    /// How each went the last time, and as the how manieth. One that isn't here is ready.
    ended: HashMap<String, (u64, End)>,
    number: u64,
}

#[derive(Default)]
pub struct Scenes(Mutex<Inside>);

impl Scenes {
    fn lock(&self) -> MutexGuard<'_, Inside> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Reads them again, has the values say which there are, and ends those that aren't there any more. Whether they can be read: if not,
    /// all is as it was. It waits for the disk.
    pub fn look(&self, store: &Store, values: &Values) -> bool {
        let doc = Doc::new(Kind::Scenes, None).expect("there is one");
        let all = match store.read(&doc) {
            Ok(read) => serde_json::from_slice::<File>(&read.json).map(|file| file.scenes),
            Err(Refused::Missing) => Ok(Vec::new()),
            Err(_) => return false,
        };
        let Ok(all) = all else {
            return false;
        };
        let mut own = self.lock();
        let is_there = |id: &String| all.iter().any(|scene| *scene.id == **id);
        own.ended.retain(|id, _| is_there(id));
        for (_, run) in own.running.iter().filter(|(id, _)| !is_there(id)) {
            run.ends.send_replace(Some("The scene was deleted."));
        }
        own.all = all;
        values.scenes(own.rows());
        true
    }

    /// It is at this step.
    fn is_at(&self, values: &Values, id: &str, text: String) {
        let mut own = self.lock();
        if let Some(run) = own.running.get_mut(id) {
            run.text = text;
        }
        values.scenes(own.rows());
    }

    /// It has ended like this. Gives the number of that.
    fn has_ended(&self, values: &Values, id: &str, end: End) -> u64 {
        let mut own = self.lock();
        own.running.remove(id);
        own.number += 1;
        let number = own.number;
        if own.all.iter().any(|scene| *scene.id == *id) {
            own.ended.insert(id.to_string(), (number, end));
        }
        values.scenes(own.rows());
        number
    }

    /// That was shown long enough, when nothing came after it.
    fn was_shown(&self, values: &Values, id: &str, number: u64) {
        let mut own = self.lock();
        if own.ended.get(id).is_some_and(|(last, _)| *last == number) {
            own.ended.remove(id);
            values.scenes(own.rows());
        }
    }
}

impl Inside {
    fn running(&self, id: &str) -> Option<&Run> {
        let run = self.running.get(id);
        run.filter(|run| run.hears.has_changed().is_ok())
    }

    fn rows(&self) -> Vec<Value> {
        let one = |scene: &Scene| {
            let last = self.ended.get(scene.id.as_str()).map(|(_, end)| end);
            let (state, text) = match (self.running(&scene.id), last) {
                (Some(run), _) => ("running", Some(run.text.as_str())),
                (None, None) => ("ready", None),
                (None, Some(End::Done)) => ("done", Some("Done.")),
                (None, Some(End::Partly(text))) => ("partly", Some(text.as_str())),
                (None, Some(End::Failed(text))) => ("failed", Some(text.as_str())),
                (None, Some(End::Stopped(text))) => ("ready", Some(text.as_str())),
            };
            json!({ "id": scene.id, "name": scene.title, "icon": scene.icon, "state": state, "text": text })
        };
        self.all.iter().map(one).collect()
    }
}

fn missing() -> Wrong {
    let say = "Scene missing. Choose another scene for this button.";
    Wrong::new(StatusCode::NOT_FOUND, "missing", say)
}

/// Who runs a scene, on which display, and whether they confirmed it.
struct By {
    caller: Caller,
    on: Option<String>,
    confirmed: bool,
}

/// Runs a scene, and waits a while for how it went. One that takes longer goes on, and its value says the rest.
pub(super) async fn run(
    shared: &Arc<Shared>,
    (caller, on): (&Caller, Option<&str>),
    with: &Map<String, Value>,
    confirmed: bool,
) -> Result<(), Wrong> {
    check(RUN, with, confirmed)?;
    let id = with.get(SCENE).and_then(Value::as_str).unwrap_or_default();
    let again = Arc::clone(shared);
    let look = move || again.scenes.look(&again.store, &again.values);
    let is_read = tokio::task::spawn_blocking(look).await;
    if !is_read.map_err(|_| Wrong::failed())? {
        let say = "Can't read the scenes. Open Rules in Studio.";
        return Err(Wrong::new(StatusCode::CONFLICT, "unreadable", say));
    }
    let scene = {
        let own = shared.scenes.lock();
        let found = own.all.iter().find(|scene| *scene.id == *id);
        found.cloned().ok_or_else(missing)?
    };
    if let Some(how) = asks(shared, &scene).filter(|_| !confirmed) {
        return Err(how);
    }
    let title = scene.title.to_string();
    let by = By {
        caller: caller.clone(),
        on: on.map(str::to_string),
        confirmed,
    };
    let mut hears = begin(shared, by, scene)?;
    let went = tokio::time::timeout(ANSWERS, end_of(&mut hears)).await;
    match went {
        Ok(Some(End::Failed(say) | End::Stopped(say))) => Err(NotDone::Failed(say).into()),
        Ok(Some(_)) => Ok(()),
        Ok(None) => Err(Wrong::failed()),
        Err(_) => {
            if let Caller::Display { id, .. } = caller {
                tokio::spawn(tell(Arc::clone(shared), id.clone(), title, hears));
            }
            Ok(())
        }
    }
}

/// Waits for how one goes. None: nobody can say.
async fn end_of(hears: &mut watch::Receiver<Option<End>>) -> Option<End> {
    let end = hears.wait_for(Option::is_some).await;
    end.ok().and_then(|end| end.clone())
}

/// Has a display that waits no longer say that it failed after all.
async fn tell(
    shared: Arc<Shared>,
    display: String,
    title: String,
    mut hears: watch::Receiver<Option<End>>,
) {
    if let Some(End::Failed(say) | End::Partly(say)) = end_of(&mut hears).await {
        let say = format!("{title}: {say}");
        shared.values.connections.failed(&display, &say);
    }
}

/// Has one end that runs, before its next step. One that doesn't run has nothing to end.
pub(super) fn stop(shared: &Shared, with: &Map<String, Value>) -> Result<(), Wrong> {
    check(STOP, with, false)?;
    let id = with.get(SCENE).and_then(Value::as_str).unwrap_or_default();
    if let Some(run) = shared.scenes.lock().running(id) {
        run.ends.send_replace(Some("Stopped."));
    }
    Ok(())
}

/// How a command is declared, by Sidegrid or by a package.
fn declared_as(shared: &Shared, command: &str) -> Option<Value> {
    if command.starts_with("pkg.") {
        return shared.plugins.declared(command);
    }
    declared(command).map(|(_, def)| def.clone())
}

/// How the whole scene has to be confirmed, because a step of it has to be. It names all of those: who touches it doesn't see what is in it.
fn asks(shared: &Shared, scene: &Scene) -> Option<Wrong> {
    let one = |step: &SceneStep| {
        let action = json!(step.do_);
        let def = declared_as(shared, action["do"].as_str()?)?;
        let is_held = def["confirm"].as_str()? != "twice";
        Some((is_held, asked_of(&def, &action["with"])))
    };
    let all: Vec<_> = scene.steps.iter().filter_map(one).collect();
    let is_held = all.iter().any(|(is_held, _)| *is_held);
    let mut said: Vec<_> = all.into_iter().map(|(_, ask)| ask).collect();
    if said.is_empty() {
        return None;
    }
    let code = if is_held { "hold" } else { "twice" };
    if is_held {
        said.insert(0, "Press and hold to confirm.".into());
    }
    let status = StatusCode::PRECONDITION_REQUIRED;
    Some(Wrong::new(status, code, said.join("\n")))
}

/// What is asked before a command is sent with this, as `askedOf` in run.ts.
fn asked_of(def: &Value, with: &Value) -> String {
    let word = |key: &str| match as_kind(&with[key], Some("text")) {
        Value::String(text) => text.replace(char::is_control, " "),
        _ => String::new(),
    };
    let part = |part: &str| {
        let mut all = String::new();
        for (i, piece) in part.split('{').enumerate() {
            match piece.split_once('}').filter(|_| i > 0) {
                Some((key, rest)) => all.extend([word(key).as_str(), rest]),
                None => all.push_str(piece),
            }
        }
        all
    };
    let title = || format!("{}?", def["title"].as_str().unwrap_or_default());
    // What a value is by then nobody knows yet.
    let is_open = |with: &Value| {
        with.as_str()
            .is_some_and(|text| text.starts_with('{') && text.ends_with('}'))
    };
    let is_open = with
        .as_object()
        .is_some_and(|all| all.values().any(is_open));
    let Some(ask) = def["ask"].as_str().filter(|_| !is_open) else {
        return title();
    };
    let parts = ask.split(" · ").map(part);
    let parts: Vec<_> = parts.filter(|part| !part.trim().is_empty()).collect();
    parts.join(" · ")
}

/// Begins it, unless it runs. For the same display that is the same press, and whoever pressed hears of the one that runs. For another one it
/// isn't: its steps show their pages elsewhere.
fn begin(
    shared: &Arc<Shared>,
    by: By,
    scene: Scene,
) -> Result<watch::Receiver<Option<End>>, Wrong> {
    let mut own = shared.scenes.lock();
    if let Some(run) = own.running(&scene.id) {
        if run.on == by.on && run.ends.borrow().is_none() {
            return Ok(run.hears.clone());
        }
        let say = "This scene is already running.";
        return Err(Wrong::new(StatusCode::CONFLICT, "running", say));
    }
    if !own.all.iter().any(|one| one.id == scene.id) {
        return Err(missing());
    }
    let (says, hears) = watch::channel(None);
    let (ends, mut ending) = watch::channel(None);
    let run = Run {
        text: String::new(),
        on: by.on.clone(),
        ends,
        hears: hears.clone(),
    };
    own.running.insert(scene.id.to_string(), run);
    drop(own);
    let shared = Arc::clone(shared);
    tokio::spawn(async move {
        let end = steps(&shared, &by, &scene, &mut ending).await;
        let passes = matches!(end, End::Done | End::Stopped(_));
        let number = shared
            .scenes
            .has_ended(&shared.values, &scene.id, end.clone());
        says.send_replace(Some(end));
        if passes {
            tokio::time::sleep(SHOWN).await;
            shared.scenes.was_shown(&shared.values, &scene.id, number);
        }
    });
    Ok(hears)
}

/// Does all of it.
async fn steps(
    shared: &Arc<Shared>,
    by: &By,
    scene: &Scene,
    ending: &mut watch::Receiver<Option<&'static str>>,
) -> End {
    let of = scene.steps.len();
    let mut failed = Vec::new();
    for (i, step) in scene.steps.iter().enumerate() {
        let at = format!("Step {} of {of}", i + 1);
        shared.scenes.is_at(&shared.values, &scene.id, at.clone());
        if let Some(wait) = step.wait.filter(|wait| *wait > 0.0) {
            tokio::select! {
                () = tokio::time::sleep(Duration::from_secs_f64(wait)) => {}
                _ = ending.wait_for(Option::is_some) => {}
                () = shared.stop.wait() => {}
            }
        }
        let why = *ending.borrow();
        let why = why.or(shared.stop.begun().then_some("Sidegrid is closing."));
        if let Some(why) = why {
            return End::Stopped(format!("{why} {at} wasn't done."));
        }
        // It is held to whoever ran it, and they can have been sent away since.
        if !shared.displays.still(&by.caller) {
            let say = "The display that ran it is no longer paired.";
            return End::Failed(format!("{at}: {say}"));
        }
        if let Err(wrong) = one(shared, by, &json!(step.do_)).await {
            let say = format!("{at}: {}", wrong.into_say());
            if step.else_ != Some(SceneStepElse::GoOn) {
                return End::Failed(say);
            }
            failed.push(say);
        }
    }
    if failed.is_empty() {
        return End::Done;
    }
    let many = failed.len();
    End::Partly(format!(
        "Done, but {many} of {of} failed. {}",
        failed.join(" ")
    ))
}

async fn one(shared: &Arc<Shared>, by: &By, action: &Value) -> Result<(), Wrong> {
    let on = by.on.as_deref();
    let display = || {
        let say = "Nothing was touched that can show it. Run this scene from a display.";
        on.ok_or_else(|| Wrong::new(StatusCode::CONFLICT, "display", say))
    };
    if let Some(screen) = action["screen"].as_str() {
        return display::turn_to(shared, display()?, screen).await;
    }
    if let Some(page) = action["page"].as_str() {
        let page = page.to_string();
        let act = Act::Page { page, key: true };
        let done = shared.logic.act(Some(display()?), act).await;
        if done == Err(No::Missing) {
            let say = "Page not found on this display's screen.";
            return Err(Wrong::new(StatusCode::NOT_FOUND, "missing", say));
        }
        return Ok(done?);
    }
    let command = action["do"].as_str().unwrap_or_default();
    if is_bound(command) {
        let say = "This can only be done on its own card.";
        return Err(Wrong::new(StatusCode::FORBIDDEN, "card", say));
    }
    let with = given(shared, command, action["with"].as_object())?;
    if command.starts_with("screen.") && command != "screen.mute" {
        display()?;
    }
    display::is_allowed(shared, &by.caller, command)?;
    let done = display::send(shared, (&by.caller, on), command, with, by.confirmed).await;
    done.map_err(|wrong| match wrong.status {
        // It has to be since it was looked at, as after an update of its package.
        StatusCode::PRECONDITION_REQUIRED => {
            let say = "This action has to be confirmed now. Run the scene again.";
            Wrong::new(StatusCode::CONFLICT, "confirm", say)
        }
        _ => wrong,
    })
}

/// What a command is given, with the values that are named there as they are now, each as the command takes it.
fn given(
    shared: &Shared,
    command: &str,
    with: Option<&Map<String, Value>>,
) -> Result<Map<String, Value>, Wrong> {
    let no = |say: &str| Err(Wrong::new(StatusCode::CONFLICT, "value", say));
    let def = declared_as(shared, command).unwrap_or_default();
    let one = |(key, value): (&String, &Value)| {
        let kind = &def["with"][key];
        let kind = kind.get("type").unwrap_or(kind).as_str();
        let name = value.as_str().and_then(|text| text.strip_prefix('{'));
        let Some(name) = name.and_then(|text| text.strip_suffix('}')) else {
            return Ok((key.clone(), as_kind(value, kind)));
        };
        if command == RUN_ACTION {
            return no("A value can't choose which action is run. Choose it in the scene.");
        }
        if is_for_audience(command) {
            return no("A value can't choose what your viewers get. Enter it in the scene.");
        }
        if command == START || command == START_GAME {
            return no("A value can't choose what is started. Choose it in the scene.");
        }
        let known = Known::once(vec![name.to_string()], &shared.values);
        let now = known.get(name);
        let is_one = |now: &&Value| !now.is_null() && !now.is_array() && !now.is_object();
        match now.filter(is_one) {
            Some(now) => Ok((key.clone(), as_kind(now, kind))),
            None => no("Required data unavailable. Check Data sources."),
        }
    };
    with.into_iter().flatten().map(one).collect()
}

/// As `as` in run.ts.
fn as_kind(value: &Value, kind: Option<&str>) -> Value {
    match (kind, value) {
        (Some("text"), Value::Number(number)) => {
            let whole = number
                .as_f64()
                .filter(|n| n.fract() == 0.0 && n.abs() < 1e15);
            whole
                .map_or_else(|| number.to_string(), |n| format!("{n:.0}"))
                .into()
        }
        (Some("text"), Value::Bool(is)) => is.to_string().into(),
        (Some("number"), Value::String(text)) => {
            let number = text.trim().parse::<f64>().ok();
            // A whole one is sent as one: a source can ask for that.
            let sent = |n: f64| match n.fract() == 0.0 && n.abs() < 1e15 {
                true => Value::from(n as i64),
                false => n.into(),
            };
            number.filter(|n| n.is_finite()).map_or(value.clone(), sent)
        }
        (Some("bool"), Value::String(text)) => (text == "true" || text == "on").into(),
        _ => value.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The page reads the same table (run.test.ts).
    #[test]
    fn a_value_comes_to_a_command_as_it_does_from_a_page() {
        let all = include_str!("../../tests/fixtures/as_kind.json");
        let all: Vec<Value> = serde_json::from_str(all).expect("a table");
        for one in all {
            assert_eq!(
                as_kind(&one["value"], one["kind"].as_str()),
                one["comes"],
                "{one}"
            );
        }
    }
}
