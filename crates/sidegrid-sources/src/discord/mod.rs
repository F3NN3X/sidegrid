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
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::convert::Infallible;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use tokio::sync::watch;
use tokio::time::{Instant, sleep};

mod call;
mod found;
pub(crate) mod link;
pub(crate) mod place;
#[cfg(test)]
mod stand_in;
#[cfg(test)]
mod tests;
mod wire;

use call::{Call, Room, no_names, no_room};
use found::Found;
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
/// How often the channels that somebody chose are read. Discord says by itself only what happens in the user's own call.
#[cfg(not(test))]
const ROOMS: Duration = Duration::from_secs(30);
#[cfg(test)]
const ROOMS: Duration = Duration::from_millis(200);
/// So many are read, for all cards together. One card can have 24.
const MOST_ROOMS: usize = 72;
/// A change that Discord didn't confirm can still come so long after.
const COMES_LATE: Duration = Duration::from_secs(60);
/// How often the list of all channels is read again, as long as somebody chooses from it.
const LISTED: Duration = Duration::from_secs(300);
/// Between two of these questions, which can be many: what is pressed goes first.
const STEP: Duration = Duration::from_millis(50);
/// Channels where people speak, and stages.
const VOICE: [i64; 2] = [2, 13];

/// What stands in front of the id of a channel that somebody chose.
const ROOM: &str = "discord.room";
const CHANNELS: &str = "discord.channels";
/// What is missing there.
const UNLISTED: &str = "discord.unlisted";

