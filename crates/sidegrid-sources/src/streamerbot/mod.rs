//! The actions of Streamer.bot, by its websocket on this PC. An action can do anything there, so it is only ever run by its id, never with
//! words of ours, and only one that Streamer.bot has and that is switched on. Nothing is sent a second time: it could be run twice.
#[cfg(test)]
mod tests;

use crate::connection::{Connection, Secret};
use crate::host::{Context, Run, Source};
use crate::net::pace;
use crate::obs::auth;
use crate::onair::link::{Fail, LIMIT, RETRY, SLOWLY, Socket, again, open_at, send, url_of};
use crate::reading::{Asked, Command, NOT_RUNNING, Reading, State, Stop, Went};
use crate::ticker::every;
use crate::words::{MESSAGE, clean};
use futures_util::StreamExt;
use serde_json::{Value, json};
use socket2::SockRef;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;
use tokio::time::{Instant, sleep, sleep_until, timeout, timeout_at};
use tokio_tungstenite::tungstenite::Message;

const ADDRESS: &str = "http://127.0.0.1:8080";
const ON: &str = "safety.streamerbot";
/// So many actions are listed. Who has more than a few hundred is rare.
const MOST: usize = 1000;
const NAME: usize = 100;
/// It answers at once, when it has taken an action and long before that has ended. Who gets none so long after it was asked for hears that it
/// isn't known: the server waits for six seconds, and would say that it wasn't done.
const ANSWERS: Duration = Duration::from_secs(4);
/// The same for the list. It can be a long one.
const LISTS: Duration = Duration::from_secs(if cfg!(test) { 2 } else { 10 });
/// The list is asked for again after so long, while something shows it. Streamer.bot doesn't say that it changed.
const LOOKS: Duration = Duration::from_secs(20);
/// It closes the line with this for a wrong password, and for anything that is asked without one while Enforce is on. No answer comes.
const NOT_IN: u16 = 4009;

const AWAY: &str =
    "Streamer.bot isn't responding. Check that it's running and its WebSocket Server is on.";
const WRONG: &str = "Check the address of Streamer.bot.";
const NO_TLS: &str = "Streamer.bot needs an http:// or ws:// address.";
const NOT_CONNECTED: &str = "Streamer.bot isn't connected now.";
const OFF: &str = "Turn on Streamer.bot actions in Settings › Safety.";
const WRONG_PASSWORD: &str = "Check the password of Streamer.bot's WebSocket Server.";
const WANTS_PASSWORD: &str = "Streamer.bot asks for a password. Enter it here.";
const NO_PASSWORD: &str = "Streamer.bot doesn't ask for a password. Turn on Authentication there, or leave the password blank here.";
const GONE: &str = "Streamer.bot doesn't have this action now, or it is turned off there.";
const UNSURE: &str = "Streamer.bot didn't answer. Look there whether it ran before you try again.";
const OPEN: &str = "Any program on this PC can run your actions. In Streamer.bot's WebSocket Server, turn on Authentication and Enforce.";
const OPEN_THERE: &str = "Every device that reaches this address can run your actions. In Streamer.bot's WebSocket Server, turn on Authentication and Enforce.";
const MORE: &str =
    "Streamer.bot has more than 1,000 actions. Only the first 1,000 by name are listed.";
const NONE_YET: &str =
    "Streamer.bot has no actions yet. Add one there, and you can choose it here.";
const REFUSED: &str = "Streamer.bot refused this.";

pub struct StreamerBot;

impl Source for StreamerBot {
    fn id(&self) -> &'static str {
        "streamerbot"
    }
    fn declares(&self) -> &'static [&'static str] {
        &["streamerbot"]
    }
    fn answers(&self) -> bool {
        true
    }
    fn run<'a>(&'a self, context: &'a Context) -> Run<'a> {
        Box::pin(keep(context))
    }
}

