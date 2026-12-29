//! What a scene changed, how it was before and what the scene left, so that it can go back. Only what can be read goes back, and only what is
//! still as the scene left it: what somebody changed since is theirs. A package can't say how something was, so nothing of one is here.
use super::{By, one_of};
use crate::http::Shared;
use crate::http::answer::Wrong;
use crate::http::display;
use crate::logic::Act;
use crate::store::Store;
use crate::values::Values;
use crate::values::commands::check;
use crate::values::known::Known;
use crate::wallpaper::Wallpaper;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use sidegrid_formats::foreign::SET_WALLPAPER;
use sidegrid_sources::openrgb::{RETURN, SCENE};
use sidegrid_sources::wallpaper::Behind;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

const FILE: &str = "back.json";
/// A source says a moment after a command what came of it. It is waited for no longer than this.
const SETTLES: Duration = Duration::from_secs(2);
const LOOKS: Duration = Duration::from_millis(50);
/// Two volumes are the same when they are no further apart: a program can round its own way.
const NEAR: f64 = 1.0;

const LIGHTS: &str = "openrgb.";
/// The commands of a display that show another page.
const TURNS: [&str; 2] = ["screen.next", "screen.back"];

/// All of a scene, in the order it was first changed.
pub type Kept = Vec<One>;

/// Something a scene can change.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Thing {
    /// What this command changes, and what it is given to say which one.
    Sent(String, Map<String, Value>),
    /// The screen and the page of a display, by its id.
    Shown(String),
    /// The lights know themselves how they were, as long as Sidegrid runs.
    Lights,
    /// The picture behind the windows, on each monitor.
    Wallpaper,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct One {
    thing: Thing,
    /// What people call it.
    name: String,
    /// Null: nobody could say.
    before: Value,
    left: Value,
    /// When the scene changed it, if that was since the start.
    #[serde(skip)]
    at: Option<Instant>,
}

/// Where a value is read that a command changes: the lists it can be in and the field there, or no field when it is a value by itself. Then
/// what people call it, with the name of the row after it.
fn place(command: &str) -> Option<(&'static [&'static str], &'static str, &'static str)> {
    const LINK: &[&str] = &["wavelink.channels", "wavelink.mixes"];
    Some(match command {
        "audio.level" => (&["audio.channels"], "level", "Volume of"),
        "audio.mute" => (&["audio.channels"], "muted", "Mute of"),
        "audio.use" => (&["audio.id"], "", "Sound output"),
        "wavelink.level" => (LINK, "level", "Volume in Wave Link of"),
        "wavelink.mute" => (LINK, "muted", "Mute in Wave Link of"),
        "wavelink.input.gain" => (&["wavelink.inputs"], "gain", "Gain in Wave Link of"),
        "wavelink.input.mute" => (&["wavelink.inputs"], "muted", "Mute in Wave Link of"),
        "wavelink.send.level" => (&["wavelink.sends"], "level", "Volume in a mix of"),
        "wavelink.send.mute" => (&["wavelink.sends"], "muted", "Mute in a mix of"),
        "obs.mic" => (&["obs.muted"], "", "Microphone in OBS"),
        "meld.mic" => (&["meld.muted"], "", "Microphone in Meld Studio"),
        "discord.mute" => (&["discord.muted"], "", "Microphone in Discord"),
        "discord.deafen" => (&["discord.deafened"], "", "Sound in Discord"),
        _ => return None,
    })
}

/// What a command is given that says what it makes of it, and not which one it is for.
fn made_by(command: &str) -> &'static str {
    match command {
        "audio.use" => "channel",
        _ if command.ends_with(".level") || command.ends_with(".gain") => "value",
        _ => "on",
    }
}

/// Whether a command changes which page a display shows.
pub fn turns(command: &str) -> bool {
    TURNS.contains(&command)
}

/// Whether what a command changes can go back. The studio says the same (goes-back.ts).
#[cfg(test)]
fn goes_back(command: &str) -> bool {
    place(command).is_some()
        || turns(command)
        || command.starts_with(LIGHTS)
        || command == SET_WALLPAPER
}

