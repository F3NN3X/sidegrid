//! Scenes: several actions with one name, done one after another here and not on a page, so the rest is done also when the page is gone.
//! A scene brings no permission of its own: each step is held to what it is held to anywhere.
use super::Shared;
use super::answer::Wrong;
use super::display;
use crate::displays::Caller;
use crate::logic::Act;
use crate::store::{Doc, Kind, Store};
use crate::values::Values;
use crate::values::commands::{NotDone, check, declared};
use crate::values::known::Known;
use axum::http::StatusCode;
use serde_json::{Map, Value, json};
use sidegrid_formats::types::{Scene, SceneStep, SceneStepElse, Scenes as File};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use tokio::sync::watch;

/// The command, and what it is given.
pub use sidegrid_formats::foreign::RUN_SCENE as RUN;
const SCENE: &str = "scene";
/// Whoever runs one hears how it went when that takes no longer. A page waits for ten seconds.
const ANSWERS: Duration = Duration::from_secs(8);
/// That it is done is shown for so long.
const SHOWN: Duration = Duration::from_secs(5);

type Went = Option<Result<(), String>>;

enum Stand {
    Running(String, watch::Receiver<Went>),
    Done(String),
    Failed(String),
}

#[derive(Default)]
struct Inside {
    /// Those there are, as they were last read.
    all: Vec<Scene>,
    /// By their ids. One that isn't here is ready.
    stands: HashMap<String, Stand>,
}

#[derive(Default)]
pub struct Scenes(Mutex<Inside>);

impl Scenes {
    fn lock(&self) -> MutexGuard<'_, Inside> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Reads them again, and has the values say which there are. It waits for the disk.
    pub fn look(&self, store: &Store, values: &Values) {
        let doc = Doc::new(Kind::Scenes, None).expect("there is one");
        let read = store.read(&doc).ok();
        // One that can't be read now is as it was.
        let Some(file) = read.and_then(|read| serde_json::from_slice::<File>(&read.json).ok())
        else {
            return;
        };
        let mut own = self.lock();
        own.stands
            .retain(|id, _| file.scenes.iter().any(|scene| *scene.id == *id));
        own.all = file.scenes;
        values.scenes(own.rows());
    }

    fn stands(&self, values: &Values, id: &str, stand: Stand) {
        let mut own = self.lock();
        own.stands.insert(id.to_string(), stand);
        values.scenes(own.rows());
    }

    /// That it is done was shown long enough.
    fn was_done(&self, values: &Values, id: &str) {
        let mut own = self.lock();
        if matches!(own.stands.get(id), Some(Stand::Done(_))) {
            own.stands.remove(id);
            values.scenes(own.rows());
        }
    }
}

impl Inside {
    fn rows(&self) -> Vec<Value> {
        let one = |scene: &Scene| {
            let (state, text) = match self.stands.get(scene.id.as_str()) {
                None => ("ready", None),
                Some(Stand::Running(text, _)) => ("running", Some(text)),
                Some(Stand::Done(text)) => ("done", Some(text)),
                Some(Stand::Failed(text)) => ("failed", Some(text)),
            };
            json!({ "id": scene.id, "name": scene.title, "icon": scene.icon, "state": state, "text": text })
        };
        self.all.iter().map(one).collect()
    }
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
    let _ = tokio::task::spawn_blocking(look).await;
    let found = shared
        .scenes
        .lock()
        .all
        .iter()
        .find(|s| *s.id == *id)
        .cloned();
    let scene = found.ok_or_else(|| {
        let say = "Scene missing. Choose another scene for this button.";
        Wrong::new(StatusCode::NOT_FOUND, "missing", say)
    })?;
    if let Some(how) = asks(shared, &scene).filter(|_| !confirmed) {
        return Err(NotDone::Confirm(how).into());
    }
    let mut hears = begin(shared, caller.clone(), on.map(str::to_string), scene);
    let went = tokio::time::timeout(ANSWERS, hears.wait_for(Option::is_some)).await;
    match went {
        Ok(Ok(went)) => match &*went {
            Some(Err(say)) => Err(NotDone::Failed(say.clone()).into()),
            _ => Ok(()),
        },
        Ok(Err(_)) => Err(Wrong::failed()),
        Err(_) => Ok(()),
    }
}

