//! The actions of Streamer.bot, by its websocket on this PC. An action can do anything there, so it is only ever run by its id, never with
//! words of ours, and only one that Streamer.bot has and that is switched on. Nothing is sent a second time: it could be run twice.
#[cfg(test)]
mod tests;

use crate::connection::{Connection, Secret};
use crate::host::{Context, Run, Source};
use crate::net::pace;
use crate::obs::auth;
use crate::onair::link::{Fail, LIMIT, RETRY, SILENT, Socket, open_at, receive, send, url_of};
use crate::reading::{Asked, Command, NOT_RUNNING, Reading, State, Stop};
use crate::ticker::every;
use crate::words::clean;
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};
use std::time::Duration;
use tokio::time::{Instant, sleep, timeout};

const ADDRESS: &str = "http://127.0.0.1:8080";
const ON: &str = "safety.streamerbot";
/// So many actions are listed. Who has more than a few hundred is rare.
const MOST: usize = 1000;
const NAME: usize = 100;
/// Nobody hears any more how it went so long after it was asked for: the server waits for six seconds, and would say that it wasn't done.
const ANSWERS: Duration = Duration::from_secs(4);
/// The list is asked for again after so long, while something shows it. Streamer.bot doesn't say that it changed.
const LOOKS: Duration = Duration::from_secs(20);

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

/// An action by its id. None: Streamer.bot was not asked yet.
type Actions = Option<BTreeMap<String, (String, Option<String>)>>;

/// The ids are those of Windows, and one goes back as it came.
fn is_id(id: &str) -> bool {
    id.len() == 36 && id.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-')
}

fn actions_of(answer: &Value) -> Actions {
    let all = answer["actions"].as_array()?.iter();
    let on = all.filter(|one| one["enabled"] != false);
    let named = on.filter_map(|one| {
        let id = one["id"].as_str().filter(|id| is_id(id))?;
        let name = clean(one["name"].as_str()?, NAME)?;
        // What stands in no group is in one called None.
        let group = one["group"].as_str().filter(|group| *group != "None");
        let group = group.and_then(|group| clean(group, NAME));
        Some((id.to_string(), (name, group)))
    });
    Some(named.take(MOST).collect())
}

