//! Discord on this PC: the call the user is in, who is there and who talks, and the user's own mute. It is read over the pipe that Discord
//! has for programs, with an app of the user's own.
//!
//! Discord lets one program change its sound, and puts the sound back when that one goes. So the line is there only while something uses
//! it, but once something was changed from here it stays. Nothing that is read is ever logged.
use crate::accounts::{NoToken, discord::CLIENT};
use crate::connection::{Connection, Secret};
use crate::host::{Context, Run, Source};
use crate::reading::{Asked, NOT_RUNNING, Reading, State, Stop, Went};
use crate::ticker::every;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::convert::Infallible;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tokio::sync::watch;
use tokio::time::{Instant, sleep};

mod call;
pub(crate) mod link;
pub(crate) mod place;
#[cfg(test)]
mod stand_in;
#[cfg(test)]
mod tests;
mod wire;

use call::{Call, Room};
use link::{ANSWER, Fail, Line, Link, find};

/// How long until it is tried again, and at most.
#[cfg(not(test))]
const AGAIN: [Duration; 2] = [Duration::from_secs(5), Duration::from_secs(600)];
#[cfg(test)]
const AGAIN: [Duration; 2] = [Duration::from_millis(50), Duration::from_millis(200)];
/// Discord is started when it is started. Only looking for its pipe costs nothing.
#[cfg(not(test))]
const LOOKS: Duration = Duration::from_secs(10);
#[cfg(test)]
const LOOKS: Duration = Duration::from_millis(50);
/// Waiting changes nothing about who runs it.
const DENIED: Duration = Duration::from_secs(300);
/// How long the line stays when nothing uses it.
const UNUSED: Duration = Duration::from_secs(300);
/// Who talks changes many times a second. It is told no more often than this.
const TOLD: Duration = Duration::from_millis(100);
/// A press waits so long for Discord to say that it is so.
const CONFIRMS: Duration = Duration::from_secs(2);
const LEAVES: Duration = Duration::from_secs(5);

const NOT_CONFIRMED: &str = "Discord didn't confirm this.";
const SIGN_IN: &str = "Sign in to Discord under Data sources first.";

/// Of the user's own sound and call.
const ALWAYS: [&str; 2] = ["VOICE_CHANNEL_SELECT", "VOICE_SETTINGS_UPDATE"];
/// Of one channel.
const PEOPLE: [&str; 3] = [
    "VOICE_STATE_CREATE",
    "VOICE_STATE_UPDATE",
    "VOICE_STATE_DELETE",
];
const TALKING: [&str; 2] = ["SPEAKING_START", "SPEAKING_STOP"];

/// See [`holds_mute`].
static HOLDS: AtomicBool = AtomicBool::new(false);

/// Whether the user is in a call and muted from here. Discord probably undoes that when this process ends.
pub fn holds_mute() -> bool {
    HOLDS.load(Ordering::SeqCst)
}

pub struct Discord {
    /// None: there is none to look for.
    place: Option<String>,
    /// Whether anything is recorded or streamed.
    is_on: watch::Receiver<bool>,
    /// What [`holds_mute`] says. The tests have one each.
    holds: &'static AtomicBool,
}

impl Discord {
    pub fn new(is_on: watch::Receiver<bool>) -> Self {
        Self {
            place: place::place(),
            is_on,
            holds: &HOLDS,
        }
    }
}

impl Source for Discord {
    fn id(&self) -> &'static str {
        "discord"
    }
    fn declares(&self) -> &'static [&'static str] {
        &["discord"]
    }
    fn answers(&self) -> bool {
        true
    }
    fn run<'a>(&'a self, ctx: &'a Context) -> Run<'a> {
        Box::pin(self.go(ctx))
    }
}

/// What was changed from here, also while the line is cut: Discord does it again when we are back.
#[derive(Default)]
struct Ours {
    muted: bool,
    deafened: bool,
}

impl Ours {
    fn of(&mut self, field: &str) -> &mut bool {
        match field {
            "mute" => &mut self.muted,
            _ => &mut self.deafened,
        }
    }
}

/// Who it is read as. Only another one needs another line: a new one would undo the mute.
fn who(connection: &Connection) -> (&str, &str) {
    let client = connection.text(CLIENT).unwrap_or_default();
    (&connection.id, client)
}

/// Why a line ended.
enum End {
    /// Nothing uses it.
    Unused,
    /// Somebody signs in, and needs it.
    Signing,
    Failed(Fail),
}