/// How the whole scene has to be confirmed, because a step of it has to be.
fn asks(shared: &Shared, scene: &Scene) -> Option<String> {
    let one = |step: &SceneStep| {
        let action = json!(step.do_);
        let command = action["do"].as_str()?;
        if command.starts_with("pkg.") {
            return shared.plugins.confirms(command);
        }
        let (_, def) = declared(command)?;
        def["confirm"].as_str().map(str::to_string)
    };
    let all: Vec<_> = scene.steps.iter().filter_map(one).collect();
    let held = all.iter().find(|how| *how != "twice");
    held.or(all.first()).cloned()
}

/// Begins it, unless it runs: then it is the same press, and whoever pressed hears of the one that runs.
fn begin(
    shared: &Arc<Shared>,
    caller: Caller,
    on: Option<String>,
    scene: Scene,
) -> watch::Receiver<Went> {
    let mut own = shared.scenes.lock();
    if let Some(Stand::Running(_, hears)) = own.stands.get(scene.id.as_str())
        && hears.has_changed().is_ok()
    {
        return hears.clone();
    }
    let (says, hears) = watch::channel(None);
    let stand = Stand::Running(String::new(), hears.clone());
    own.stands.insert(scene.id.to_string(), stand);
    drop(own);
    let (shared, heard) = (Arc::clone(shared), hears.clone());
    tokio::spawn(async move {
        let went = steps(&shared, (&caller, on.as_deref()), &scene, &heard).await;
        let (stand, told) = match went {
            Ok(text) => (Stand::Done(text), Ok(())),
            Err(say) => (Stand::Failed(say.clone()), Err(say)),
        };
        shared.scenes.stands(&shared.values, &scene.id, stand);
        let is_done = told.is_ok();
        says.send_replace(Some(told));
        if is_done {
            tokio::time::sleep(SHOWN).await;
            shared.scenes.was_done(&shared.values, &scene.id);
        }
    });
    hears
}

/// Does all of it. What comes back is said of it when it is done, or why it stopped.
async fn steps(
    shared: &Arc<Shared>,
    by: (&Caller, Option<&str>),
    scene: &Scene,
    hears: &watch::Receiver<Went>,
) -> Result<String, String> {
    let of = scene.steps.len();
    let mut failed = Vec::new();
    for (i, step) in scene.steps.iter().enumerate() {
        let stand = Stand::Running(format!("Step {} of {of}", i + 1), hears.clone());
        shared.scenes.stands(&shared.values, &scene.id, stand);
        if let Some(wait) = step.wait.filter(|wait| *wait > 0.0) {
            tokio::time::sleep(Duration::from_secs_f64(wait)).await;
        }
        if let Err(wrong) = one(shared, by, &json!(step.do_)).await {
            let say = format!("Step {} of {of}: {}", i + 1, wrong.into_say());
            if step.else_ != Some(SceneStepElse::GoOn) {
                return Err(say);
            }
            failed.push(say);
        }
    }
    failed.insert(0, "Done.".into());
    Ok(failed.join(" "))
}

async fn one(
    shared: &Arc<Shared>,
    (caller, on): (&Caller, Option<&str>),
    action: &Value,
) -> Result<(), Wrong> {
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
        return Ok(shared.logic.act(Some(display()?), act).await?);
    }
    let command = action["do"].as_str().unwrap_or_default();
    let with = given(&shared.values, action["with"].as_object())?;
    if command.starts_with("screen.") && command != "screen.mute" {
        display()?;
    }
    display::is_allowed(shared, caller, command)?;
    // Whoever ran it confirmed all of it.
    display::send(shared, (caller, on), command, with, true).await
}

/// What a command is given, with the values that are named there as they are now.
fn given(values: &Values, with: Option<&Map<String, Value>>) -> Result<Map<String, Value>, Wrong> {
    let one = |(key, value): (&String, &Value)| {
        let name = value.as_str().and_then(|text| text.strip_prefix('{'));
        let Some(name) = name.and_then(|text| text.strip_suffix('}')) else {
            return Ok((key.clone(), value.clone()));
        };
        let known = Known::once(vec![name.to_string()], values);
        let now = known.get(name).filter(|value| !value.is_null()).cloned();
        let say = format!("{name} has no value now.");
        let now = now.ok_or_else(|| Wrong::new(StatusCode::CONFLICT, "value", say))?;
        Ok((key.clone(), now))
    };
    with.into_iter().flatten().map(one).collect()
}
