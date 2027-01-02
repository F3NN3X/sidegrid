//! OpenRGB, over the SDK server that its user turns on: the lights it knows, its profiles, and one color, brightness or nothing for them.
//! Only on this PC. It answers for nothing it is told, so what is done here is that it was sent. Nobody owns the lights in it: whoever
//! speaks last is right, so nothing is sent again to win them back.
use crate::asleep::{self, Sleeps};
use crate::connection::Connection;
use crate::host::{Context, Run, Source};
use crate::reading::{Asked, Command, NOT_RUNNING, State, Stop, Went};
use crate::ticker::every;
use crate::wake::Wakes;
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::time::Duration;
use tokio::time::{Instant, sleep_until, timeout_at};

mod before;
mod dark;
mod lights;
mod link;
#[cfg(test)]
mod stand_in;
#[cfg(test)]
mod tests;
mod wire;

use before::{Before, Pictures};
use dark::{Dark, Off};
use lights::{ALL, Kept, Want};
use link::{Fail, Link};
use wire::{Device, Put};

/// Gives the lights back as they were before a scene. No button can ask for it: the server does, once it goes back from that scene.
pub const RETURN: &str = "openrgb.return";
/// Which scene a command is a step of. The server says it with the command.
pub const SCENE: &str = "scene";
/// Beside it: that the scene began by itself.
pub const ITSELF: &str = "itself";
/// With [`RETURN`]: the scenes there are. What one made that was deleted is of the scene before it.
pub const THERE: &str = "there";
/// In the answer to it: some of it is of a scene now that began by itself, and goes back with that one.
pub const UNDER: &str = "under";

const PORT: u16 = 6742;
/// How long until it is tried again, and at most.
#[cfg(not(test))]
const AGAIN: [Duration; 2] = [Duration::from_secs(5), Duration::from_secs(300)];
#[cfg(test)]
const AGAIN: [Duration; 2] = [Duration::from_millis(50), Duration::from_millis(200)];
/// OpenRGB is started when it is started, and only looking costs next to nothing.
#[cfg(not(test))]
const ABSENT: Duration = Duration::from_secs(10);
#[cfg(test)]
const ABSENT: Duration = Duration::from_millis(50);
/// A device that writes each change to its own memory is changed no more often than this.
#[cfg(not(test))]
const SAVES: Duration = Duration::from_secs(2);
#[cfg(test)]
const SAVES: Duration = Duration::from_millis(400);
/// What was sent is looked at again after this.
const AFTER: Duration = Duration::from_secs(1);
/// Somebody else can change the lights, and nobody says so. The first is for when somebody looks here.
const LOOKS: [Duration; 2] = [Duration::from_secs(10), Duration::from_secs(60)];

/// The field of the connection that has the lights go off while the PC sleeps.
const SLEEPS_DARK: &str = "sleeps-dark";
const UNREAD: &str = "Sidegrid can't read how your lights were before this PC slept. Try again.";
const ASLEEP: &str = "This PC is going to sleep. Try again once it is awake.";

#[derive(Default)]
pub struct OpenRgb;

impl Source for OpenRgb {
    fn id(&self) -> &'static str {
        "openrgb"
    }
    fn declares(&self) -> &'static [&'static str] {
        &["openrgb"]
    }
    fn answers(&self) -> bool {
        true
    }
    fn run<'a>(&'a self, ctx: &'a Context) -> Run<'a> {
        Box::pin(run(ctx))
    }
}

/// What was changed from here, also while the line is cut: by the device, and which it is of those that nobody can tell apart.
type Memory = HashMap<(String, usize), Kept>;

fn port_of(connection: &Connection) -> u16 {
    let port = connection.number("port").map(|port| port as u16);
    port.filter(|port| *port > 0).unwrap_or(PORT)
}

/// Asks once whether OpenRGB is there.
pub(crate) async fn attempt(connection: &Connection) -> Result<(), String> {
    let opened = Link::open(port_of(connection)).await;
    opened.map(|_| ()).map_err(|why| why.say().into())
}

