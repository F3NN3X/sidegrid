//! Scenes: several actions with one name, done one after another here and not on a page, so the rest is done also when the page is gone.
//! A scene brings no permission of its own: each step is held to what it is held to anywhere. What it changed can go back ([`back`]), and it
//! can begin by itself ([`itself`]).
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
use sidegrid_formats::foreign::{
    ARRANGE_MONITORS, SET_WALLPAPER, is_bound, is_for_audience, not_by_itself,
};
use sidegrid_formats::types::{Scene, SceneStep, SceneStepElse, Scenes as File};
use sidegrid_sources::Found;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use tokio::sync::watch;

mod back;
mod itself;

use itself::Touch;
pub use itself::follow as by_themselves;

/// The commands, and what they are given.
pub use sidegrid_formats::foreign::{BACK_SCENE as BACK, RUN_SCENE as RUN, STOP_SCENE as STOP};
const SCENE: &str = "scene";
const RUN_ACTION: &str = "streamerbot.run";
/// Whoever runs one hears how it went when that takes no longer. A page waits for ten seconds.
const ANSWERS: Duration = Duration::from_secs(8);
/// From one look at what was changed since to the next.
const BETWEEN: Duration = Duration::from_millis(100);
/// That it is done is shown for so long.
const SHOWN: Duration = Duration::from_secs(5);

/// How one came to its end, and what is said of that.
#[derive(Clone, PartialEq)]
enum End {
    /// What is said of it.
    Done(&'static str),
    /// To the end, but some steps failed. It is said until the next time.
    Partly(String),
    Failed(String),
    /// Somebody wanted it to end.
    Stopped(String),
}

/// What is done with a scene.
#[derive(Clone, Copy, PartialEq)]
enum Job {
    Run,
    Back,
}

/// One that runs now, or goes back.
struct Run {
    job: Job,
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
    /// The version of the file they are from. None: there is no file.
    version: Option<String>,
    /// Those that run, by their ids. One stays here until it has ended, also when it isn't in the file any more: it can come back there.
    running: HashMap<String, Run>,
    /// How each went the last time, and as the how manieth. One that isn't here is ready.
    ended: HashMap<String, (u64, End)>,
    number: u64,
    /// What each changed that can go back, by their ids.
    kept: HashMap<String, back::Kept>,
}

#[derive(Default)]
pub struct Scenes {
    inside: Mutex<Inside>,
    /// Held while what goes back is written, so that the newest is written last.
    writes: Mutex<()>,
    /// Those that begin by themselves. The first can be taken while it is held, and never the other way round.
    itself: Mutex<itself::Itself>,
    /// They are others, or somebody did something with one.
    news: watch::Sender<()>,
}

impl Scenes {
    fn lock(&self) -> MutexGuard<'_, Inside> {
        self.inside.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn itself(&self) -> MutexGuard<'_, itself::Itself> {
        self.itself.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Somebody ran it, or had it stop or go back.
    fn touched(&self, id: &str, how: Touch) {
        self.itself().touched(id, how);
        self.news.send_replace(());
    }

    fn open(&self) -> itself::Open {
        let own = self.lock();
        itself::Open {
            runs: own.running.keys().cloned().collect(),
            can: back::those(&own.kept),
        }
    }

    /// Whether something that this one changed by itself still waits to go back.
    fn waits(&self, id: &str) -> bool {
        self.lock().kept.get(id).is_some_and(back::waits)
    }

    /// Those there are.
    fn ids(&self) -> Vec<String> {
        let own = self.lock();
        own.all.iter().map(|scene| scene.id.to_string()).collect()
    }

    fn scene(&self, id: &str) -> Option<Scene> {
        let own = self.lock();
        own.all.iter().find(|scene| *scene.id == *id).cloned()
    }

    /// Reads what was kept to go back from before this start. To be done once, before they are looked at.
    pub fn remember(&self, store: &Store) {
        self.lock().kept = back::read(store);
        self.itself().remember(store);
    }