const NOT_CONFIRMED: &str = "Discord didn't confirm this.";
const IN_A_CALL: &str = "You're already in a call. Leave it first.";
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
        let mut readings = Call::default().readings(false);
        readings.extend([CHANNELS, UNLISTED].map(Reading::empty));
        ctx.publish(readings);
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
        let rooms = Rooms::default();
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
                    let mut session = Session::new(ctx, link, &mut ours, &rooms, self);
                    let ended = tokio::select! {
                        biased;
                        () = line.is_signing() => End::Signing,
                        never = hide_at_once(ctx, &rooms, self.is_on.clone()) => match never {},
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

/// What is still to be asked for the channels.
enum Next {
    Room(String),
    /// Which channels this server has.
    Server(String),
}

/// What anybody could be known by.
const NAMES: [&str; 4] = [
    "discord.people",
    "discord.channel",
    "discord.server",
    CHANNELS,
];

/// The chosen channels that something was told of, by their ids.
type Rooms = Mutex<BTreeSet<String>>;

fn lock(rooms: &Rooms) -> MutexGuard<'_, BTreeSet<String>> {
    rooms.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Whether the user has names hidden while something is recorded.
fn hides(ctx: &Context) -> bool {
    let saved = ctx.connections().into_iter().next();
    saved.is_none_or(|c| c.fields.get("hide") != Some(&Value::Bool(false)))
}

/// Takes the names away in the moment a recording begins, also while Discord is asked something: an answer can take seconds.
async fn hide_at_once(
    ctx: &Context,
    rooms: &Rooms,
    mut is_on: watch::Receiver<bool>,
) -> Infallible {
    loop {
        changed(&mut is_on).await;
        if *is_on.borrow() && hides(ctx) {
            let mut readings = vec![Reading::new("discord.hidden", true)];
            readings.extend(NAMES.map(|name| Reading::new(name, Value::Null)));
            readings.extend(lock(rooms).iter().flat_map(|id| no_names(id)));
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
    /// What was asked for and not confirmed, and when. Discord can still do it, and says so then.
    pending: Vec<(&'static str, Instant)>,
    used: Instant,
    /// What the servers are called, by their ids.
    servers: HashMap<String, String>,
    /// The channels that somebody chose, by their ids. None: not read yet.
    rooms: BTreeMap<String, Option<Room>>,
    rooms_read: Option<Instant>,
    rooms_told: &'a Rooms,
    /// More are chosen than are read.
    is_over: bool,
    /// All channels, while somebody chooses from them: their ids, and what they are called with their server.
    channels: Option<Found>,
    found: Found,
    channels_read: Option<Instant>,
    next: VecDeque<Next>,
}

impl Drop for Session<'_> {
    fn drop(&mut self) {
        let rooms = std::mem::take(&mut *lock(self.rooms_told));
        self.ctx
            .publish(rooms.iter().flat_map(|id| no_room(id)).collect());
    }
}

impl<'a> Session<'a> {
    fn new(
        ctx: &'a Context,
        link: Link,
        ours: &'a mut Ours,
        rooms_told: &'a Rooms,
        of: &Discord,
    ) -> Self {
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
            rooms: BTreeMap::new(),
            rooms_read: None,
            rooms_told,
            is_over: false,
            channels: None,
            found: Found::default(),
            channels_read: None,
            next: VecDeque::new(),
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
        let mut step = every(STEP);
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
                    self.look_at_channels().await?;
                    if !self.is_held && self.used.elapsed() > UNUSED {
                        return Ok(());
                    }
                }
                _ = step.tick(), if !self.next.is_empty() => self.read_next().await?,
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
        let mut readings = self.call.readings(hides);
        let own = self.call.room();
        for (id, room) in &self.rooms {
            let own = own.filter(|own| own.id == *id);
            if let Some(room) = own.or(room.as_ref()) {
                lock(self.rooms_told).insert(id.clone());
                readings.extend(room.readings(&self.call.me, own.is_some(), hides));
            }
        }
        let channels = self.channels.as_ref().filter(|_| !hides);
        readings.push(Reading::new(CHANNELS, channels.map(|all| all.rows.clone())));
        readings.push(Reading::new(UNLISTED, channels.and_then(Found::lacks)));
        self.ctx.publish(readings);
    }

    async fn begin(&mut self) -> Result<(), Fail> {
        for name in ALWAYS {
            self.link
                .ask("SUBSCRIBE", json!({}), Some(name), ANSWER)
                .await?;
        }
        let sound = self.link.ask("GET_VOICE_SETTINGS", json!({}), None, ANSWER);
        let said = sound.await?;
        self.answered_sound(&said);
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

    /// Which channels somebody chose, and whether somebody chooses from all of them.
    async fn look_at_channels(&mut self) -> Result<(), Fail> {
        let named = self.ctx.named(ROOM);
        let ids = named.iter().filter_map(|name| {
            let id = name
                .strip_prefix(ROOM)?
                .strip_prefix('.')?
                .split('.')
                .next()?;
            is_id(id).then(|| id.to_string())
        });
        let mut wanted: Vec<String> = ids.collect();
        wanted.sort_unstable();
        wanted.dedup();
        self.tell_over(wanted.len() > MOST_ROOMS);
        wanted.truncate(MOST_ROOMS);
        let gone = self.rooms.keys().filter(|id| !wanted.contains(id));
        for id in gone.cloned().collect::<Vec<_>>() {
            self.rooms.remove(&id);
            lock(self.rooms_told).remove(&id);
            self.ctx.publish(no_room(&id));
        }
        let is_time = self.rooms_read.is_none_or(|at| at.elapsed() >= ROOMS);
        if is_time {
            self.rooms_read = Some(Instant::now());
            self.next.retain(|next| !matches!(next, Next::Room(_)));
        }
        for id in wanted {
            if is_time || !self.rooms.contains_key(&id) {
                self.next.push_front(Next::Room(id.clone()));
            }
            self.rooms.entry(id).or_default();
        }
        if !self.ctx.wanted(CHANNELS) {
            self.is_new |= self.channels.take().is_some();
            self.channels_read = None;
            self.next.retain(|next| !matches!(next, Next::Server(_)));
            return Ok(());
        }
        if self.channels_read.is_some_and(|at| at.elapsed() < LISTED) {
            return Ok(());
        }
        self.channels_read = Some(Instant::now());
        self.next.retain(|next| !matches!(next, Next::Server(_)));
        self.found = Found::default();
        let all = self.look_up("GET_GUILDS", json!({})).await?;
        let Some(all) = all.as_ref().and_then(|all| all["guilds"].as_array()) else {
            self.found.is_silent = true;
            self.channels = Some(std::mem::take(&mut self.found));
            self.is_new = true;
            return Ok(());
        };
        if all.is_empty() {
            self.channels = Some(Found::default());
            self.is_new = true;
        }
        for server in all {
            if let Some(id) = server["id"].as_str() {
                if let Some(name) = server["name"].as_str() {
                    self.servers.insert(id.to_string(), name.to_string());
                }
                self.next.push_back(Next::Server(id.to_string()));
            }
        }
        Ok(())
    }

    /// Says at the connection that some of the chosen channels aren't read, and when that is over.
    fn tell_over(&mut self, is_over: bool) {
        if std::mem::replace(&mut self.is_over, is_over) == is_over {
            return;
        }
        let note = format!(
            "Your screens show more than {MOST_ROOMS} channels. The others are unavailable. Choose fewer in Edit."
        );
        if let Some(saved) = self.ctx.connections().first() {
            let note = is_over.then_some(note);
            self.ctx.connection(&saved.id, State::Ok { note });
        }
    }

    /// Asks something of the channels. No answer in time is none: the line stays, because a new one would undo the mute.
    async fn look_up(&mut self, what: &str, with: Value) -> Result<Option<Value>, Fail> {
        match self.link.ask(what, with, None, LEAVES).await {
            Ok(said) => Ok(Some(said)),
            Err(Fail::No(_) | Fail::Slow) => Ok(None),
            Err(why) => Err(why),
        }
    }

    async fn read_next(&mut self) -> Result<(), Fail> {
        match self.next.pop_front() {
            Some(Next::Room(id)) => self.read_room(id).await?,
            Some(Next::Server(id)) => {
                self.read_server(&id).await?;
                if !self.next.iter().any(|next| matches!(next, Next::Server(_))) {
                    self.channels = Some(std::mem::take(&mut self.found));
                }
            }
            None => {}
        }
        self.is_new = true;
        Ok(())
    }

    async fn read_room(&mut self, id: String) -> Result<(), Fail> {
        // Of the user's own call more is known, and at once.
        if self.call.room().is_some_and(|own| own.id == id) {
            return Ok(());
        }
        let with = json!({ "channel_id": id });
        let found = self.look_up("GET_CHANNEL", with).await?;
        let found = found.unwrap_or_default();
        let server = match found["guild_id"].as_str() {
            Some(server) => self.server(server).await?,
            None => None,
        };
        if let Some(room) = self.rooms.get_mut(&id) {
            *room = Some(Room::read(&id, &found, server));
        }
        Ok(())
    }

    async fn read_server(&mut self, id: &str) -> Result<(), Fail> {
        let with = json!({ "guild_id": id });
        let found = self.look_up("GET_CHANNELS", with).await?;
        let Some(all) = found.as_ref().and_then(|all| all["channels"].as_array()) else {
            self.found.silent += 1;
            return Ok(());
        };
        let server = self.servers.get(id).cloned().unwrap_or_default();
        for channel in all {
            let is_voice = channel["type"].as_i64().is_some_and(|t| VOICE.contains(&t));
            let id = channel["id"].as_str().filter(|id| is_voice && is_id(id));
            if let Some(id) = id {
                let name = channel["name"].as_str().unwrap_or_default();
                self.found.put(id, &format!("{server}: {name}"));
            }
        }
        Ok(())
    }

    async fn server(&mut self, id: &str) -> Result<Option<String>, Fail> {
        if let Some(known) = self.servers.get(id) {
            return Ok(Some(known.clone()));
        }
        let found = self.look_up("GET_GUILD", json!({ "guild_id": id })).await?;
        let name = found.and_then(|found| found["name"].as_str().map(str::to_string));
        // No answer isn't remembered: the next time there can be one.
        if let Some(name) = &name {
            self.servers.insert(id.to_string(), name.clone());
        }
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
                // The one that was left has one fewer.
                self.rooms_read = None;
                self.tell();
            }
            "VOICE_SETTINGS_UPDATE" => self.hear_sound(data),
            "VOICE_STATE_CREATE" | "VOICE_STATE_UPDATE" => self.call.put(data),
            "VOICE_STATE_DELETE" => self.call.take(data),
            "SPEAKING_START" => self.call.talks(data, true),
            "SPEAKING_STOP" => self.call.talks(data, false),
            _ => {}
        }
        Ok(())
    }

    fn hear_sound(&mut self, data: &Value) {
        // Discord says this of any change, so one that says nothing of ours, or that it isn't so yet, ends no wait.
        let ours = &mut *self.ours;
        self.pending.retain(|(field, since)| {
            let is_late = since.elapsed() > COMES_LATE;
            let is_done = !is_late && data[*field] == true;
            *ours.of(field) |= is_done;
            !is_late && !is_done
        });
        self.call.sound(data);
    }

    /// Discord answered how the sound is. What it said before that is older, so it is heard first: after it, a mute of ours would seem to be
    /// undone.
    fn answered_sound(&mut self, said: &Value) {
        for old in self.link.waiting("VOICE_SETTINGS_UPDATE") {
            self.hear_sound(&old);
        }
        self.call.sound(said);
    }

    async fn answer(&mut self, asked: Asked) -> Result<(), Fail> {
        // They were told that it wasn't done.
        if asked.is_gone() {
            return Ok(());
        }
        self.used = Instant::now();
        let on = asked.command.on();
        let was = match asked.command.name.as_str() {
            "discord.mute" => self.call.muted,
            "discord.deafen" => self.call.deafened,
            _ => None,
        };
        let went = match asked.command.name.as_str() {
            "discord.mute" => self.sound("mute", self.call.muted, on).await,
            "discord.deafen" => self.sound("deaf", self.call.deafened, on).await,
            "discord.leave" => self.leave().await,
            name @ ("discord.join" | "discord.move") => {
                let channel = asked.command.with["channel"].as_str();
                let channel = channel.unwrap_or_default().to_string();
                self.join(&channel, name == "discord.move").await
            }
            _ => Ok(Err("Discord can't do this.".into())),
        };
        self.tell();
        match went {
            Ok(went) => {
                // Before this nobody else may have known it: Discord is only asked while something uses it.
                if let Some(was) = was {
                    asked.find(json!({ "was": was }));
                }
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
        self.answered_sound(&said);
        if said[field] != on {
            self.wait_for(field, on && was != Some(true));
            return Ok(Err(NOT_CONFIRMED.into()));
        }
        // One who was muted already did that somewhere else.
        let is_ours = on && was != Some(true);
        self.pending.retain(|(one, _)| *one != field);
        let ours = self.ours.of(field);
        *ours = is_ours || (on && *ours);
        Ok(Ok(()))
    }

    fn wait_for(&mut self, field: &'static str, is_ours: bool) {
        self.pending.retain(|(one, _)| *one != field);
        if is_ours {
            self.pending.push((field, Instant::now()));
        }
    }

    async fn leave(&mut self) -> Result<Went, Fail> {
        if self.call.room().is_none() {
            return Ok(Err("You aren't in a Discord call.".into()));
        }
        self.select(json!({ "channel_id": null })).await
    }

    /// Has the user go into a channel. Out of another call only when that was said too: Discord asks for it.
    async fn join(&mut self, channel: &str, leaves: bool) -> Result<Went, Fail> {
        if !is_id(channel) {
            return Ok(Err("Choose a channel first.".into()));
        }
        match self.call.room() {
            Some(room) if room.id == channel => return Ok(Ok(())),
            Some(_) if !leaves => return Ok(Err(IN_A_CALL.into())),
            _ => {}
        }
        let mut with = json!({ "channel_id": channel });
        if leaves {
            with["force"] = true.into();
        }
        self.select(with).await
    }

    async fn select(&mut self, with: Value) -> Result<Went, Fail> {
        let went = self.link.ask("SELECT_VOICE_CHANNEL", with, None, LEAVES);
        let say = match went.await {
            Ok(_) => return Ok(Ok(())),
            Err(Fail::Slow | Fail::No(5001)) => NOT_CONFIRMED.into(),
            Err(Fail::No(5003)) => IN_A_CALL.into(),
            Err(Fail::No(4005)) => "This channel isn't there any more.".into(),
            Err(Fail::No(4006)) => "You aren't allowed into this channel.".into(),
            Err(Fail::No(number)) => format!("Discord didn't allow this (error {number})."),
            Err(why) => return Err(why),
        };
        Ok(Err(say))
    }
}

/// Discord's ids are long numbers. What else stands there is never asked for.
fn is_id(text: &str) -> bool {
    (1..=20).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_digit())
}

/// Until it is another one. Never, when nobody can say so any more.
async fn changed(what: &mut watch::Receiver<bool>) {
    if what.changed().await.is_err() {
        std::future::pending::<()>().await;
    }
}