/// What Streamer.bot has that is switched on, by the name first: so many of them, and whether there are more.
#[derive(Debug, PartialEq)]
struct Actions {
    all: Vec<Action>,
    is_cut: bool,
}

#[derive(Debug, PartialEq)]
struct Action {
    /// As it stands in a card, in small letters.
    id: String,
    /// As it came, and as it goes back.
    own: String,
    name: String,
    group: Option<String>,
}

/// The ids are those of Windows.
fn is_id(id: &str) -> bool {
    id.len() == 36 && id.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-')
}

impl Actions {
    /// What its user should know of them.
    fn note(&self) -> &'static str {
        match (self.is_cut, self.all.is_empty()) {
            (true, _) => MORE,
            (_, true) => NONE_YET,
            _ => "",
        }
    }
}

/// How an action went, by its answer. One without a word of that says nothing.
fn went(said: &Value) -> Went {
    match said["status"].as_str() {
        Some("ok") => Ok(()),
        Some("error") => {
            let why = said["error"].as_str().and_then(|why| clean(why, MESSAGE));
            Err(why.map_or_else(|| REFUSED.into(), |why| format!("Streamer.bot: {why}")))
        }
        _ => Err(UNSURE.into()),
    }
}

fn actions_of(answer: &Value) -> Option<Actions> {
    let all = answer["actions"].as_array()?.iter();
    let on = all.filter(|one| one["enabled"] != false);
    let named = on.filter_map(|one| {
        let own = one["id"].as_str().filter(|id| is_id(id))?.to_string();
        // What stands in no group is in one called None.
        let group = one["group"].as_str().filter(|group| *group != "None");
        Some(Action {
            id: own.to_ascii_lowercase(),
            own,
            name: clean(one["name"].as_str()?, NAME)?,
            group: group.and_then(|group| clean(group, NAME)),
        })
    });
    let mut all: Vec<_> = named.collect();
    all.sort_by_cached_key(|one| (one.name.to_lowercase(), one.id.clone()));
    all.dedup_by(|a, b| a.id == b.id);
    let is_cut = all.len() > MOST;
    all.truncate(MOST);
    Some(Actions { all, is_cut })
}

fn readings(is_connected: bool, actions: Option<&Actions>) -> Vec<Reading> {
    let row = |one: &Action| json!({ "id": one.id, "name": one.name, "group": one.group });
    let list = actions.map(|actions| actions.all.iter().map(row).collect::<Value>());
    vec![
        Reading::new("streamerbot.connected", is_connected),
        Reading::new("streamerbot.actions", list.unwrap_or_default()),
    ]
}

fn address_of(saved: &Connection) -> &str {
    saved.address.as_ref().map_or(ADDRESS, Secret::expose)
}

async fn ask(socket: &mut Socket, id: &str, request: &str, more: Value) -> Result<(), ()> {
    let mut all = json!({ "request": request, "id": id });
    if let (Some(all), Value::Object(more)) = (all.as_object_mut(), more) {
        all.extend(more);
    }
    send(socket, all).await
}

/// What it says next. It can close the line because it wants a password.
async fn hear(socket: &mut Socket) -> Result<Value, Fail> {
    loop {
        match socket.next().await {
            Some(Ok(Message::Text(text))) => {
                return serde_json::from_str(&text).map_err(|_| Fail::Lost);
            }
            Some(Ok(Message::Ping(_) | Message::Pong(_))) => {}
            Some(Ok(Message::Close(Some(why)))) if u16::from(why.code) == NOT_IN => {
                return Err(Fail::Stays(WANTS_PASSWORD));
            }
            _ => return Err(Fail::Lost),
        }
    }
}

/// Opens it. What it wants to know of who we are comes back.
async fn hello(saved: &Connection) -> Result<(Socket, Value), Fail> {
    let url = url_of(address_of(saved), WRONG, NO_TLS).map_err(Fail::Stays)?;
    let mut socket = open_at(&url, WRONG).await?;
    let mut hello = hear(&mut socket).await?;
    if hello["request"] != "Hello" {
        return Err(Fail::Lost);
    }
    Ok((socket, hello["authentication"].take()))
}