    /// Reads them again, has the values say which there are, and ends those that aren't there any more. Whether they can be read: if not,
    /// all is as it was. It waits for the disk.
    pub fn look(&self, store: &Store, values: &Values) -> bool {
        let doc = Doc::new(Kind::Scenes, None).expect("there is one");
        let (all, version) = match store.read(&doc) {
            Ok(read) => (
                serde_json::from_slice::<File>(&read.json).map(|file| file.scenes),
                read.version,
            ),
            Err(Refused::Missing) => (Ok(Vec::new()), None),
            Err(_) => return false,
        };
        let Ok(all) = all else {
            return false;
        };
        let mut own = self.lock();
        let is_there = |id: &String| all.iter().any(|scene| *scene.id == **id);
        own.ended.retain(|id, _| is_there(id));
        back::only(&mut own.kept, is_there);
        for (_, run) in own.running.iter().filter(|(id, _)| !is_there(id)) {
            run.ends.send_replace(Some("The scene was deleted."));
        }
        own.all.clone_from(&all);
        own.version = version;
        values.scenes(own.rows());
        drop(own);
        self.itself().set(&all);
        self.news.send_replace(());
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

    /// Changes what can go back, by the scenes, and has it written.
    async fn change<T>(
        shared: &Arc<Shared>,
        change: impl FnOnce(&mut HashMap<String, back::Kept>) -> T,
    ) -> T {
        let done = {
            let mut own = shared.scenes.lock();
            let own = &mut *own;
            let done = change(&mut own.kept);
            let is_there = |id: &String| own.all.iter().any(|scene| *scene.id == **id);
            back::only(&mut own.kept, is_there);
            own.kept.retain(|_, kept| !kept.is_empty());
            shared.values.scenes(own.rows());
            done
        };
        let again = Arc::clone(shared);
        let write = move || {
            let alone = again.scenes.writes.lock();
            let _alone = alone.unwrap_or_else(PoisonError::into_inner);
            let kept = again.scenes.lock().kept.clone();
            back::write(&again.store, &kept);
        };
        let _ = tokio::task::spawn_blocking(write).await;
        done
    }

    /// This one of a scene as it is now, if it is still the scene's to put back.
    fn still(&self, id: &str, one: &back::One) -> Option<back::One> {
        back::still(&self.lock().kept, id, one)
    }

    /// Follows what somebody changes that a scene left, as long as Sidegrid runs: it is theirs from then on.
    pub async fn follow(shared: Arc<Shared>) {
        let mut news = shared.values.slow.subscribe();
        loop {
            tokio::select! {
                news = news.changed() => if news.is_err() { return },
                () = shared.stop.wait() => return,
            }
            let is_new = back::look(&mut shared.scenes.lock().kept, &shared.values);
            if is_new {
                Self::change(&shared, |_| ()).await;
            }
            // Many come at once, and nobody is this fast.
            tokio::time::sleep(BETWEEN).await;
        }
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
        let can = back::those(&self.kept);
        let one = |scene: &Scene| {
            let last = self.ended.get(scene.id.as_str()).map(|(_, end)| end);
            let running = self.running(&scene.id);
            let is_back = running.is_none() && can.contains(scene.id.as_str());
            let (state, text) = match (running, last) {
                (Some(run), _) => ("running", Some(run.text.as_str())),
                (None, None) => ("ready", None),
                (None, Some(End::Done(text))) => ("done", Some(*text)),
                (None, Some(End::Partly(text))) => ("partly", Some(text.as_str())),
                (None, Some(End::Failed(text))) => ("failed", Some(text.as_str())),
                (None, Some(End::Stopped(text))) => ("ready", Some(text.as_str())),
            };
            json!({ "id": scene.id, "name": scene.title, "icon": scene.icon, "state": state, "text": text, "back": is_back })
        };
        self.all.iter().map(one).collect()
    }
}

fn missing() -> Wrong {
    let say = "Scene missing. Choose another scene for this button.";
    Wrong::new(StatusCode::NOT_FOUND, "missing", say)
}

/// What a command is given when that is one thing.
fn one_of(key: &str, value: Value) -> Map<String, Value> {
    std::iter::once((key.to_string(), value)).collect()
}

/// Who runs a scene, on which display, and whether they confirmed it.
struct By {
    caller: Caller,
    on: Option<String>,
    confirmed: bool,
    /// Nobody: it does so by itself.
    itself: bool,
}

/// Runs a scene, and waits a while for how it went. One that takes longer goes on, and its value says the rest. `seen`: the version whose
/// steps were confirmed, and no other is run.
pub(super) async fn run(
    shared: &Arc<Shared>,
    (caller, on): (&Caller, Option<&str>),
    with: &Map<String, Value>,
    confirmed: bool,
    seen: Option<&str>,
) -> Result<(), Wrong> {
    check(RUN, with, confirmed)?;
    let scene = found(shared, with, seen).await?;
    if let Some(how) = asks(shared, &scene).filter(|_| !confirmed) {
        return Err(how);
    }
    let by = By {
        caller: caller.clone(),
        on: on.map(str::to_string),
        confirmed,
        itself: false,
    };
    hear(shared, by, scene, Job::Run).await
}

/// Has what a scene changed go back, and waits a while for how it went.
pub(super) async fn back(
    shared: &Arc<Shared>,
    (caller, on): (&Caller, Option<&str>),
    with: &Map<String, Value>,
) -> Result<(), Wrong> {
    check(BACK, with, false)?;
    let scene = found(shared, with, None).await?;
    let by = By {
        caller: caller.clone(),
        on: on.map(str::to_string),
        confirmed: true,
        itself: false,
    };
    hear(shared, by, scene, Job::Back).await
}

/// The scene that is meant, as it is in the file now. `seen`: only when that has this version.
async fn found(
    shared: &Arc<Shared>,
    with: &Map<String, Value>,
    seen: Option<&str>,
) -> Result<Scene, Wrong> {
    let id = with.get(SCENE).and_then(Value::as_str).unwrap_or_default();
    let again = Arc::clone(shared);
    let look = move || again.scenes.look(&again.store, &again.values);
    let is_read = tokio::task::spawn_blocking(look).await;
    if !is_read.map_err(|_| Wrong::failed())? {
        let say = "Can't read the scenes. Open Rules in Studio.";
        return Err(Wrong::new(StatusCode::CONFLICT, "unreadable", say));
    }
    let own = shared.scenes.lock();
    if seen.is_some() && seen != own.version.as_deref() {
        let say = "The scenes were changed. Check the steps and run it again.";
        return Err(Wrong::new(StatusCode::CONFLICT, "changed", say));
    }
    let found = own.all.iter().find(|scene| *scene.id == *id);
    found.cloned().ok_or_else(missing)
}

async fn hear(shared: &Arc<Shared>, by: By, scene: Scene, job: Job) -> Result<(), Wrong> {
    let (title, caller) = (scene.title.to_string(), by.caller.clone());
    let id = scene.id.to_string();
    let how = match job {
        Job::Run => Touch::Run,
        Job::Back => Touch::Back,
    };
    let mut hears = begin(shared, by, scene, job)?;
    shared.scenes.touched(&id, how);
    let went = tokio::time::timeout(ANSWERS, end_of(&mut hears)).await;
    match went {
        Ok(Some(End::Failed(say) | End::Stopped(say))) => Err(NotDone::Failed(say).into()),
        Ok(Some(End::Partly(say))) if job == Job::Back => {
            // The button can be one that shows nothing of the scene.
            if let Caller::Display { id, .. } = &caller {
                let say = format!("{title}: {say}");
                shared.values.connections.failed(id, &say);
            }
            Ok(())
        }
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
    let is_running = {
        let own = shared.scenes.lock();
        let run = own.running(id);
        run.map(|run| run.ends.send_replace(Some("Stopped.")))
            .is_some()
    };
    if is_running {
        shared.scenes.touched(id, Touch::Stop);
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
    job: Job,
) -> Result<watch::Receiver<Option<End>>, Wrong> {
    let mut own = shared.scenes.lock();
    if let Some(run) = own.running(&scene.id) {
        if run.job == job && run.on == by.on && run.ends.borrow().is_none() {
            return Ok(run.hears.clone());
        }
        let say = match (run.job, job) {
            (Job::Run, Job::Back) => "This scene is still running. Stop it first.",
            (Job::Back, Job::Run) => "This scene is still going back. Try again in a moment.",
            _ => "This scene is already running.",
        };
        return Err(Wrong::new(StatusCode::CONFLICT, "running", say));
    }
    if !own.all.iter().any(|one| one.id == scene.id) {
        return Err(missing());
    }
    if job == Job::Back && !back::is_any(&own.kept, &scene.id, &by) {
        let say = "There is nothing to go back to here.";
        return Err(Wrong::new(StatusCode::CONFLICT, "nothing", say));
    }
    let (says, hears) = watch::channel(None);
    let (ends, mut ending) = watch::channel(None);
    let run = Run {
        job,
        text: String::new(),
        on: by.on.clone(),
        ends,
        hears: hears.clone(),
    };
    own.running.insert(scene.id.to_string(), run);
    drop(own);
    let shared = Arc::clone(shared);
    tokio::spawn(async move {
        let end = match job {
            Job::Back => goes_back(&shared, &by, &scene.id).await,
            Job::Run => steps(&shared, &by, &scene, &mut ending).await,
        };
        let passes = matches!(end, End::Done(_) | End::Stopped(_));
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

/// Puts back what it changed. What can't be now stays for the next time.
async fn goes_back(shared: &Arc<Shared>, by: &By, id: &str) -> End {
    let text = "Going back…".to_string();
    shared.scenes.is_at(&shared.values, id, text);
    let (went, with, left) = back::go(shared, by, id).await;
    match (went, with, left.join(", ")) {
        (_, 0, left) if left.is_empty() => End::Done("Back."),
        (0, _, left) if left.is_empty() => {
            End::Done("It goes back with the scene that ran after it.")
        }
        (_, _, left) if left.is_empty() => {
            End::Done("Back. The rest goes back with the scene that ran after it.")
        }
        (0, 0, left) => End::Failed(format!("Not put back: {left}.")),
        (_, _, left) => End::Partly(format!("Back, but not: {left}.")),
    }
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
        if let Err(wrong) = one(shared, by, &scene.id, &json!(step.do_)).await {
            let say = format!("{at}: {}", wrong.into_say());
            if step.else_ != Some(SceneStepElse::GoOn) {
                return End::Failed(say);
            }
            failed.push(say);
        }
    }
    if failed.is_empty() {
        return End::Done("Done.");
    }
    let many = failed.len();
    End::Partly(format!(
        "Done, but {many} of {of} failed. {}",
        failed.join(" ")
    ))
}

/// Does one step, and keeps what it changes for when the scene goes back.
async fn one(shared: &Arc<Shared>, by: &By, id: &str, action: &Value) -> Result<(), Wrong> {
    let turns = action["do"].as_str().is_none_or(back::turns);
    let on = by.on.as_deref().filter(|_| turns);
    let before = on.and_then(|on| back::shown(shared, on));
    let went = does(shared, by, id, action).await;
    if let Some((on, before)) = on.zip(before)
        && let Some(left) = back::shown(shared, on)
        && (went.is_ok() || left != before)
    {
        let turned = back::One::turned(on, before, left);
        Scenes::change(shared, |all| back::take(all, id, turned)).await;
    }
    went
}

/// Sends a command that goes back. What it changes is kept first: Sidegrid can end in the middle of it.
async fn sends(
    shared: &Arc<Shared>,
    (by, id): (&By, &str),
    (command, with): (&str, Map<String, Value>),
    mut one: back::One,
) -> Result<(), Wrong> {
    one.itself = by.itself;
    if by.itself && one.is_silent_channel() {
        let say = "This is silent now and can be a microphone, so only a person turns it up.";
        return Err(Wrong::new(StatusCode::FORBIDDEN, "itself", say));
    }
    let first = one.clone();
    let were = Scenes::change(shared, |all| back::take(all, id, first)).await;
    let went = back::ask_of(&shared.values, id, command, with, by.confirmed).await;
    match went {
        Ok(found) => {
            if one.told(&found["was"]) {
                Scenes::change(shared, |all| {
                    back::give(all, id, &one, were);
                    back::take(all, id, one);
                })
                .await;
            }
            Ok(())
        }
        Err(wrong) => {
            if !one.has_changed(&shared.values) {
                Scenes::change(shared, |all| back::give(all, id, &one, were)).await;
            }
            Err(wrong)
        }
    }
}

/// Sets the wallpaper, or leaves it as it was.
async fn paper(shared: &Arc<Shared>, (by, id): (&By, &str), picture: String) -> Result<(), Wrong> {
    let _turn = shared.wallpaper.turn.lock().await;
    let no = |say: String| Wrong::from(NotDone::Failed(say));
    let kept = back::files(shared.scenes.lock().kept.values());
    let wallpaper = Arc::clone(&shared.wallpaper);
    let look = move || wallpaper.look(&picture, &kept);
    let record = tokio::task::spawn_blocking(look).await;
    let record = record.map_err(|_| Wrong::failed())?.map_err(no)?;
    let mut one = back::One::wallpaper(&record);
    one.itself = by.itself;
    let first = one.clone();
    let were = Scenes::change(shared, |all| back::take(all, id, first)).await;
    let wallpaper = Arc::clone(&shared.wallpaper);
    let done = tokio::task::spawn_blocking(move || wallpaper.put(&record)).await;
    let Err(why) = done.map_err(|_| Wrong::failed())? else {
        return Ok(());
    };
    // As long as some of it is there, what was before is all that brings it back.
    if why.is_back {
        Scenes::change(shared, |all| back::give(all, id, &one, were)).await;
    }
    Err(no(why.say))
}

/// Has the monitors as the user remembered them, when somebody says that they are to stay. As long as nobody has, they go back by themselves,
/// so it is only kept after that.
async fn arrange(shared: &Arc<Shared>, id: &str, arrangement: &str) -> Result<(), Wrong> {
    let own = super::arrange::one(shared, arrangement).await?;
    let went = shared.arranging.arrange(own.monitors, shared.stop.wait());
    let change = went.await.map_err(|no| NotDone::Failed(no.say))?;
    let one = back::One::monitors(&change);
    Scenes::change(shared, |all| back::take(all, id, one)).await;
    Ok(())
}

/// The same for the lights, whose source remembers itself how they were.
async fn lights(
    shared: &Arc<Shared>,
    (by, id): (&By, &str),
    (command, with): (&str, Map<String, Value>),
) -> Result<(), Wrong> {
    let found = Found::default();
    let went = back::tells(
        &shared.values,
        (id, by.itself),
        (command, with),
        by.confirmed,
        &found,
    );
    let went = went.await;
    Scenes::change(shared, |all| back::heard(all, id, &went, found.get())).await;
    went
}

async fn does(shared: &Arc<Shared>, by: &By, id: &str, action: &Value) -> Result<(), Wrong> {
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
    if by.itself && not_by_itself(&json!({ "do": command, "with": with })).is_some() {
        let say = "A scene that begins by itself can't do this. Run it from a button.";
        return Err(Wrong::new(StatusCode::FORBIDDEN, "itself", say));
    }
    if command.starts_with("screen.") && command != "screen.mute" {
        display()?;
    }
    display::is_allowed(shared, &by.caller, command)?;
    if command == SET_WALLPAPER {
        let picture = with.get("picture").and_then(Value::as_str);
        return paper(shared, (by, id), picture.unwrap_or_default().to_string()).await;
    }
    if command == ARRANGE_MONITORS {
        let arrangement = with.get("arrangement").and_then(Value::as_str);
        return arrange(shared, id, arrangement.unwrap_or_default()).await;
    }
    let done = match back::One::sent(&shared.values, command, &with) {
        Some(one) => sends(shared, (by, id), (command, with), one).await,
        None if back::is_of_lights(command) => lights(shared, (by, id), (command, with)).await,
        None => display::send(shared, (&by.caller, on), command, with, by.confirmed).await,
    };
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
        if command == SET_WALLPAPER {
            return no("A value can't choose the wallpaper. Choose it in the scene.");
        }
        if command == ARRANGE_MONITORS {
            return no("A value can't choose how the monitors are. Choose it in the scene.");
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
