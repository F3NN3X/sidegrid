//! What a scene changed, how it was before and what the scene left, so that it can go back. Only what can be read goes back, and only what is
//! still as the scene left it: what somebody changed since is theirs. A package can't say how something was, so nothing of one is here.
use super::{By, Scenes, one_of};
use crate::arrange::{self, Change};
use crate::displays::Caller;
use crate::http::Shared;
use crate::http::answer::Wrong;
use crate::http::display;
use crate::logic::Act;
use crate::store::Store;
use crate::values::Values;
use crate::values::commands::check;
use crate::values::known::Known;
use crate::wallpaper::{Gone, Record, Wallpaper};
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
#[cfg(test)]
use sidegrid_formats::foreign::is_of_scene;
use sidegrid_formats::foreign::{ARRANGE_MONITORS, SET_WALLPAPER, is_sound};
use sidegrid_sources::Found;
use sidegrid_sources::openrgb::{ITSELF, RETURN, SCENE, THERE, UNDER};
use std::collections::{HashMap, HashSet};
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
    /// Which monitors are on, and how each is.
    Monitors,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct One {
    thing: Thing,
    /// What people call it.
    name: String,
    /// Null: nobody could say.
    before: Value,
    left: Value,
    /// Somebody changed it since, also when it is the same again by now: then it is theirs.
    #[serde(default)]
    since: bool,
    /// The scene began by itself.
    #[serde(default)]
    pub itself: bool,
    /// What a scene that somebody ran had left there before that, with its id: that comes back with this.
    #[serde(default)]
    under: Vec<(String, One)>,
    /// When the scene changed it, if that was since the start.
    #[serde(skip)]
    at: Option<Instant>,
}

/// What came of one that was to go back.
enum Went {
    Back,
    /// A scene that began by itself has it now, and it goes back with that one.
    With,
    /// It doesn't, and never will: why.
    Never(String),
    /// It can't now: why. It is kept for the next time.
    NotNow(String),
}

/// "audio.use" for a microphone: a scene can choose an output too, and they are two things.
const MICROPHONE: &str = "audio.use.input";

/// The command that a thing is changed by.
fn sent_as(command: &str) -> &str {
    match command {
        MICROPHONE => "audio.use",
        _ => command,
    }
}