/// How it is now, and what the row is called that it is in. Null: nobody can say.
fn now(values: &Values, command: &str, of: &Map<String, Value>) -> (Value, String) {
    let Some((lists, field, _)) = place(command) else {
        return Default::default();
    };
    let names = lists.iter().map(ToString::to_string).collect();
    let known = Known::once(names, values);
    if field.is_empty() {
        let value = known.get(lists[0]).cloned().unwrap_or_default();
        return (value, String::new());
    }
    let is_it = |row: &&Value| match command.starts_with("wavelink.send.") {
        true => row["channel"] == of["channel"] && row["mix"] == of["mix"],
        false => row["id"] == of["channel"],
    };
    let rows = lists.iter().filter_map(|list| known.get(list)?.as_array());
    let row = rows.flatten().find(is_it);
    row.map_or_else(Default::default, |row| {
        let name = row["name"].as_str().unwrap_or_default();
        (row[field].clone(), name.to_string())
    })
}

/// The screen and the page that a display shows. None: there is no such display.
pub fn shown(shared: &Shared, display: &str) -> Option<Value> {
    let told = shared.logic.told(display)?;
    Some(json!({ "screen": told.about["screen"], "page": told.about["page"] }))
}

fn is_same(one: &Value, other: &Value) -> bool {
    match (one.as_f64(), other.as_f64()) {
        (Some(one), Some(other)) => (one - other).abs() <= NEAR,
        _ => one == other,
    }
}

impl One {
    /// What this command is about to change, with what it is given. None: it is nothing that goes back.
    pub fn sent(values: &Values, command: &str, with: &Map<String, Value>) -> Option<Self> {
        if command.starts_with(LIGHTS) {
            return Some(Self::new(
                Thing::Lights,
                "Lights".into(),
                true.into(),
                true.into(),
            ));
        }
        let (_, field, called) = place(command)?;
        let made_by = made_by(command);
        let mut of = with.clone();
        let made = of.remove(made_by);
        // Which microphone Windows uses isn't read.
        if command == "audio.use" && !is_output(values, made.as_ref()?) {
            return None;
        }
        let (before, row) = now(values, command, &of);
        let left = match made {
            Some(Value::Number(level)) => {
                let level = level.as_f64().unwrap_or_default();
                json!(level.round().clamp(0.0, 100.0))
            }
            Some(made) => made,
            None => turned(&before),
        };
        let name = match (field, row.as_str()) {
            ("", _) => called.to_string(),
            (_, "") => format!("{called} something that is gone"),
            (_, row) => format!("{called} {row}"),
        };
        Some(Self::new(
            Thing::Sent(command.into(), of),
            name,
            before,
            left,
        ))
    }

    /// Another page or screen that a display shows.
    pub fn turned(display: &str, before: Value, left: Value) -> Self {
        Self::new(Thing::Shown(display.into()), "Page".into(), before, left)
    }

    /// Another wallpaper.
    pub fn wallpaper(before: &Behind, left: &Behind) -> Self {
        let name = "Wallpaper".to_string();
        Self::new(Thing::Wallpaper, name, json!(before), json!(left))
    }

    fn new(thing: Thing, name: String, before: Value, left: Value) -> Self {
        let at = Some(Instant::now());
        Self {
            thing,
            name,
            before,
            left,
            at,
        }
    }

    /// Its source said how it was, where nobody knew that before.
    pub fn told(&mut self, was: &Value) -> bool {
        let is_new = self.before.is_null() && was.is_boolean();
        if is_new {
            if self.left.is_null() {
                self.left = turned(was);
            }
            self.before = was.clone();
        }
        is_new
    }

    /// Whether something came of it, as far as anybody can say.
    pub fn has_changed(&self, values: &Values) -> bool {
        let Thing::Sent(command, of) = &self.thing else {
            return true;
        };
        let (now, _) = now(values, command, of);
        !now.is_null() && !is_same(&now, &self.before)
    }
}