fn readings(is_connected: bool, actions: &Actions) -> Vec<Reading> {
    let list = actions.as_ref().filter(|_| is_connected).map(|all| {
        let mut all: Vec<_> = all.iter().collect();
        all.sort_by_key(|(_, (name, _))| name.to_lowercase());
        let row = |(id, (name, group)): (&String, &(String, Option<String>))| json!({ "id": id, "name": name, "group": group });
        all.into_iter().map(row).collect::<Value>()
    });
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

/// Opens it, and says who we are when it wants to know.
async fn connect(saved: &Connection) -> Result<Socket, Fail> {
    let url = url_of(address_of(saved), WRONG, NO_TLS).map_err(Fail::Stays)?;
    let mut socket = open_at(&url, WRONG).await?;
    let hello = receive(&mut socket).await.map_err(|()| Fail::Lost)?;
    if hello["request"] != "Hello" {
        return Err(Fail::Lost);
    }
    let password = saved.secrets.get("password").map(Secret::expose);
    let password = password.filter(|password| !password.is_empty());
    let asks = &hello["authentication"];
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
        // It may close the connection instead of saying no.
        let said = receive(&mut socket).await;
        let said = said.map_err(|()| Fail::Stays(WRONG_PASSWORD))?;
        if said["id"] == "sign-in" {
            let is_in = said["status"] == "ok";
            return if is_in {
                Ok(socket)
            } else {
                Err(Fail::Stays(WRONG_PASSWORD))
            };
        }
    }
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
    context.publish(readings(false, &None));
    let Some(saved) = saved else {
        return refusing(context, std::future::pending()).await;
    };
    let ready = async {
        pace::turn(address_of(saved)).await;
        let ready = timeout(LIMIT, connect(saved)).await;
        ready.unwrap_or(Err(Fail::Lost))
    };
    let failed = match refusing(context, ready).await {
        Ok(mut socket) => {
            context.connection(&saved.id, State::Ok { note: None });
            let _ = session(context, &mut socket).await;
            context.publish(readings(false, &None));
            Fail::Lost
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
    // What trying again can't mend is left until the connection changes.
    if matches!(failed, Fail::Stays(_)) {
        return refusing(context, std::future::pending()).await;
    }
    refusing(context, sleep(RETRY)).await;
}

/// The id of the action that is asked for, when it can be run now.
fn wanted<'a>(
    context: &Context,
    command: &'a Command,
    actions: &Actions,
) -> Result<&'a str, &'static str> {
    if context.setting(ON) != Some(Value::Bool(true)) {
        return Err(OFF);
    }
    let id = command.with["action"].as_str().unwrap_or_default();
    let is_there = actions.as_ref().is_some_and(|all| all.contains_key(id));
    is_there.then_some(id).ok_or(GONE)
}

/// Who waits to hear how it went, by the name of the request.
type Waiting = HashMap<String, Asked>;

async fn session(context: &Context, socket: &mut Socket) -> Result<(), ()> {
    let mut waiting = Waiting::new();
    let ended = serve(context, socket, &mut waiting).await;
    // They were sent, and nobody can say what came of them.
    let left = waiting.into_values();
    left.for_each(|asked| asked.answer(Err(UNSURE.into())));
    ended
}

async fn serve(context: &Context, socket: &mut Socket, waiting: &mut Waiting) -> Result<(), ()> {
    let mut actions: Actions = None;
    let mut asks = 0_u64;
    let mut tick = every(Duration::from_secs(1));
    ask(socket, "list", "GetActions", Value::Null).await?;
    let (mut heard, mut looked) = (Instant::now(), Instant::now());
    context.publish(readings(true, &actions));
    loop {
        tokio::select! {
            // Before the first list nobody can say whether an action is there.
            Some(asked) = context.asked(), if actions.is_some() => match wanted(context, &asked.command, &actions) {
                // It waited for the list, and later it would be a surprise.
                _ if asked.at.elapsed() >= ANSWERS => asked.answer(Err(NOT_CONNECTED.into())),
                Ok(id) => {
                    asks += 1;
                    let own = format!("do-{asks}");
                    let action = json!({ "action": { "id": id } });
                    waiting.insert(own.clone(), asked);
                    ask(socket, &own, "DoAction", action).await?;
                }
                Err(why) => asked.answer(Err(why.into())),
            },
            _ = tick.tick() => {
                let late = waiting.extract_if(|_, asked| asked.at.elapsed() >= ANSWERS);
                late.for_each(|(_, asked)| asked.answer(Err(UNSURE.into())));
                let is_time = looked.elapsed() >= LOOKS;
                // Asked now and then also when nobody looks: only so it shows that it is still there.
                if is_time && (context.wanted("streamerbot.actions") || looked.elapsed() >= 3 * LOOKS) {
                    looked = Instant::now();
                    ask(socket, "list", "GetActions", Value::Null).await?;
                }
                if looked > heard && looked.elapsed() >= SILENT {
                    return Err(());
                }
                context.fresh();
            }
            said = receive(socket) => {
                let said = said?;
                heard = Instant::now();
                match said["id"].as_str() {
                    Some("list") => {
                        let new = actions_of(&said);
                        // An odd answer says nothing of what is there.
                        if new.is_some() && new != actions {
                            actions = new;
                            context.publish(readings(true, &actions));
                        }
                    }
                    Some(id) => {
                        if let Some(asked) = waiting.remove(id) {
                            let is_done = said["status"] == "ok";
                            asked.answer(if is_done { Ok(()) } else { Err(REFUSED.into()) });
                        }
                    }
                    None => {}
                }
            }
        }
    }
}