impl From<Fail> for End {
    fn from(why: Fail) -> Self {
        Self::Failed(why)
    }
}

/// Waits, and says no to all that is asked meanwhile: done later, it would come out of nowhere.
async fn refuse<T>(ctx: &Context, say: &str, until: impl Future<Output = T>) -> T {
    let mut beat = every(Duration::from_secs(5));
    tokio::pin!(until);
    loop {
        tokio::select! {
            biased;
            Some(asked) = ctx.asked() => asked.answer(Err(say.into())),
            done = &mut until => return done,
            _ = beat.tick() => ctx.fresh(),
        }
    }
}

fn is_wanted(ctx: &Context) -> bool {
    ctx.wanted("discord.*")
}

/// Until something uses it. When that is a press, it is done once there is a line.
async fn used(ctx: &Context) -> Option<Asked> {
    let mut look = every(Duration::from_secs(1));
    loop {
        tokio::select! {
            biased;
            Some(asked) = ctx.asked() => return Some(asked),
            _ = look.tick() => {
                ctx.fresh();
                if is_wanted(ctx) {
                    return None;
                }
            }
        }
    }
}

impl Discord {
    fn nothing(&self, ctx: &Context) {
        ctx.publish(Call::default().readings(false));
        self.holds.store(false, Ordering::SeqCst);
    }

    async fn go(&self, ctx: &Context) -> Result<(), Stop> {
        ctx.state(State::Ok { note: None });
        loop {
            let mut changes = ctx.changes();
            let saved = ctx.connections().into_iter().next();
            let other = async {
                while changes.changed().await.is_ok() {
                    let now = ctx.connections();
                    if now.first().map(who) != saved.as_ref().map(who) {
                        return;
                    }
                }
                std::future::pending::<()>().await;
            };
            tokio::select! {
                biased;
                () = ctx.stopped() => {
                    self.holds.store(false, Ordering::SeqCst);
                    return Ok(());
                }
                () = other => {}
                () = self.keep(ctx, saved.as_ref()) => {}
            }
        }
    }

    /// Has a line whenever something uses it.
    async fn keep(&self, ctx: &Context, saved: Option<&Connection>) {
        self.nothing(ctx);
        let Some(saved) = saved else {
            let say = "Add Discord in Data sources first.";
            return refuse(ctx, say, std::future::pending()).await;
        };
        let Some(place) = &self.place else {
            return refuse(ctx, &Fail::NotRunning.say(), std::future::pending()).await;
        };
        let line = Line::of(place);
        let (id, client) = who(saved);
        let mut ours = Ours::default();
        let mut wait = AGAIN[0];
        let mut refused: Option<Secret> = None;
        // Once at the start, also when nothing uses it: whoever has just signed in wants to see that it works.
        let mut first = None;
        loop {
            let mut changes = ctx.changes();
            changes.mark_unchanged();
            let signed_in = async {
                let _ = changes.changed().await;
            };
            let token = match ctx.token("discord", id, refused.as_ref()).await {
                Ok(token) => token,
                Err(why) => {
                    let (say, until) = match why {
                        // The server says it at the connection.
                        NoToken::SignedOut => (SIGN_IN.to_string(), None),
                        NoToken::Later(say) => {
                            stopped(ctx, id, "discord", &say);
                            (say, Some(wait))
                        }
                    };
                    if let Some(asked) = first.take() {
                        Asked::answer(asked, Err(say.clone()));
                    }
                    let again = async {
                        match until {
                            Some(wait) => sleep(wait).await,
                            None => std::future::pending().await,
                        }
                    };
                    let either = async {
                        tokio::select! { () = signed_in => {}, () = again => {} }
                    };
                    refuse(ctx, &say, either).await;
                    wait = (wait * 2).min(AGAIN[1]);
                    continue;
                }
            };
            let opened = async {
                line.is_free().await;
                let turn = line.turn().await;
                find(place, client, Some(&token))
                    .await
                    .map(|link| (turn, link))
            };
            let end = match refuse(ctx, "Connecting to Discord. Try again.", opened).await {
                Ok((_turn, link)) => {
                    ctx.connection(id, State::Ok { note: None });
                    (wait, refused) = (AGAIN[0], None);
                    let mut session = Session::new(ctx, link, &mut ours, self);
                    let ended = tokio::select! {
                        biased;
                        () = line.is_signing() => End::Signing,
                        never = hide_at_once(ctx, self.is_on.clone()) => match never {},
                        end = session.run(first.take()) => end,
                    };
                    self.nothing(ctx);
                    ended
                }
                Err(why) => End::Failed(why),
            };
            let why = match end {
                End::Signing => continue,
                End::Unused => {
                    let note = Some("Not connected now: nothing uses it.".into());
                    ctx.connection(id, State::Ok { note });
                    first = used(ctx).await;
                    continue;
                }
                End::Failed(why) => why,
            };
            let say = why.say();
            if let Some(asked) = first.take() {
                Asked::answer(asked, Err(say.clone()));
            }
            let code = match why {
                Fail::NotRunning => NOT_RUNNING,
                _ => "discord",
            };
            stopped(ctx, id, code, &say);
            // Once at once with a new token.
            if why == Fail::Token && refused.is_none() {
                refused = Some(token);
                continue;
            }
            let pause = match why {
                Fail::NotRunning => LOOKS,
                Fail::Denied => DENIED,
                _ => wait,
            };
            wait = (wait * 2).min(AGAIN[1]);
            let until = async {
                tokio::select! {
                    () = signed_in => {}
                    () = sleep(pause), if why != Fail::Client => {}
                }
            };
            refuse(ctx, &say, until).await;
            if !is_wanted(ctx) {
                first = used(ctx).await;
            }
        }
    }
}