async fn run(ctx: &Context) -> Result<(), Stop> {
    let (mut memory, mut pictures) = (Memory::new(), Pictures::default());
    let mut dark = Dark::default();
    loop {
        let saved = ctx.connections().into_iter().next();
        let changed = ctx.another(saved.as_ref());
        tokio::select! {
            biased;
            () = ctx.stopped() => return Ok(()),
            () = changed => {}
            () = keep(ctx, saved.as_ref(), (&mut memory, &mut pictures, &mut dark)) => {}
        }
    }
}

/// Connects, and again when the line was cut.
async fn keep(
    ctx: &Context,
    saved: Option<&Connection>,
    (memory, pictures, dark): (&mut Memory, &mut Pictures, &mut Dark),
) {
    let nothing = || {
        ctx.publish(lights::nothing());
        ctx.state(State::Ok { note: None });
    };
    nothing();
    let Some(saved) = saved else {
        let say = "Add OpenRGB in Data sources first.";
        return refuse(ctx, say, pictures, std::future::pending()).await;
    };
    let mut wait = AGAIN[0];
    let mut wakes = Wakes::default();
    loop {
        let opened = refuse(
            ctx,
            "Connecting to OpenRGB. Try again.",
            pictures,
            Link::open(port_of(saved)),
        );
        let why = match opened.await {
            Ok(link) => {
                ctx.connection(&saved.id, State::Ok { note: None });
                wait = AGAIN[0];
                let ended = Session::new(ctx, saved, link, (memory, pictures, dark))
                    .run()
                    .await;
                nothing();
                match ended {
                    Ok(()) => {
                        refuse(ctx, ASLEEP, pictures, asleep::over()).await;
                        continue;
                    }
                    Err(why) => why,
                }
            }
            Err(why) => why,
        };
        let code = match why {
            Fail::NotRunning => NOT_RUNNING,
            _ => "openrgb",
        };
        let (code, say) = (code.to_string(), why.say().to_string());
        ctx.connection(&saved.id, State::Stopped { code, say });
        // What trying soon can't mend is left alone for longer. One that seems too old can be one that still starts, and says nothing yet.
        if matches!(why, Fail::Strange) {
            wait = AGAIN[1];
        }
        let is_absent = matches!(why, Fail::NotRunning);
        let rest = if is_absent { ABSENT } else { wait };
        let woke = refuse(ctx, why.say(), pictures, wakes.rest(rest)).await;
        wait = if woke || is_absent {
            AGAIN[0]
        } else {
            (wait * 2).min(AGAIN[1])
        };
    }
}

/// Waits, and says no to all that is asked meanwhile: done later, it would come out of nowhere.
async fn refuse<T>(
    ctx: &Context,
    say: &str,
    pictures: &Pictures,
    until: impl Future<Output = T>,
) -> T {
    let mut beat = every(Duration::from_secs(5));
    tokio::pin!(until);
    loop {
        tokio::select! {
            biased;
            Some(asked) = ctx.asked() => {
                tell(&asked, pictures, [], (None, false));
                asked.answer(Err(say.into()));
            }
            done = &mut until => return done,
            _ = beat.tick() => ctx.fresh(),
        }
    }
}

/// Says to a scene which scenes have lights that can go back, also when its step failed, why some didn't, and whether some go back with
/// another scene.
fn tell<'a>(
    asked: &Asked,
    pictures: &'a Pictures,
    waits: impl IntoIterator<Item = &'a String>,
    (left, under): (Option<String>, bool),
) {
    if asked.command.with[SCENE].is_string() {
        let scenes: BTreeSet<_> = pictures.scenes().chain(waits).collect();
        asked.find(json!({ "scenes": scenes, "left": left, UNDER: under }));
    }
}