/// Where a value is read that a command changes: the lists it can be in and the field there, or no field when it is a value by itself. Then
/// what people call it, with the name of the row after it.
fn place(command: &str) -> Option<(&'static [&'static str], &'static str, &'static str)> {
    const LINK: &[&str] = &["wavelink.channels", "wavelink.mixes"];
    Some(match command {
        "audio.level" => (&["audio.channels"], "level", "Volume of"),
        "audio.mute" => (&["audio.channels"], "muted", "Mute of"),
        "audio.use" => (&["audio.id"], "", "Sound output"),
        MICROPHONE => (&["audio.input.id"], "", "Microphone"),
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
        "audio.use" | MICROPHONE => "channel",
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
        || is_of_scene(command)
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
    let is_it = |row: &&Value| {
        let is_named = |field: &str, given: &str| of.get(given) == Some(&row[field]);
        match command.starts_with("wavelink.send.") {
            true => is_named("channel", "channel") && is_named("mix", "mix"),
            false => is_named("id", "channel"),
        }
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
        let (_, field, called) = place(command)?;
        let made_by = made_by(command);
        let mut of = with.clone();
        let made = of.remove(made_by);
        let is_microphone = command == "audio.use" && is_in(values, "audio.inputs", made.as_ref()?);
        let command = if is_microphone { MICROPHONE } else { command };
        let (mut before, row) = now(values, command, &of);
        // Choosing one is for calls too, so one command can't bring back two.
        if is_microphone && !is_for_calls(values, &before) {
            before = Value::Null;
        }
        let called = if is_microphone { "Microphone" } else { called };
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
        let is_page = before["screen"] == left["screen"];
        let name = if is_page { "Page" } else { "Screen" };
        Self::new(Thing::Shown(display.into()), name.into(), before, left)
    }

    /// Another wallpaper.
    pub fn wallpaper(record: &Record) -> Self {
        let (name, before) = ("Wallpaper".to_string(), json!(record));
        // All of it is in the record.
        let left = record.is_nothing().then(|| before.clone());
        Self::new(Thing::Wallpaper, name, before, left.unwrap_or_default())
    }

    /// Another arrangement of the monitors.
    pub fn monitors(change: &Change) -> Self {
        let (before, left) = (json!(change.before), json!(change.left));
        Self::new(Thing::Monitors, "Monitors".into(), before, left)
    }

    fn record(&self) -> Option<Record> {
        let is_one = self.thing == Thing::Wallpaper;
        let record = is_one.then(|| serde_json::from_value(self.before.clone()));
        record?.ok()
    }

    fn new(thing: Thing, name: String, before: Value, left: Value) -> Self {
        let at = Some(Instant::now());
        Self {
            thing,
            name,
            before,
            left,
            since: false,
            itself: false,
            under: Vec::new(),
            at,
        }
    }

    /// Whether what is there now is what the scene left. Of another screen only that counts: whoever swipes on it hasn't left it.
    fn is_left(&self, now: &Value) -> bool {
        match self.thing {
            Thing::Shown(_) if self.before["screen"] != self.left["screen"] => {
                now["screen"] == self.left["screen"]
            }
            Thing::Monitors => {
                let both = monitors_of(now).zip(monitors_of(&self.left));
                both.is_some_and(|(now, left)| arrange::is_same(&now, &left))
            }
            _ => is_same(now, &self.left),
        }
    }

    /// Whether this would open a microphone, as far as anybody can say. Only outputs and programs are known to be none.
    fn opens(&self) -> bool {
        let Thing::Sent(command, of) = &self.thing else {
            return false;
        };
        let channel = of.get("channel").and_then(Value::as_str);
        let is_sound =
            channel.is_some_and(|id| ["output:", "app:"].iter().any(|f| id.starts_with(f)));
        made_by(command) == "on" && self.before == false && !(command == "audio.mute" && is_sound)
    }

    /// Whether this makes something heard that can be a microphone, or can choose another one. Whoever muted it, or turned it down, can think
    /// that it still is so, so only a person has that go back. What Wave Link says of a channel isn't enough to know.
    fn is_for_a_person(&self) -> bool {
        let Thing::Sent(command, of) = &self.thing else {
            return false;
        };
        let channel = of.get("channel").and_then(Value::as_str);
        let is_sound = command == "audio.level" && channel.is_some_and(is_sound);
        let levels = self.before.as_f64().zip(self.left.as_f64());
        let is_up = !is_sound
            && levels.is_some_and(|(before, left)| {
                let is_known =
                    command.starts_with("audio.") || command.starts_with("wavelink.input.");
                before > left && (is_known || left < NEAR)
            });
        command == MICROPHONE || self.opens() || is_up
    }

    /// The same of a step that is about to be done: what is silent now, or what nobody can say of.
    pub fn is_silent_channel(&self) -> bool {
        let Thing::Sent(command, _) = &self.thing else {
            return false;
        };
        let is_silent = self.before.as_f64().is_none_or(|before| before < NEAR);
        let is_up = self.left.as_f64().is_some_and(|left| left >= NEAR);
        command.starts_with("wavelink.") && command.ends_with(".level") && is_silent && is_up
    }

    /// It takes over what this one left: it goes back to what was before both. Whether it could.
    fn take_over(&mut self, own: &Self) -> bool {
        if let Some((record, theirs)) = self.record().zip(own.record()) {
            let next = Self::wallpaper(&record.after(&theirs));
            (self.before, self.left) = (next.before, next.left);
            return true;
        }
        let is_so = own.can() && own.is_left(&self.before);
        if is_so {
            self.before.clone_from(&own.before);
            if let Thing::Shown(display) = &self.thing {
                let next = Self::turned(display, self.before.clone(), self.left.clone());
                self.name = next.name;
            }
        }
        is_so
    }

    /// Whether it can go back. After a restart nobody knows who muted a microphone meanwhile, so none is opened then.
    fn can(&self) -> bool {
        !self.before.is_null() && !self.since && !(self.at.is_none() && self.opens())
    }

    /// Whether this caller may have it go back: a display turns the pages of no other one.
    pub fn is_for(&self, caller: &Caller) -> bool {
        match (&self.thing, caller) {
            (Thing::Shown(display), Caller::Display { id, .. }) => display == id,
            _ => true,
        }
    }

    /// Whether a scene that began by itself made it. The lights are known by their source, which goes by that too.
    pub fn is_of_itself(&self) -> bool {
        self.itself || self.thing == Thing::Lights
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

/// Whether a row of this list has this id.
fn is_in(values: &Values, list: &str, id: &Value) -> bool {
    let known = Known::once(vec![list.into()], values);
    let rows = known.get(list).and_then(Value::as_array);
    rows.is_some_and(|rows| rows.iter().any(|row| row["id"] == *id))
}

/// Whether Windows uses this microphone for calls too.
fn is_for_calls(values: &Values, id: &Value) -> bool {
    const CALLS: &str = "audio.input.calls.id";
    Known::once(vec![CALLS.into()], values).get(CALLS) == Some(id)
}

/// What there was of one thing before it was taken over, by the scenes that had it.
type Before = Vec<(String, One)>;

/// This scene has it from now on, and no other: one that goes back later would undo what this one still wants. What another scene or this one
/// left there is no "before": then theirs is taken over, unless it can't go back itself. What ends as it began is left out. Gives what there
/// was, for when nothing comes of it.
/// A scene that began by itself takes nothing from one that somebody ran: it goes back to what that one left, and then that is theirs again.
pub fn take(all: &mut HashMap<String, Kept>, id: &str, mut one: One) -> Before {
    let mut were = Vec::new();
    for (scene, kept) in all.iter_mut() {
        let own = kept.extract_if(.., |own| own.thing == one.thing);
        were.extend(own.map(|own| (scene.clone(), own)));
    }
    for (scene, own) in &were {
        if one.itself && !own.itself {
            one.under.push((scene.clone(), own.clone()));
            continue;
        }
        one.take_over(own);
        match one.itself {
            true => one.under.extend(own.under.iter().cloned()),
            false => own.under.iter().for_each(|(_, own)| _ = one.take_over(own)),
        }
    }
    if one.before.is_null() || !is_same(&one.before, &one.left) {
        all.entry(id.to_string()).or_default().push(one);
    } else {
        restore(all, one.under);
    }
    were
}

fn restore(all: &mut HashMap<String, Kept>, under: Vec<(String, One)>) {
    for (scene, mut own) in under {
        // Its source can still be about to say that it is so again.
        own.at = own.at.map(|_| Instant::now());
        all.entry(scene).or_default().push(own);
    }
}

/// This is no longer the scene's. What was under it is there again.
fn end(all: &mut HashMap<String, Kept>, id: &str, thing: &Thing) {
    let own = all.get_mut(id).into_iter();
    let own: Vec<_> = own
        .flat_map(|own| own.extract_if(.., |own| own.thing == *thing))
        .collect();
    restore(all, own.into_iter().flat_map(|own| own.under).collect());
}

/// Only these scenes are left. What was under one that is gone goes back from what that one left, as nobody else does that now.
pub fn only(all: &mut HashMap<String, Kept>, is_there: impl Fn(&String) -> bool) {
    let gone = all.extract_if(|id, _| !is_there(id));
    let gone: Vec<_> = gone.flat_map(|(_, kept)| kept).collect();
    for mut one in gone {
        one.itself = false;
        for (scene, own) in std::mem::take(&mut one.under) {
            let mut next = one.clone();
            if !next.take_over(&own) {
                restore(all, vec![(scene, own)]);
            } else if !is_same(&next.before, &next.left) {
                restore(all, vec![(scene, next)]);
            }
        }
    }
    all.retain(|id, _| is_there(id));
    let kept = all.values_mut().flatten();
    kept.for_each(|one| one.under.retain(|(scene, _)| is_there(scene)));
}

/// What this scene left that one which began by itself has now, as far as it can go back.
fn under<'a>(all: &'a HashMap<String, Kept>, id: &str) -> impl Iterator<Item = &'a One> {
    let under = all.values().flatten().flat_map(|one| &one.under);
    let own = under.filter(move |(scene, own)| scene == id && own.can());
    own.map(|(_, own)| own)
}

/// Takes these out from under the ones that began by themselves: those go back to what was before both. How many go back with those, how
/// many are so already, and which can't.
fn withdraw(
    all: &mut HashMap<String, Kept>,
    id: &str,
    is_one: impl Fn(&One) -> bool,
) -> (usize, usize, Vec<String>) {
    let (mut with, mut back, mut left) = (0, 0, Vec::new());
    let mut free = Vec::new();
    for kept in all.values_mut() {
        kept.retain_mut(|one| {
            let is_one = |(scene, own): &mut (String, One)| scene == id && own.can() && is_one(own);
            let mine: Vec<_> = one.under.extract_if(.., is_one).collect();
            for (_, own) in mine {
                if !one.take_over(&own) {
                    left.push(format!("{} ({SINCE})", own.name));
                } else if is_same(&one.before, &one.left) {
                    back += 1;
                    free.append(&mut one.under);
                    return false;
                } else {
                    with += 1;
                }
            }
            true
        });
    }
    restore(all, free);
    (with, back, left)
}

/// Nothing came of it, so it is as it was.
pub fn give(all: &mut HashMap<String, Kept>, id: &str, one: &One, were: Before) {
    if let Some(own) = all.get_mut(id) {
        own.retain(|own| own.thing != one.thing);
    }
    for (scene, own) in were {
        all.entry(scene).or_default().push(own);
    }
}

/// The lights that each scene can give back are known by their source, which says so with each answer.
fn lights(all: &mut HashMap<String, Kept>, scenes: &Value) {
    let Some(scenes) = scenes.as_array() else {
        return;
    };
    for kept in all.values_mut() {
        kept.retain(|one| one.thing != Thing::Lights);
    }
    for scene in scenes.iter().filter_map(Value::as_str) {
        lit(all, scene);
    }
}

/// What a step for the lights came to. One that failed can have changed some of them: when their source says nothing more, it is asked once
/// they are to go back.
pub fn heard(
    all: &mut HashMap<String, Kept>,
    id: &str,
    went: &Result<(), Wrong>,
    found: Option<&Value>,
) {
    match (found, went) {
        (Some(found), _) => lights(all, &found["scenes"]),
        // It came to the source.
        (None, Err(why)) if why.status == StatusCode::BAD_GATEWAY => lit(all, id),
        _ => {}
    }
}

fn lit(all: &mut HashMap<String, Kept>, id: &str) {
    let kept = all.entry(id.to_string()).or_default();
    if kept.iter().all(|one| one.thing != Thing::Lights) {
        let is = Value::from(true);
        kept.push(One::new(Thing::Lights, "Lights".into(), is.clone(), is));
    }
}

/// This one of a scene as it is now. None: another scene has taken it over, or somebody has changed it.
pub fn still(all: &HashMap<String, Kept>, id: &str, one: &One) -> Option<One> {
    let mut own = all.get(id)?.iter();
    own.find(|own| own.thing == one.thing && !own.since)
        .cloned()
}

/// Notes what somebody has changed since. Whether there was any.
pub fn look(all: &mut HashMap<String, Kept>, values: &Values) -> bool {
    let mut is_new = false;
    for one in all.values_mut().flatten().filter(|one| !one.since) {
        let Thing::Sent(command, of) = &one.thing else {
            continue;
        };
        // Its source can still be about to say what came of it.
        if one.at.is_some_and(|at| at.elapsed() < SETTLES) {
            continue;
        }
        let (now, _) = now(values, command, of);
        if !now.is_null() && !is_same(&now, &one.left) {
            one.since = true;
            one.under.iter_mut().for_each(|(_, own)| own.since = true);
            is_new = true;
        }
    }
    is_new
}

/// Whether anything of it can go back.
pub fn can(all: &Kept) -> bool {
    all.iter().any(One::can)
}

/// The scenes that have something to go back, also when another one that began by itself has it now.
pub fn those(all: &HashMap<String, Kept>) -> HashSet<String> {
    let own = all.iter().filter(|(_, kept)| can(kept)).map(|(id, _)| id);
    let under = all.values().flatten().flat_map(|one| &one.under);
    let under = under.filter(|(_, own)| own.can()).map(|(id, _)| id);
    own.chain(under).cloned().collect()
}

/// Whether this caller finds something of this scene to go back.
pub fn is_any(all: &HashMap<String, Kept>, id: &str, by: &By) -> bool {
    !of(all, id, by).is_empty() || (!by.itself && under(all, id).any(|one| one.is_for(&by.caller)))
}

/// What goes back of this scene for this caller.
fn of(all: &HashMap<String, Kept>, id: &str, by: &By) -> Kept {
    let kept = all.get(id).into_iter().flatten();
    let kept = kept.filter(|one| one.is_for(&by.caller) && (!by.itself || one.is_of_itself()));
    kept.cloned().collect()
}

/// Whether something of a scene that began by itself could still go back without a person, once it can be done at all.
pub fn waits(all: &Kept) -> bool {
    let mut own = all.iter().filter(|one| one.is_of_itself());
    own.any(|one| one.can() && !one.is_for_a_person())
}

/// Puts back what is still as the scene left it, from the last to the first. How many went back, how many do so with a scene that has them
/// now, and what didn't, each with why. What can't now is kept.
pub async fn go(shared: &Arc<Shared>, by: &By, scene: &str) -> (usize, usize, Vec<String>) {
    let may = |command: &str| {
        let may = display::is_allowed(shared, &by.caller, command);
        may.map_err(Wrong::into_say)
    };
    let (mut with, mut back, mut left) = (0, 0, Vec::new());
    if !by.itself {
        let all: Vec<_> = {
            let own = shared.scenes.lock();
            under(&own.kept, scene).cloned().collect()
        };
        let mut things = Vec::new();
        for one in all.into_iter().filter(|one| one.is_for(&by.caller)) {
            let may = match &one.thing {
                Thing::Sent(command, _) => may(command),
                Thing::Wallpaper => may(SET_WALLPAPER),
                Thing::Monitors => may(ARRANGE_MONITORS),
                Thing::Shown(_) | Thing::Lights => Ok(()),
            };
            match may {
                Ok(()) => things.push(one.thing),
                Err(why) => left.push(format!("{} ({})", one.name, why.trim_end_matches('.'))),
            }
        }
        if !things.is_empty() {
            let is_one = |one: &One| things.contains(&one.thing);
            let went = Scenes::change(shared, |all| withdraw(all, scene, is_one)).await;
            (with, back) = (went.0, went.1);
            left.extend(went.2);
        }
    }
    let all = of(&shared.scenes.lock().kept, scene, by);
    for one in all.iter().rev() {
        // What went back before this can have taken a while, and another scene can have run meanwhile.
        let is_still = || shared.scenes.still(scene, one).is_some();
        let went = match &one.thing {
            _ if !is_still() => Went::Never(SINCE.into()),
            Thing::Sent(command, _) if one.before.is_null() && command == MICROPHONE => {
                Went::Never("Windows used none before, or another one for calls".into())
            }
            _ if one.before.is_null() => Went::Never("nobody could say how it was".into()),
            _ if !one.can() => Went::Never("Sidegrid was restarted, so it stays muted".into()),
            _ if by.itself && one.is_for_a_person() => {
                Went::NotNow("it stays so until you press Back".into())
            }
            Thing::Sent(command, of) => match may(command) {
                Ok(()) => sent(&shared.values, one, (command, of), is_still).await,
                Err(why) => Went::NotNow(why),
            },
            Thing::Wallpaper => match may(SET_WALLPAPER) {
                Ok(()) => paper(&shared.wallpaper, || shared.scenes.still(scene, one)).await,
                Err(why) => Went::NotNow(why),
            },
            Thing::Monitors => match may(ARRANGE_MONITORS) {
                Ok(()) => monitors(shared, one, is_still).await,
                Err(why) => Went::NotNow(why),
            },
            Thing::Shown(display) => show(shared, one, display).await,
            Thing::Lights => give_back(shared, by, scene).await,
        };
        let why = match went {
            Went::NotNow(why) => Some(why),
            went => {
                Scenes::change(shared, |all| end(all, scene, &one.thing)).await;
                match went {
                    Went::Never(why) => Some(why),
                    Went::With => {
                        with += 1;
                        None
                    }
                    _ => {
                        back += 1;
                        None
                    }
                }
            }
        };
        left.extend(why.map(|why| format!("{} ({})", one.name, why.trim_end_matches('.'))));
    }
    (back, with, left)
}

/// The lights go back as far as their source can do it. What it still has of them is kept.
async fn give_back(shared: &Arc<Shared>, by: &By, scene: &str) -> Went {
    let mut with = one_of(SCENE, scene.into());
    with.insert(ITSELF.into(), by.itself.into());
    with.insert(THERE.into(), shared.scenes.ids().into());
    match shared.values.find("openrgb", RETURN, with).await {
        Ok(found) => {
            Scenes::change(shared, |all| lights(all, &found["scenes"])).await;
            let has_more = |id: &Value| id == scene;
            let has_more = found["scenes"]
                .as_array()
                .is_some_and(|all| all.iter().any(has_more));
            match found["left"].as_str() {
                Some(why) if has_more => Went::NotNow(why.into()),
                Some(why) => Went::Never(why.into()),
                None if found[UNDER] == true => Went::With,
                None => Went::Back,
            }
        }
        Err(why) => Went::NotNow(Wrong::from(why).into_say()),
    }
}

const SINCE: &str = "changed since";

async fn sent(
    values: &Values,
    one: &One,
    (command, of): (&str, &Map<String, Value>),
    is_still: impl Fn() -> bool,
) -> Went {
    let since = one.at.map_or(SETTLES, |at| at.elapsed());
    let now = settled(values, (command, of), &one.left, SETTLES.checked_sub(since)).await;
    if now.is_null() {
        return Went::NotNow("it can't be read now".into());
    }
    if !is_same(&now, &one.left) {
        // Somebody was here first, or it never came to it.
        let is_back = is_same(&now, &one.before);
        return match is_back {
            true => Went::Back,
            false => Went::Never(SINCE.into()),
        };
    }
    // It would be the one for calls too, and somebody can have chosen another one there.
    let is_theirs = command == MICROPHONE && !is_for_calls(values, &one.left);
    if is_theirs || !is_still() {
        return Went::Never(SINCE.into());
    }
    let mut with = of.clone();
    with.insert(made_by(command).into(), one.before.clone());
    let source = command.split('.').next().unwrap_or_default();
    let done = check(sent_as(command), &with, true).map(drop);
    let done = match done {
        Ok(()) => values.ask(source, sent_as(command), with).await,
        no => no,
    };
    if let Err(why) = done {
        return Went::NotNow(Wrong::from(why).into_say());
    }
    // Whoever runs the scene again at once finds what it is, and not what it was.
    settled(values, (command, of), &one.before, Some(SETTLES / 2)).await;
    Went::Back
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

/// `still`: it as it is once nobody else changes the wallpaper.
async fn paper(wallpaper: &Arc<Wallpaper>, still: impl Fn() -> Option<One>) -> Went {
    let _turn = wallpaper.turn.lock().await;
    let Some(one) = still() else {
        return Went::Never(SINCE.into());
    };
    let Some(record) = one.record() else {
        return Went::Never("nobody could say how it was".into());
    };
    let wallpaper = Arc::clone(wallpaper);
    let went = tokio::task::spawn_blocking(move || wallpaper.go_back(&record)).await;
    match went {
        Ok(Gone::Back) => Went::Back,
        Ok(Gone::Already) => Went::NotNow(
            "it is as before here. If the scene ran on another desktop, press Back there".into(),
        ),
        Ok(Gone::Mostly(why)) => Went::Never(why),
        Ok(Gone::NotNow(why)) => Went::NotNow(why),
        Err(_) => Went::NotNow("it didn't work".into()),
    }
}

fn monitors_of(value: &Value) -> Option<Vec<arrange::One>> {
    serde_json::from_value(value.clone()).ok()
}

/// Somebody has to say that these are to stay too: a monitor can be another one by now, or show nothing.
async fn monitors(shared: &Shared, one: &One, is_still: impl Fn() -> bool) -> Went {
    let Some(before) = monitors_of(&one.before) else {
        return Went::Never("nobody could say how it was".into());
    };
    let now = match shared.arranging.find().await {
        Ok(found) => found.on,
        Err(why) => return Went::NotNow(why),
    };
    if arrange::is_same(&now, &before) {
        return Went::Back;
    }
    if !one.is_left(&json!(now)) || !is_still() {
        return Went::Never(SINCE.into());
    }
    let went = shared.arranging.arrange(before, shared.stop.wait()).await;
    went.map_or_else(|no| Went::NotNow(no.say), |_| Went::Back)
}

/// The pictures that something can go back to, and those that are shown because of a scene.
pub fn files<'a>(all: impl Iterator<Item = &'a Kept>) -> Vec<PathBuf> {
    let with_under = |one: &'a One| one.under.iter().map(|(_, own)| own).chain([one]);
    let records = all.flatten().flat_map(with_under).filter_map(One::record);
    let files = records.flat_map(|record| record.files().cloned().collect::<Vec<_>>());
    files.collect()
}

async fn show(shared: &Shared, one: &One, display: &str) -> Went {
    let Some(now) = shown(shared, display) else {
        return Went::Never("the display was removed".into());
    };
    if now == one.before {
        return Went::Back;
    }
    if !one.is_left(&now) {
        return Went::Never(SINCE.into());
    }
    let no = |why: Wrong| match why.status {
        // The page or the screen was deleted.
        StatusCode::NOT_FOUND => Went::Never("it was deleted".into()),
        _ => Went::NotNow(why.into_say()),
    };
    let text = |key: &str| one.before[key].as_str().unwrap_or_default().to_string();
    if now["screen"] != one.before["screen"]
        && let Err(why) = display::turn_to(shared, display, &text("screen")).await
    {
        return no(why);
    }
    if shown(shared, display).is_some_and(|now| now["page"] == one.before["page"]) {
        return Went::Back;
    }
    let (page, key) = (text("page"), true);
    let went = shared.logic.act(Some(display), Act::Page { page, key });
    went.await
        .map_or_else(|why| no(why.into()), |()| Went::Back)
}

/// Sends a step that goes back. Its source is told which scene it is of, where it remembers that itself. Gives what it says with its answer.
pub async fn ask_of(
    values: &Values,
    scene: &str,
    command: &str,
    with: Map<String, Value>,
    confirmed: bool,
) -> Result<Value, Wrong> {
    let found = Found::default();
    tells(values, (scene, false), (command, with), confirmed, &found).await?;
    Ok(found.get().cloned().unwrap_or_default())
}

/// The same, and what it says is in `found` also when it failed.
pub async fn tells(
    values: &Values,
    (scene, itself): (&str, bool),
    (command, mut with): (&str, Map<String, Value>),
    confirmed: bool,
    found: &Found,
) -> Result<(), Wrong> {
    let source = check(command, &with, confirmed)?;
    if command.starts_with(LIGHTS) {
        with.insert(SCENE.into(), scene.into());
        with.insert(ITSELF.into(), itself.into());
    }
    Ok(values.tells(source, command, with, found).await?)
}

/// Whether the source of this command remembers itself how things were.
pub fn is_of_lights(command: &str) -> bool {
    command.starts_with(LIGHTS)
}

/// What was kept before this start, by the scenes. A file that can't be read has nothing.
pub fn read(store: &Store) -> HashMap<String, Kept> {
    let found = store.own_file(FILE).ok().flatten().unwrap_or_default();
    let mut found: Value = serde_json::from_slice(&found).unwrap_or_default();
    let found = serde_json::from_value(found["scenes"].take());
    let mut found: HashMap<String, Kept> = found.unwrap_or_default();
    // Their source has started anew too.
    for kept in found.values_mut() {
        kept.retain(|one| one.thing != Thing::Lights);
    }
    found
}

pub fn write(store: &Store, all: &HashMap<String, Kept>) {
    let file = json!({ "format": 1, "scenes": all });
    // Without it everything goes back all the same, as long as Sidegrid runs.
    let _ = store.write_own_file(FILE, file.to_string().as_bytes());
}

#[cfg(test)]
mod tests;