fn stopped(ctx: &Context, id: &str, code: &str, say: &str) {
    let (code, say) = (code.to_string(), say.to_string());
    ctx.connection(id, State::Stopped { code, say });
}

/// What anybody could be known by.
const NAMES: [&str; 3] = ["discord.people", "discord.channel", "discord.server"];

/// Whether the user has names hidden while something is recorded.
fn hides(ctx: &Context) -> bool {
    let saved = ctx.connections().into_iter().next();
    saved.is_none_or(|c| c.fields.get("hide") != Some(&Value::Bool(false)))
}

/// Takes the names away in the moment a recording begins, also while Discord is asked something: an answer can take seconds.
async fn hide_at_once(ctx: &Context, mut is_on: watch::Receiver<bool>) -> Infallible {
    loop {
        changed(&mut is_on).await;
        if *is_on.borrow() && hides(ctx) {
            let mut readings = vec![Reading::new("discord.hidden", true)];
            readings.extend(NAMES.map(|name| Reading::new(name, Value::Null)));
            ctx.publish(readings);
        }
    }
}

struct Session<'a> {
    ctx: &'a Context,
    link: Link,
    call: Call,
    ours: &'a mut Ours,
    is_on: watch::Receiver<bool>,
    holds: &'static AtomicBool,
    /// The user has names hidden while something is recorded.
    hides: bool,
    /// Discord says who talks.
    hears: bool,
    /// Something was changed that isn't told yet.
    is_new: bool,
    /// Something was sent that Discord undoes when the line goes.
    is_held: bool,
    /// What was asked for and not confirmed. Discord can still do it, and says so then.
    pending: Vec<&'static str>,
    used: Instant,
    /// What the servers are called, by their ids.
    servers: HashMap<String, Option<String>>,
}

impl<'a> Session<'a> {
    fn new(ctx: &'a Context, link: Link, ours: &'a mut Ours, of: &Discord) -> Self {
        let me = link.me.clone();
        Self {
            ctx,
            link,
            call: Call {
                me,
                ..Call::default()
            },
            is_held: ours.muted || ours.deafened,
            ours,
            pending: Vec::new(),
            is_on: of.is_on.clone(),
            holds: of.holds,
            hides: true,
            hears: false,
            is_new: true,
            used: Instant::now(),
            servers: HashMap::new(),
        }
    }

    async fn run(&mut self, first: Option<Asked>) -> End {
        match self.go(first).await {
            Ok(()) => End::Unused,
            Err(why) => why.into(),
        }
    }

    /// Until nothing uses it any more, or the line is cut: why.
    async fn go(&mut self, first: Option<Asked>) -> Result<(), Fail> {
        self.look();
        self.begin().await?;
        self.tell();
        if let Some(asked) = first {
            self.answer(asked).await?;
        }
        let mut told = every(TOLD);
        let mut beat = every(Duration::from_secs(1));
        loop {
            tokio::select! {
                biased;
                () = changed(&mut self.is_on) => self.tell(),
                Some(asked) = self.ctx.asked() => self.answer(asked).await?,
                _ = told.tick(), if self.is_new => self.tell(),
                _ = beat.tick() => {
                    self.look();
                    self.ctx.fresh();
                    self.hear_talking().await?;
                    if !self.is_held && self.used.elapsed() > UNUSED {
                        return Ok(());
                    }
                }
                event = self.link.hear() => {
                    let event = event?;
                    self.is_new = true;
                    self.take(&event.name, &event.data).await?;
                }
            }
        }
    }