/// Which devices a command is for, and what it wants of them.
fn want_of(command: &Command) -> Result<(String, Want), &'static str> {
    let text = |key: &str| command.with[key].as_str().unwrap_or_default();
    let id = Some(text("device")).filter(|id| !id.is_empty());
    let want = match command.name.as_str() {
        "openrgb.color" => {
            let color = lights::color_of(text("color"));
            Want::Color(color.ok_or("Choose a color, such as #ff8800.")?)
        }
        "openrgb.brightness" => {
            let level = command.with["value"].as_f64().filter(|l| l.is_finite());
            let level = level.ok_or("Choose a brightness from 0 to 100.")?;
            Want::Level(level.clamp(0.0, 100.0))
        }
        "openrgb.off" => Want::Off,
        "openrgb.back" => Want::Back,
        _ => return Err("OpenRGB can't do this."),
    };
    Ok((id.unwrap_or(ALL).to_string(), want))
}

struct Session<'a> {
    ctx: &'a Context,
    /// Of the connection, and what stands there now.
    id: &'a str,
    note: Option<String>,
    link: Link,
    sleeps: Sleeps,
    memory: &'a mut Memory,
    /// How the lights were before each scene.
    pictures: &'a mut Pictures,
    dark: &'a mut Dark,
    sleeps_dark: bool,
    devices: Vec<Device>,
    profiles: Vec<String>,
    /// What waits until its device may be changed again.
    waits: BTreeMap<(String, usize), Vec<Want>>,
    /// The scene that this is of: the last one, as with what was done at once.
    waits_for: BTreeMap<(String, usize), String>,
    /// When each that saves by itself was changed last.
    saved: HashMap<(String, usize), Instant>,
    /// When all is read again.
    looks: Instant,
}

/// Each device with which it is of those with its id.
fn keys(devices: &[Device]) -> Vec<(String, usize)> {
    let mut count: HashMap<String, usize> = HashMap::new();
    let one = |device: &Device| {
        let id = device.id();
        let nth = count.entry(id.clone()).or_default();
        *nth += 1;
        (id, *nth - 1)
    };
    devices.iter().map(one).collect()
}

/// How many devices have this id.
fn twins(devices: &[Device], id: &str) -> usize {
    devices.iter().filter(|device| device.id() == id).count()
}