/// Opens it, and says who we are when it wants to know.
async fn connect(saved: &Connection) -> Result<Socket, Fail> {
    let (mut socket, asks) = hello(saved).await?;
    let password = saved.secrets.get("password").map(Secret::expose);
    let password = password.filter(|password| !password.is_empty());
    let password = match (asks.is_null(), password) {
        (true, None) => return Ok(socket),
        // Another program at this port would ask for none either, and be given what the buttons do.
        (true, Some(_)) => return Err(Fail::Stays(NO_PASSWORD)),
        (false, None) => return Err(Fail::Stays(WANTS_PASSWORD)),
        (false, Some(password)) => password,
    };
    let word = |name: &str| asks[name].as_str().ok_or(Fail::Lost);
    let own = auth(password, word("salt")?, word("challenge")?);
    let own = json!({ "authentication": own });
    let asked = ask(&mut socket, "sign-in", "Authenticate", own).await;
    asked.map_err(|()| Fail::Lost)?;
    loop {
        let said = hear(&mut socket).await.map_err(|why| match why {
            Fail::Stays(_) => Fail::Stays(WRONG_PASSWORD),
            why => why,
        })?;
        if said["id"] == "sign-in" {
            let is_in = said["status"] == "ok";
            return is_in.then_some(socket).ok_or(Fail::Stays(WRONG_PASSWORD));
        }
    }
}

/// Whether it does what anybody asks who gives no password: its Authentication alone protects only some of what can be asked. On a line of its
/// own, as it may end one for that.
async fn is_open(saved: &Connection) -> bool {
    let asked = async {
        let (mut socket, _) = hello(saved).await.ok()?;
        ask(&mut socket, "open", "GetActions", Value::Null)
            .await
            .ok()?;
        loop {
            let said = hear(&mut socket).await.ok()?;
            if said["id"] == "open" {
                return Some(said["status"] == "ok");
            }
        }
    };
    timeout(LIMIT, asked).await.ok().flatten() == Some(true)
}

/// Asks once whether it lets this one in.
pub(crate) async fn attempt(saved: &Connection) -> Result<(), String> {
    pace::turn(address_of(saved)).await;
    match timeout(LIMIT, connect(saved)).await {
        Ok(Ok(mut socket)) => {
            let _ = timeout(LIMIT, socket.close(None)).await;
            Ok(())
        }
        Ok(Err(Fail::Stays(why))) => Err(why.into()),
        _ => Err(AWAY.into()),
    }
}

/// What the user should know of it. None: all is well.
fn note(is_open: bool, is_here: bool, more: &str) -> Option<String> {
    let open = if is_here { OPEN } else { OPEN_THERE };
    let all = [(is_open, open), (!more.is_empty(), more)];
    let all: Vec<_> = all
        .iter()
        .filter(|(is_so, _)| *is_so)
        .map(|(_, say)| *say)
        .collect();
    (!all.is_empty()).then(|| all.join(" "))
}

/// Refuses what is asked while this is waited for: later it would be a surprise.
async fn refusing<T>(context: &Context, until: impl Future<Output = T>) -> T {
    tokio::pin!(until);
    let mut beat = every(Duration::from_secs(5));
    loop {
        tokio::select! {
            biased;
            Some(asked) = context.asked() => asked.answer(Err(NOT_CONNECTED.into())),
            done = &mut until => return done,
            _ = beat.tick() => context.fresh(),
        }
    }
}

async fn keep(context: &Context) -> Result<(), Stop> {
    context.state(State::Ok { note: None });
    loop {
        let saved = context.connections().into_iter().next();
        let changed = async {
            loop {
                context.changed().await;
                if context.connections().first() != saved.as_ref() {
                    break;
                }
            }
        };
        tokio::select! {
            biased;
            () = context.stopped() => return Ok(()),
            () = changed => {}
            () = one(context, saved.as_ref()) => {}
        }
    }
}