    /// What the user has set, and whether anything uses this.
    fn look(&mut self) {
        let hides = hides(self.ctx);
        self.is_new |= hides != self.hides;
        self.hides = hides;
        if is_wanted(self.ctx) {
            self.used = Instant::now();
        }
    }

    fn tell(&mut self) {
        self.is_new = false;
        // Whoever unmutes themselves in Discord has taken it over.
        self.ours.muted &= self.call.muted != Some(false);
        self.ours.deafened &= self.call.deafened != Some(false);
        let is_held = self.ours.muted || self.ours.deafened;
        self.holds
            .store(is_held && self.call.room().is_some(), Ordering::SeqCst);
        let hides = self.hides && *self.is_on.borrow();
        self.ctx.publish(self.call.readings(hides));
    }

    async fn begin(&mut self) -> Result<(), Fail> {
        for name in ALWAYS {
            self.link
                .ask("SUBSCRIBE", json!({}), Some(name), ANSWER)
                .await?;
        }
        let sound = self.link.ask("GET_VOICE_SETTINGS", json!({}), None, ANSWER);
        self.call.sound(&sound.await?);
        let now = self
            .link
            .ask("GET_SELECTED_VOICE_CHANNEL", json!({}), None, ANSWER);
        let now = now.await?;
        self.enter(now["id"].as_str()).await
    }

    /// Asks something that Discord may say no to. None: it did.
    async fn try_to(
        &mut self,
        what: &str,
        with: Value,
        event: Option<&str>,
    ) -> Result<Option<Value>, Fail> {
        match self.link.ask(what, with, event, ANSWER).await {
            Ok(said) => Ok(Some(said)),
            Err(Fail::No(_)) => Ok(None),
            Err(why) => Err(why),
        }
    }

    /// Has Discord say these of one channel, or say them no more.
    async fn listen(&mut self, what: &str, names: &[&str], channel: &str) -> Result<(), Fail> {
        for name in names {
            let with = json!({ "channel_id": channel });
            self.try_to(what, with, Some(name)).await?;
        }
        Ok(())
    }

    /// The user is in this channel now, or in none. First its events and then who is there, so that nobody comes or goes unseen in between.
    async fn enter(&mut self, channel: Option<&str>) -> Result<(), Fail> {
        if let Some(old) = self.call.room().map(|room| room.id.clone()) {
            self.listen("UNSUBSCRIBE", &PEOPLE, &old).await?;
            if self.hears {
                self.listen("UNSUBSCRIBE", &TALKING, &old).await?;
            }
        }
        // What was said of the other channel doesn't say so.
        let is_of_one = |name: &str| PEOPLE.contains(&name) || TALKING.contains(&name);
        self.link.forget(is_of_one);
        self.hears = false;
        let Some(id) = channel else {
            self.call.room = Some(None);
            return Ok(());
        };
        self.call.room = Some(Some(Room {
            id: id.to_string(),
            ..Room::default()
        }));
        self.listen("SUBSCRIBE", &PEOPLE, id).await?;
        self.hear_talking().await?;
        let found = self.try_to("GET_CHANNEL", json!({ "channel_id": id }), None);
        let Some(found) = found.await? else {
            return Ok(());
        };
        self.call.fill(&found);
        if let Some(server) = found["guild_id"].as_str() {
            let name = self.server(server).await?;
            if let Some(Some(room)) = &mut self.call.room {
                room.server = name;
            }
        }
        Ok(())
    }

    async fn server(&mut self, id: &str) -> Result<Option<String>, Fail> {
        if let Some(known) = self.servers.get(id) {
            return Ok(known.clone());
        }
        let found = self
            .try_to("GET_GUILD", json!({ "guild_id": id }), None)
            .await?;
        let name = found.and_then(|found| found["name"].as_str().map(str::to_string));
        self.servers.insert(id.to_string(), name.clone());
        Ok(name)
    }