impl<'a> Session<'a> {
    fn new(
        ctx: &'a Context,
        saved: &'a Connection,
        link: Link,
        (memory, pictures, dark): (&'a mut Memory, &'a mut Pictures, &'a mut Dark),
    ) -> Self {
        dark.begins();
        Self {
            ctx,
            id: &saved.id,
            note: None,
            link,
            sleeps: Sleeps::default(),
            memory,
            pictures,
            dark,
            sleeps_dark: saved.fields.get(SLEEPS_DARK) == Some(&json!(true)),
            devices: Vec::new(),
            profiles: Vec::new(),
            waits: BTreeMap::new(),
            waits_for: BTreeMap::new(),
            saved: HashMap::new(),
            looks: Instant::now(),
        }
    }

    /// Until the line is cut: why. Or until the PC goes to sleep: then the line is let go of as at the end, and what is remembered
    /// of the lights stays.
    async fn run(mut self) -> Result<(), Fail> {
        // It began while this line was opened, before anybody listened here.
        if asleep::is_on() {
            return Ok(());
        }
        let mut tick = every(Duration::from_millis(250));
        loop {
            let went = tokio::select! {
                biased;
                sleep = self.sleeps.next() => {
                    if self.sleeps_dark {
                        // However far it came, what it did is known.
                        let _ = timeout_at(sleep.until.into(), self.darken()).await;
                    }
                    return Ok(());
                }
                _ = tick.tick() => self.beat().await,
                Some(asked) = self.ctx.asked() => self.answer(asked).await,
                said = self.link.hear() => {
                    // The list is another one. More of these come while OpenRGB still looks for devices.
                    if self.link.is_changed {
                        self.looks = self.looks.min(Instant::now() + Duration::from_millis(250));
                    }
                    said.map(|_| ())
                }
            };
            went?;
        }
    }

    async fn beat(&mut self) -> Result<(), Fail> {
        self.ctx.fresh();
        let ready: Vec<_> = self
            .waits
            .keys()
            .filter(|key| self.may(key))
            .cloned()
            .collect();
        for key in ready {
            if let Some(wants) = self.waits.remove(&key) {
                // Whoever asked has gone. The next look says how it is.
                if let Err(why) = self.change(&key, &wants).await? {
                    let device = self.devices.iter().find(|device| device.id() == key.0);
                    let name = device.map(|device| format!("{}: ", device.name));
                    self.note(Some(name.unwrap_or_default() + &why));
                }
            }
        }
        if self.looks <= Instant::now() {
            self.look().await?;
            self.light_up().await?;
        }
        Ok(())
    }

    /// Turns off what was changed from here, for as long as the PC sleeps. What writes each change to its own memory is left alone, and so is
    /// what somebody else has changed since. Nothing of it is remembered as a change: what can be given back stays.
    async fn darken(&mut self) -> Result<(), Fail> {
        if !self.dark.read(self.ctx).await {
            return Ok(());
        }
        let mut all = Vec::new();
        for (key, kept) in self.memory.clone() {
            let Some(at) = self.find(&key).await? else {
                continue;
            };
            let device = &self.devices[at];
            if device.is_hidden || device.saves_itself() || !kept.is_left(device) {
                continue;
            }
            let twins = twins(&self.devices, &key.0);
            let (next, _, went) = device.with(&[Want::Off], Some(kept), twins);
            let is_off = went.iter().all(Result::is_ok) && !next.saves_itself();
            if !is_off || next.puts(Some(device)).is_empty() {
                continue;
            }
            if let Some(off) = Off::new(key.clone(), device, &next) {
                self.dark.add(off);
                all.push((key, next));
            }
        }
        // One that isn't written down stays on, or nobody would know of it after a crash.
        if all.is_empty() || !self.dark.write(self.ctx).await {
            return Ok(());
        }
        for (key, next) in all {
            let Some(at) = self.find(&key).await? else {
                continue;
            };
            for put in &next.puts(Some(&self.devices[at])) {
                self.link.put(at, put).await?;
            }
        }
        // It has read all of that before the line is closed.
        self.link.settle().await
    }

    /// Lights that are off for a sleep come on again, each once it is in the list.
    async fn light_up(&mut self) -> Result<(), Fail> {
        if !self.dark.read(self.ctx).await || asleep::is_on() {
            return Ok(());
        }
        for key in keys(&self.devices) {
            if !self.dark.has(&key.0) {
                continue;
            }
            let Some(at) = self.find(&key).await? else {
                continue;
            };
            let Some(next) = self.dark.next(&key, &self.devices[at]) else {
                continue;
            };
            for put in &next.puts(Some(&self.devices[at])) {
                self.link.put(at, put).await?;
            }
            self.devices[at] = next;
            self.publish();
        }
        if let Some(due) = self.dark.due() {
            self.looks = self.looks.min(due);
        }
        self.dark.write(self.ctx).await;
        Ok(())
    }

    /// Before a command: lights what is still off for a sleep, or its darkness would be taken for how it was. Why nothing may be done now.
    async fn ready(&mut self) -> Result<Went, Fail> {
        if !self.dark.read(self.ctx).await {
            return Ok(Err(UNREAD.into()));
        }
        if !self.dark.is_empty() {
            self.look().await?;
            self.light_up().await?;
        }
        Ok(match asleep::is_on() {
            true => Err(ASLEEP.into()),
            false => Ok(()),
        })
    }

    /// Reads all of it. A device keeps its place only until the list is another one.
    async fn look(&mut self) -> Result<(), Fail> {
        (self.devices, self.profiles) = self.link.all().await?;
        let is_wanted = self.ctx.wanted("openrgb.devices") || self.ctx.wanted("openrgb.profiles");
        self.looks = Instant::now() + LOOKS[usize::from(!is_wanted)];
        for ((id, _), kept) in self.memory.iter_mut() {
            kept.count(twins(&self.devices, id));
        }
        self.pictures.count(|id| twins(&self.devices, id));
        self.publish();
        Ok(())
    }

    fn publish(&self) {
        let keys = keys(&self.devices);
        let all = self.devices.iter().zip(&keys);
        let all = all.filter(|(device, _)| !device.is_hidden);
        let all: Vec<_> = all
            .map(|(device, key)| (device, self.memory.get(key)))
            .collect();
        self.ctx.publish(lights::readings(&all, &self.profiles));
    }

    /// Whether this device may be changed now.
    fn may(&self, key: &(String, usize)) -> bool {
        self.saved.get(key).is_none_or(|at| at.elapsed() >= SAVES)
    }

    async fn answer(&mut self, asked: Asked) -> Result<(), Fail> {
        // They were told that it wasn't done.
        if asked.is_gone() {
            return Ok(());
        }
        let why = match self.ready().await {
            Ok(Ok(())) => None,
            Ok(Err(say)) => Some((say, Ok(()))),
            Err(why) => Some((why.say().into(), Err(why))),
        };
        if let Some((say, went)) = why {
            tell(
                &asked,
                self.pictures,
                self.waits_for.values(),
                (None, false),
            );
            asked.answer(Err(say));
            return went;
        }
        let scene = asked.command.with[SCENE].as_str().map(str::to_string);
        let scene = scene.as_deref();
        if let Some(scene) = scene.filter(|_| asked.command.name != RETURN) {
            let itself = asked.command.with[ITSELF] == true;
            self.pictures.begins(scene, itself);
        }
        let mut left = (None, false);
        let went = match asked.command.name.as_str() {
            "openrgb.profile" => {
                let name = asked.command.with["profile"].as_str();
                self.load(name.unwrap_or_default(), scene).await
            }
            RETURN => {
                let went = self
                    .give_back(scene.unwrap_or_default(), &asked.command.with)
                    .await;
                went.map(|why| {
                    left = why;
                    Ok(())
                })
            }
            _ => self.all(&asked.command).await,
        };
        match went {
            Ok(went) => {
                // What still waits is of a scene too.
                tell(&asked, self.pictures, self.waits_for.values(), left);
                asked.answer(went);
                self.publish();
                self.looks = self.looks.min(Instant::now() + AFTER);
                Ok(())
            }
            Err(why) => {
                // Some of it can have been sent. What waits is lost with the line.
                tell(&asked, self.pictures, [], (None, false));
                asked.answer(Err(why.say().into()));
                Err(why)
            }
        }
    }

    /// One color, brightness and the like, for the devices it is for.
    async fn all(&mut self, command: &Command) -> Result<Went, Fail> {
        let (id, want) = match want_of(command) {
            Ok(found) => found,
            Err(why) => return Ok(Err(why.into())),
        };
        if self.link.is_changed || self.devices.is_empty() {
            self.look().await?;
        }
        let is_back = want == Want::Back;
        let scene = command.with[SCENE].as_str();
        let found = keys(&self.devices).into_iter().zip(&self.devices);
        let found = found.filter(|(key, device)| match id == ALL {
            // A profile changes the hidden ones too.
            true => !device.is_hidden || (is_back && self.memory.contains_key(key)),
            false => key.0 == id,
        });
        let found: Vec<_> = found.map(|(key, _)| key).collect();
        if found.is_empty() {
            return Ok(Err(match id == ALL {
                true => "OpenRGB has found no lights.".into(),
                false => "OpenRGB doesn't have this light now.".into(),
            }));
        }
        let (all, mut failed, mut first) = (found.len(), 0, None);
        for key in found {
            let mut wants = self.waits.remove(&key).unwrap_or_default();
            lights::wait(&mut wants, want);
            match scene {
                Some(scene) => {
                    self.waits_for.insert(key.clone(), scene.to_string());
                }
                // What somebody wants themselves is of no scene, also when a step of one still waits.
                None => _ = self.waits_for.remove(&key),
            }
            if !self.may(&key) {
                self.waits.insert(key, wants);
                continue;
            }
            if let Err(why) = self.change(&key, &wants).await? {
                failed += 1;
                first = first.or(Some(why));
            }
        }
        let say = first.map(|why| match all {
            1 => why,
            _ => format!("{failed} of {all} lights not changed. {why}"),
        });
        // Of all lights some can't do it, and what a button or a scene does next is still done.
        if let Some(why) = say.clone().filter(|_| id != ALL || failed == all) {
            return Ok(Err(why));
        }
        self.note(say);
        Ok(Ok(()))
    }

    /// The device with this key as it is now, and its place. It is read right before it is changed: by its place alone, what is sent could
    /// reach another device.
    async fn find(&mut self, key: &(String, usize)) -> Result<Option<usize>, Fail> {
        for _ in 0..5 {
            if self.link.is_changed {
                self.look().await?;
            }
            let Some(at) = keys(&self.devices).iter().position(|own| own == key) else {
                return Ok(None);
            };
            let device = self.link.device(at).await;
            self.link.settle().await?;
            if self.link.is_changed {
                continue;
            }
            let device = device?;
            if device.id() == key.0 {
                self.devices[at] = device;
                return Ok(Some(at));
            }
            self.look().await?;
        }
        Ok(None)
    }

    /// Does all of these in one, and says how the last of them went. Whoever asked for the others has gone.
    async fn change(&mut self, key: &(String, usize), wants: &[Want]) -> Result<Went, Fail> {
        let scene = self.waits_for.remove(key);
        let Some(at) = self.find(key).await? else {
            return Ok(Err("OpenRGB doesn't have this light now.".into()));
        };
        self.dark.forget(&key.0);
        let device = &self.devices[at];
        let twins = twins(&self.devices, &key.0);
        let (next, kept, mut went) = device.with(wants, self.memory.get(key).cloned(), twins);
        let puts = next.puts(Some(device));
        let last = went.pop().unwrap_or(Ok(()));
        let why = went.into_iter().find_map(Result::err);
        let why = why.map(|why| format!("{}: {why}", device.name));
        // Before anything is sent: the line can be cut in the middle of it.
        // What was so already is a scene's too: another one that goes back leaves it.
        if last.is_ok() || !puts.is_empty() {
            match &scene {
                Some(scene) => {
                    let was = Before::new(device, self.memory.get(key), twins);
                    self.pictures.note(scene, key, was, &next);
                }
                None => self.pictures.changed(key),
            }
        }
        let is_back = kept.is_none();
        if let Some(kept) = kept {
            self.memory.insert(key.clone(), kept);
        }
        for put in &puts {
            self.link.put(at, put).await?;
        }
        if !puts.is_empty() && next.saves_itself() {
            self.saved.insert(key.clone(), Instant::now());
        }
        if is_back {
            self.memory.remove(key);
        }
        self.devices[at] = next;
        if why.is_some() {
            self.note(why);
        }
        Ok(last.map_err(Into::into))
    }

    /// What nobody else is told stands at the connection, until something goes well.
    fn note(&mut self, note: Option<String>) {
        if self.note != note {
            self.note.clone_from(&note);
            self.ctx.connection(self.id, State::Ok { note });
        }
    }

    /// Has OpenRGB load a profile. That changes only its own picture of the devices, and then each of them has to be told.
    async fn load(&mut self, name: &str, scene: Option<&str>) -> Result<Went, Fail> {
        self.look().await?;
        if !self.profiles.iter().any(|own| own == name) {
            return Ok(Err("OpenRGB has no profile with this name.".into()));
        }
        let was = std::mem::take(&mut self.devices);
        let mut befores = HashMap::new();
        if scene.is_some() {
            for (key, device) in keys(&was).into_iter().zip(&was) {
                let before = Before::new(device, self.memory.get(&key), twins(&was, &key.0));
                befores.insert(key, before);
            }
        }
        for (key, device) in keys(&was).into_iter().zip(&was) {
            let new = || Kept::new(device, twins(&was, &key.0));
            let kept = self.memory.entry(key.clone()).or_insert_with(new);
            // What is remembered can't come back any more, so from here on it is this.
            if !kept.fits(device) {
                *kept = new();
            }
        }
        self.waits.clear();
        self.waits_for.clear();
        self.link.put(0, &Put::LoadProfile(name)).await?;
        self.look().await?;
        let was: HashMap<_, _> = keys(&was).into_iter().zip(was).collect();
        for key in keys(&self.devices) {
            let mut found = self.find(&key).await?;
            while let Some(at) = found {
                let last = self.saved.get(&key).filter(|_| !self.may(&key));
                let Some(last) = last.filter(|_| self.devices[at].saves_itself()) else {
                    break;
                };
                sleep_until(*last + SAVES).await;
                // The list can be another one by now.
                found = self.find(&key).await?;
            }
            let Some(at) = found else { continue };
            self.dark.forget(&key.0);
            let device = &self.devices[at];
            match scene.zip(befores.remove(&key)) {
                Some((scene, before)) => self.pictures.note(scene, &key, before, device),
                None => self.pictures.changed(&key),
            }
            // One that writes each change to its own memory is told only what is another thing.
            let was = was.get(&key).filter(|_| device.saves_itself());
            let puts = device.puts(was);
            for put in &puts {
                self.link.put(at, put).await?;
            }
            if !puts.is_empty() && device.saves_itself() {
                self.saved.insert(key.clone(), Instant::now());
            }
            if let Some(kept) = self.memory.get_mut(&key) {
                kept.forget(device);
            }
        }
        Ok(Ok(()))
    }

    /// Waits until this device may be changed again.
    async fn rest(&self, key: &(String, usize)) {
        if let Some(last) = self.saved.get(key) {
            sleep_until(*last + SAVES).await;
        }
    }

    /// Makes the lights what they were before this scene, but for those that something else has changed since. Gives why some aren't. What
    /// couldn't be sent is remembered for the next time. And whether some of it goes back with another scene.
    async fn give_back(
        &mut self,
        scene: &str,
        with: &serde_json::Value,
    ) -> Result<(Option<String>, bool), Fail> {
        // A step of it can still wait here, and would come after this.
        for key in self.waits.keys().cloned().collect::<Vec<_>>() {
            self.rest(&key).await;
            let wants = self.waits.remove(&key).unwrap_or_default();
            // Whoever asked has gone, and the next look says how it is.
            let _ = self.change(&key, &wants).await?;
        }
        if let Some(there) = with[THERE].as_array() {
            self.pictures.only(|id| there.iter().any(|own| own == id));
        }
        // A scene that began by itself takes nothing from another one, and only a person has the last word.
        let is_under = with[ITSELF] != true && self.pictures.withdraw(scene);
        let keys = self.pictures.keys(scene);
        let (all, mut since, mut gone) = (keys.len(), 0, 0);
        for key in keys {
            self.rest(&key).await;
            let Some(at) = self.find(&key).await? else {
                gone += 1;
                continue;
            };
            let Some(picture) = self.pictures.get(scene, &key) else {
                continue;
            };
            let Some(next) = picture.over(&self.devices[at]) else {
                self.pictures.remove(scene, &key);
                since += 1;
                continue;
            };
            let memory = picture.memory();
            self.dark.forget(&key.0);
            let puts = next.puts(Some(&self.devices[at]));
            for put in &puts {
                self.link.put(at, put).await?;
            }
            if !puts.is_empty() && next.saves_itself() {
                self.saved.insert(key.clone(), Instant::now());
            }
            self.pictures.remove(scene, &key);
            match memory {
                Some(kept) => _ = self.memory.insert(key, kept),
                None => _ = self.memory.remove(&key),
            }
            self.devices[at] = next;
        }
        let said = |count: usize, why: &str| match count {
            0 => None,
            count if count == all => Some(why.to_string()),
            count => Some(format!("{count} of {all} {why}")),
        };
        let why = [
            said(since, "changed since"),
            said(gone, "not found in OpenRGB now"),
        ];
        let why: Vec<_> = why.into_iter().flatten().collect();
        let left = match all {
            0 if is_under => None,
            0 => Some("changed since".into()),
            _ => (!why.is_empty()).then(|| why.join(", ")),
        };
        Ok((left, is_under))
    }
}