fn turned(before: &Value) -> Value {
    before.as_bool().map_or(Value::Null, |is| (!is).into())
}

fn is_output(values: &Values, id: &Value) -> bool {
    const OUTPUTS: &str = "audio.outputs";
    let known = Known::once(vec![OUTPUTS.into()], values);
    let rows = known.get(OUTPUTS).and_then(Value::as_array);
    rows.is_some_and(|rows| rows.iter().any(|row| row["id"] == *id))
}

/// Puts this with the rest. What the scene itself left there is no "before": then the one it has stays. What ends as it began is left out.
pub fn keep(all: &mut Kept, mut one: One) {
    let at = all.iter().position(|own| own.thing == one.thing);
    if let Some(own) = at.map(|at| &all[at])
        && !own.before.is_null()
        && is_same(&own.left, &one.before)
    {
        one.before = own.before.clone();
    }
    let is_lights = one.thing == Thing::Lights;
    let is_nothing = !is_lights && !one.before.is_null() && is_same(&one.before, &one.left);
    match (at, is_nothing) {
        (Some(at), true) => _ = all.remove(at),
        (Some(at), false) => all[at] = one,
        (None, true) => {}
        (None, false) => all.push(one),
    }
}

/// Whether anything of it can go back.
pub fn can(all: &Kept) -> bool {
    all.iter().any(|one| !one.before.is_null())
}

/// Puts back what is still as the scene left it, from the last to the first. How many went back, and what didn't, each with why.
pub async fn go(shared: &Arc<Shared>, by: &By, scene: &str, all: &Kept) -> (usize, Vec<String>) {
    let mut left = Vec::new();
    for one in all.iter().rev() {
        let may = |command: &str| {
            let may = display::is_allowed(shared, &by.caller, command);
            may.map_err(Wrong::into_say)
        };
        let went = match &one.thing {
            _ if one.before.is_null() => Err("nobody could say how it was".to_string()),
            Thing::Sent(command, of) => match may(command) {
                Ok(()) => sent(&shared.values, one, command, of).await,
                Err(why) => Err(why),
            },
            Thing::Wallpaper => match may(SET_WALLPAPER) {
                Ok(()) => paper(&shared.wallpaper, one).await,
                Err(why) => Err(why),
            },
            Thing::Shown(display) => show(shared, one, display).await,
            Thing::Lights => {
                let with = one_of(SCENE, scene.into());
                ask(&shared.values, RETURN, with).await
            }
        };
        if let Err(why) = went {
            left.push(format!("{} ({})", one.name, why.trim_end_matches('.')));
        }
    }
    (all.len() - left.len(), left)
}

const SINCE: &str = "changed since";

async fn sent(
    values: &Values,
    one: &One,
    command: &str,
    of: &Map<String, Value>,
) -> Result<(), String> {
    let since = one.at.map_or(SETTLES, |at| at.elapsed());
    let now = settled(values, (command, of), &one.left, SETTLES.checked_sub(since)).await;
    if now.is_null() {
        return Err("it can't be read now".into());
    }
    if !is_same(&now, &one.left) {
        // Somebody was here first, or it never came to it.
        let is_back = is_same(&now, &one.before);
        return is_back.then_some(()).ok_or_else(|| SINCE.into());
    }
    let mut with = of.clone();
    with.insert(made_by(command).into(), one.before.clone());
    check(command, &with, true).map_err(|why| Wrong::from(why).into_say())?;
    ask(values, command, with).await?;
    // Whoever runs the scene again at once finds what it is, and not what it was.
    settled(values, (command, of), &one.before, Some(SETTLES / 2)).await;
    Ok(())
}

/// How it is once it is this, or when that takes too long.
async fn settled(
    values: &Values,
    (command, of): (&str, &Map<String, Value>),
    wanted: &Value,
    patience: Option<Duration>,
) -> Value {
    let began = Instant::now();
    loop {
        let (now, _) = now(values, command, of);
        if is_same(&now, wanted) || patience.is_none_or(|most| began.elapsed() >= most) {
            return now;
        }
        tokio::time::sleep(LOOKS).await;
    }
}