/// Connects once, reads until it is lost, and waits for the next time.
async fn one(context: &Context, saved: Option<&Connection>) {
    context.publish(readings(false, None));
    let Some(saved) = saved else {
        return refusing(context, std::future::pending()).await;
    };
    let ready = async {
        pace::turn(address_of(saved)).await;
        let ready = timeout(LIMIT, connect(saved)).await;
        ready.unwrap_or(Err(Fail::Lost))
    };
    let (mut retry, mut slowly) = (RETRY, SLOWLY);
    let failed = match refusing(context, ready).await {
        Ok(socket) => {
            let is_here = socket.get_ref().peer_addr();
            let is_here = is_here.is_ok_and(|peer| peer.ip().is_loopback());
            let (open, more) = (AtomicBool::new(false), Mutex::new(""));
            let tell = || {
                let more = *more.lock().unwrap_or_else(PoisonError::into_inner);
                let note = note(open.load(Ordering::Relaxed), is_here, more);
                context.connection(&saved.id, State::Ok { note });
            };
            tell();
            // Beside the session: it can leave this without an answer, and the buttons don't wait for that.
            let looks = async {
                if is_open(saved).await {
                    open.store(true, Ordering::Relaxed);
                    tell();
                }
                std::future::pending::<()>().await;
            };
            let says = |say| {
                *more.lock().unwrap_or_else(PoisonError::into_inner) = say;
                tell();
            };
            let began = Instant::now();
            let why = tokio::select! {
                why = session(context, Line::new(socket), says) => why,
                () = looks => Fail::Lost,
            };
            retry = again(began.elapsed());
            // It wants one since now: who has it can go on soon.
            if saved.secrets.contains_key("password") {
                slowly = retry;
            }
            context.publish(readings(false, None));
            why
        }
        Err(why) => why,
    };
    let (code, say) = match failed {
        Fail::NotRunning => (NOT_RUNNING, AWAY),
        Fail::Refused | Fail::Lost => ("streamerbot", AWAY),
        Fail::Stays(why) => ("streamerbot", why),
    };
    let (code, say) = (code.to_string(), say.to_string());
    context.connection(&saved.id, State::Stopped { code, say });
    match failed {
        // What trying again can't mend is left until the connection changes.
        Fail::Stays(WRONG | NO_TLS) => refusing(context, std::future::pending()).await,
        // This can be put right in Streamer.bot, or by a VPN that comes on.
        Fail::Stays(_) => refusing(context, sleep(slowly)).await,
        _ => refusing(context, sleep(retry)).await,
    }
}

/// The id of the action that is asked for, when it can be run now.
fn wanted<'a>(
    context: &Context,
    command: &Command,
    actions: &'a Actions,
) -> Result<&'a str, &'static str> {
    if context.setting(ON) != Some(Value::Bool(true)) {
        return Err(OFF);
    }
    let id = command.with["action"].as_str().unwrap_or_default();
    let found = actions
        .all
        .iter()
        .find(|one| one.id.eq_ignore_ascii_case(id));
    found.map(|one| one.own.as_str()).ok_or(GONE)
}

/// The line, and what was sent over it that has no answer yet.
struct Line {
    socket: Socket,
    /// Whoever waits to hear how it went, by the name of the request.
    waiting: BTreeMap<u64, Asked>,
    asks: u64,
    is_dead: bool,
}

/// However it ends, also when the connection is changed meanwhile: nobody can say what came of what was sent. What still lies in a buffer on
/// this PC goes with the line, or it would be run once Streamer.bot reads again.
impl Drop for Line {
    fn drop(&mut self) {
        if self.is_dead || !self.waiting.is_empty() {
            let _ = SockRef::from(self.socket.get_ref()).set_linger(Some(Duration::ZERO));
        }
        for asked in std::mem::take(&mut self.waiting).into_values() {
            asked.answer(Err(UNSURE.into()));
        }
    }
}