    /// Has Discord say who talks only while somebody can see it.
    async fn hear_talking(&mut self) -> Result<(), Fail> {
        let wants = self.ctx.wanted("discord.people");
        let Some(room) = self.call.room().filter(|_| wants != self.hears) else {
            return Ok(());
        };
        let id = room.id.clone();
        self.hears = wants;
        if wants {
            return self.listen("SUBSCRIBE", &TALKING, &id).await;
        }
        self.listen("UNSUBSCRIBE", &TALKING, &id).await?;
        self.link.forget(|name| TALKING.contains(&name));
        self.call.nobody_talks();
        self.is_new = true;
        Ok(())
    }

    async fn take(&mut self, name: &str, data: &Value) -> Result<(), Fail> {
        match name {
            "VOICE_CHANNEL_SELECT" => {
                self.enter(data["channel_id"].as_str()).await?;
                self.tell();
            }
            "VOICE_SETTINGS_UPDATE" => {
                for field in std::mem::take(&mut self.pending) {
                    if data[field] == true {
                        *self.ours.of(field) = true;
                    }
                }
                self.call.sound(data);
            }
            "VOICE_STATE_CREATE" | "VOICE_STATE_UPDATE" => self.call.put(data),
            "VOICE_STATE_DELETE" => self.call.take(data),
            "SPEAKING_START" => self.call.talks(data, true),
            "SPEAKING_STOP" => self.call.talks(data, false),
            _ => {}
        }
        Ok(())
    }

    async fn answer(&mut self, asked: Asked) -> Result<(), Fail> {
        // They were told that it wasn't done.
        if asked.is_gone() {
            return Ok(());
        }
        self.used = Instant::now();
        let on = asked.command.on();
        let went = match asked.command.name.as_str() {
            "discord.mute" => self.sound("mute", self.call.muted, on).await,
            "discord.deafen" => self.sound("deaf", self.call.deafened, on).await,
            "discord.leave" => self.leave().await,
            _ => Ok(Err("Discord can't do this.".into())),
        };
        self.tell();
        match went {
            Ok(went) => {
                asked.answer(went);
                Ok(())
            }
            Err(why) => {
                asked.answer(Err(why.say()));
                Err(why)
            }
        }
    }

    /// Mutes or deafens, and only that. What is shown is what Discord says, and never what was pressed.
    async fn sound(
        &mut self,
        field: &'static str,
        was: Option<bool>,
        on: Option<bool>,
    ) -> Result<Went, Fail> {
        let Some(on) = on.or(was.map(|was| !was)) else {
            return Ok(Err(
                "Discord hasn't said yet whether this is on. Try again.".into(),
            ));
        };
        self.is_held = true;
        let set = self
            .link
            .ask("SET_VOICE_SETTINGS", json!({ field: on }), None, CONFIRMS);
        let said = match set.await {
            Ok(said) => said,
            Err(Fail::Slow) => {
                self.wait_for(field, on && was != Some(true));
                return Ok(Err(NOT_CONFIRMED.into()));
            }
            Err(Fail::No(number)) => {
                return Ok(Err(format!(
                    "Discord didn't allow this (error {number}). If another program, such as a Stream Deck plugin, controls Discord's sound, close it there first."
                )));
            }
            Err(why) => return Err(why),
        };
        self.call.sound(&said);
        if said[field] != on {
            self.wait_for(field, on && was != Some(true));
            return Ok(Err(NOT_CONFIRMED.into()));
        }
        // One who was muted already did that somewhere else.
        let is_ours = on && was != Some(true);
        self.pending.retain(|one| *one != field);
        let ours = self.ours.of(field);
        *ours = is_ours || (on && *ours);
        Ok(Ok(()))
    }

    fn wait_for(&mut self, field: &'static str, is_ours: bool) {
        self.pending.retain(|one| *one != field);
        if is_ours {
            self.pending.push(field);
        }
    }

    async fn leave(&mut self) -> Result<Went, Fail> {
        if self.call.room().is_none() {
            return Ok(Err("You aren't in a Discord call.".into()));
        }
        let with = json!({ "channel_id": null });
        match self
            .link
            .ask("SELECT_VOICE_CHANNEL", with, None, LEAVES)
            .await
        {
            Ok(_) => Ok(Ok(())),
            Err(Fail::Slow) => Ok(Err(NOT_CONFIRMED.into())),
            Err(Fail::No(number)) => {
                Ok(Err(format!("Discord didn't allow this (error {number}).")))
            }
            Err(why) => Err(why),
        }
    }
}

/// Until it is another one. Never, when nobody can say so any more.
async fn changed(what: &mut watch::Receiver<bool>) {
    if what.changed().await.is_err() {
        std::future::pending::<()>().await;
    }
}