async fn ask(values: &Values, command: &str, with: Map<String, Value>) -> Result<(), String> {
    let source = command.split('.').next().unwrap_or_default();
    let went = values.ask(source, command, with).await;
    went.map_err(|why| Wrong::from(why).into_say())
}

async fn paper(wallpaper: &Arc<Wallpaper>, one: &One) -> Result<(), String> {
    let of = |value: &Value| serde_json::from_value::<Behind>(value.clone());
    let both = of(&one.before).ok().zip(of(&one.left).ok());
    let (before, left) = both.ok_or("nobody could say how it was")?;
    let wallpaper = Arc::clone(wallpaper);
    let work = move || {
        let now = wallpaper.now()?;
        // A monitor can have gone or come since.
        let is_as = |other: &Behind| {
            let is_one = |(on, picture): &(String, PathBuf)| {
                let mut all = other.pictures.iter();
                all.find(|(own, _)| own == on)
                    .is_none_or(|(_, own)| own == picture)
            };
            now.position == other.position && now.pictures.iter().all(is_one)
        };
        if is_as(&before) {
            return Ok(());
        }
        if !is_as(&left) {
            return Err(SINCE.into());
        }
        if !before.pictures.iter().all(|(_, picture)| picture.is_file()) {
            return Err("its file is gone".into());
        }
        wallpaper.put(&before)
    };
    let done = tokio::task::spawn_blocking(work).await;
    done.unwrap_or_else(|_| Err("it didn't work".into()))
}

/// The pictures that something can go back to.
pub fn files<'a>(all: impl Iterator<Item = &'a Kept>) -> Vec<PathBuf> {
    let papers = all.flatten().filter(|one| one.thing == Thing::Wallpaper);
    let papers = papers.filter_map(|one| serde_json::from_value::<Behind>(one.before.clone()).ok());
    let files = papers.flat_map(|behind| behind.pictures);
    files.map(|(_, picture)| picture).collect()
}

async fn show(shared: &Shared, one: &One, display: &str) -> Result<(), String> {
    let now = shown(shared, display).ok_or("the display isn't there")?;
    if now == one.before {
        return Ok(());
    }
    if now != one.left {
        return Err(SINCE.into());
    }
    let text = |key: &str| one.before[key].as_str().unwrap_or_default().to_string();
    if now["screen"] != one.before["screen"] {
        let went = display::turn_to(shared, display, &text("screen")).await;
        went.map_err(Wrong::into_say)?;
    }
    if shown(shared, display).is_some_and(|now| now["page"] == one.before["page"]) {
        return Ok(());
    }
    let (page, key) = (text("page"), true);
    let went = shared.logic.act(Some(display), Act::Page { page, key });
    went.await.map_err(|why| Wrong::from(why).into_say())
}

/// Sends a step that goes back. Its source is told which scene it is of, where it remembers that itself, and can say how it was.
pub async fn ask_of(
    values: &Values,
    scene: &str,
    command: &str,
    mut with: Map<String, Value>,
    confirmed: bool,
) -> Result<Value, Wrong> {
    let source = check(command, &with, confirmed)?;
    if command.starts_with(LIGHTS) {
        with.insert(SCENE.into(), scene.into());
    }
    let mut found = values.find(source, command, with).await?;
    Ok(found["was"].take())
}

/// What was kept before this start, by the scenes. A file that can't be read has nothing.
pub fn read(store: &Store) -> HashMap<String, Kept> {
    let found = store.own_file(FILE).ok().flatten().unwrap_or_default();
    let mut found: Value = serde_json::from_slice(&found).unwrap_or_default();
    serde_json::from_value(found["scenes"].take()).unwrap_or_default()
}

pub fn write(store: &Store, all: &HashMap<String, Kept>) {
    let file = json!({ "format": 1, "scenes": all });
    // Without it everything goes back all the same, as long as Sidegrid runs.
    let _ = store.write_own_file(FILE, file.to_string().as_bytes());
}

#[cfg(test)]
mod tests;