impl Line {
    fn new(socket: Socket) -> Self {
        Self {
            socket,
            waiting: BTreeMap::new(),
            asks: 0,
            is_dead: false,
        }
    }

    /// Has it run one, unless whoever asked was told already that it wasn't.
    async fn run(&mut self, asked: Asked, id: &str) -> Result<(), ()> {
        if asked.is_gone() {
            return Ok(());
        }
        let until = asked.at + ANSWERS;
        self.asks += 1;
        let (own, action) = (
            format!("do-{}", self.asks),
            json!({ "action": { "id": id } }),
        );
        self.waiting.insert(self.asks, asked);
        let sent = timeout_at(until, ask(&mut self.socket, &own, "DoAction", action)).await;
        sent.map_err(|_| ())?
    }
}

/// Until it ends. Why it did comes back.
async fn session(context: &Context, mut line: Line, tell: impl Fn(&'static str)) -> Fail {
    let ended = serve(context, &mut line, tell).await;
    line.is_dead = true;
    ended.err().unwrap_or(Fail::Lost)
}

async fn serve(
    context: &Context,
    line: &mut Line,
    tell: impl Fn(&'static str),
) -> Result<(), Fail> {
    let mut actions: Option<Actions> = None;
    let mut beat = every(Duration::from_secs(1));
    let (mut looked, mut lists) = (Instant::now(), 0_u64);
    // Which list is on its way, one at a time.
    let mut list = None;
    context.publish(readings(true, None));
    loop {
        if list.is_none() && (lists == 0 || is_time(context, looked)) {
            (looked, lists) = (Instant::now(), lists + 1);
            let own = format!("list-{lists}");
            ask(&mut line.socket, &own, "GetActions", Value::Null)
                .await
                .map_err(|()| Fail::Lost)?;
            list = Some(own);
        }
        // The one that was asked first is late first. Without an answer in time the line is of no use.
        let action = line.waiting.values().next().map(|asked| asked.at + ANSWERS);
        let late = action
            .into_iter()
            .chain(list.as_ref().map(|_| looked + LISTS))
            .min();
        tokio::select! {
            asked = context.asked() => {
                let Some(asked) = asked else { return Ok(()) };
                // Before the first list nobody can say whether an action is there, and later than this it would be a surprise.
                let known = actions.as_ref().filter(|_| asked.at.elapsed() < ANSWERS);
                match known.ok_or(NOT_CONNECTED).and_then(|all| wanted(context, &asked.command, all)) {
                    Ok(id) => line.run(asked, id).await.map_err(|()| Fail::Lost)?,
                    Err(why) => asked.answer(Err(why.into())),
                }
            }
            () = sleep_until(late.unwrap_or_else(Instant::now)), if late.is_some() => return Err(Fail::Lost),
            _ = beat.tick() => context.fresh(),
            said = hear(&mut line.socket) => {
                let said = said?;
                let id = said["id"].as_str().unwrap_or_default();
                if list.as_deref() == Some(id) {
                    list = None;
                    let new = actions_of(&said);
                    // An odd answer says nothing of what is there.
                    if new.is_some() && new != actions {
                        tell(new.as_ref().map_or("", Actions::note));
                        context.publish(readings(true, new.as_ref()));
                        actions = new;
                    }
                } else if let Some(asked) = id
                    .strip_prefix("do-")
                    .and_then(|own| line.waiting.remove(&own.parse().ok()?))
                {
                    asked.answer(went(&said));
                }
            }
        }
    }
}

/// Now and then also when nobody looks: only so it shows that it is still there.
fn is_time(context: &Context, looked: Instant) -> bool {
    let since = looked.elapsed();
    since >= LOOKS && (since >= 3 * LOOKS || context.wanted("streamerbot.actions"))
}
