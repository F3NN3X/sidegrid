//! The chat of a Twitch channel: a connection that stays open while a page shows the chat. It only listens: nothing is ever said in
//! the chat, and the sign-in doesn't allow it either.
use super::irc::{self, Said};
use super::window::From;
use super::{Room, is_shown, until_shown};
use crate::accounts::Not;
use crate::connection::{Connection, Secret};
use crate::host::Context;
use crate::net::Net;
use crate::net::socket::{Closed, Socket};
use crate::ticker::every;
use crate::twitch::{Began, api};
use crate::wake::Wakes;
use jiff::Timestamp;
use std::time::Duration;
use tokio::time::Instant;
use url::Url;

const CHAT: &str = "wss://irc-ws.chat.twitch.tv";
/// The wait after a connection was lost; it doubles each time.
const FIRST: Duration = Duration::from_secs(1);
const LONGEST: Duration = Duration::from_secs(60);
/// Twitch is asked whether it is still there after this much silence, and given up after the second. A PC that slept has a
/// connection that is dead and doesn't know it.
const SILENT: Duration = Duration::from_secs(60);
const DEAD: Duration = Duration::from_secs(80);
const LOOK: Duration = Duration::from_secs(5);
/// Pages turn: the connection stays this long after the last one that showed the chat.
const STAYS: Duration = Duration::from_secs(60);

enum End {
    /// Nobody shows it any more.
    NotShown,
    /// The token isn't taken.
    Refused,
    Lost,
}

/// Who signs in, and what they listen to.
struct As<'a> {
    token: &'a Secret,
    name: &'a str,
    channel: &'a str,
}

/// Listens for one connection, and never comes back.
pub(super) async fn run(context: &Context, room: &Room, began: &Began, saved: Option<&Connection>) {
    let Some(saved) = saved else {
        return std::future::pending().await;
    };
    tokio::join!(clear(room, began), read(context, room, saved));
}

/// Takes away what was said before the stream that is on. Twitch tells of a stream a minute after it began, and what was said since stays.
async fn clear(room: &Room, began: &Began) {
    let mut began = began.subscribe();
    loop {
        let at = *began.borrow_and_update();
        if let Some(at) = at {
            room.change(|window| window.clear_before(From::Twitch, at));
        }
        if began.changed().await.is_err() {
            return;
        }
    }
}

async fn read(context: &Context, room: &Room, saved: &Connection) {
    let mut wait = FIRST;
    let mut wakes = Wakes::default();
    let mut names = None;
    let mut refused: Option<Secret> = None;
    loop {
        until_shown(context).await;
        let mut was_in = false;
        let done = listen(context, room, saved, &mut names, &mut refused, &mut was_in).await;
        if was_in {
            wait = FIRST;
        }
        match done {
            Ok(End::NotShown) => continue,
            Ok(End::Lost) => {
                room.trouble(From::Twitch, "Twitch chat disconnected. Reconnecting…");
            }
            Err(Not::Said(say)) => room.trouble(From::Twitch, &say),
            Ok(End::Refused) | Err(_) => {}
        }
        wait = if wakes.rest(wait).await {
            FIRST
        } else {
            (wait * 2).min(LONGEST)
        };
    }
}

/// Who is signed in, and which channel is read.
type Names = (String, String);

/// One connection, from the token to its end. `refused` is the token that wasn't taken the last time.
async fn listen(
    context: &Context,
    room: &Room,
    saved: &Connection,
    names: &mut Option<Names>,
    refused: &mut Option<Secret>,
    was_in: &mut bool,
) -> Result<End, Not> {
    let id = &saved.id;
    let (name, channel) = match names {
        Some(names) => names.clone(),
        None => {
            let channel = api::chosen(context, saved).await?;
            let name = api::own(context, id).await?;
            let channel = channel.unwrap_or_else(|| name.clone());
            names.insert((name, channel)).clone()
        }
    };
    room.change(|window| window.me(From::Twitch, Some(&name)));
    room.call(From::Twitch, Some(channel.clone()));
    let token = context.token("twitch", id, refused.as_ref()).await?;
    *refused = None;
    let bad = |_| Not::Said("Can't load Twitch chat. Check the Twitch connection.".into());
    let url = Url::parse(CHAT).map_err(bad)?;
    let socket = Net::shared().map_err(Not::Said)?.socket(&url).await;
    let mut socket = socket.map_err(|fail| Not::Said(fail.of("Twitch's chat")))?;
    let who = As {
        token: &token,
        name: &name,
        channel: &channel,
    };
    let end = session(context, room, &mut socket, &who, was_in).await;
    socket.close().await;
    let end = end.unwrap_or(End::Lost);
    if matches!(end, End::Refused) {
        *refused = Some(token);
    }
    Ok(end)
}

async fn session(
    context: &Context,
    room: &Room,
    socket: &mut Socket,
    who: &As<'_>,
    was_in: &mut bool,
) -> Result<End, Closed> {
    for line in [
        "CAP REQ :twitch.tv/tags twitch.tv/commands".to_string(),
        format!("PASS oauth:{}", who.token.expose()),
        format!("NICK {}", who.name),
        format!("JOIN #{}", who.channel),
    ] {
        // Refused, Twitch may close before it has all of them. Why is still to be heard.
        if socket.say(line).await.is_err() {
            break;
        }
    }
    let mut look = every(LOOK);
    let (mut heard, mut shown, mut is_asked) = (Instant::now(), Instant::now(), false);
    loop {
        tokio::select! {
            _ = look.tick() => {
                if is_shown(context) {
                    shown = Instant::now();
                } else if shown.elapsed() >= STAYS {
                    return Ok(End::NotShown);
                }
                if heard.elapsed() >= DEAD {
                    return Ok(End::Lost);
                }
                if heard.elapsed() >= SILENT && !is_asked {
                    socket.say("PING :sidegrid".into()).await?;
                    is_asked = true;
                }
            }
            text = socket.hear() => {
                let text = text?;
                (heard, is_asked) = (Instant::now(), false);
                for line in text.iter().flat_map(|text| text.lines()) {
                    match irc::read(line, Timestamp::now().as_millisecond()) {
                        Said::Message(message) => room.change(|w| w.add(message)),
                        Said::Clear(Some(by)) => room.change(|w| w.take_by(From::Twitch, &by)),
                        Said::Clear(None) => room.change(|w| w.clear(From::Twitch)),
                        Said::Take(id) => room.change(|w| w.take(From::Twitch, &id)),
                        Said::Ping(of) => socket.say(format!("PONG :{of}")).await?,
                        Said::Welcome => {
                            *was_in = true;
                            room.is_fine(From::Twitch);
                        }
                        Said::Again => return Ok(End::Lost),
                        Said::Refused => return Ok(End::Refused),
                        Said::Other => {}
                    }
                }
            }
        }
    }
}
