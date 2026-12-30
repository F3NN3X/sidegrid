//! The way to Discord on this PC: finding its pipe, greeting it, and asking it something. One at a time holds it, because Discord lets only
//! one program change its sound, and a sign-in is asked for on the same pipe.
//!
//! What Discord says when something fails can have a name in it, so only the number of it is ever told.
use super::wire::{self, CLOSE, FRAME, HANDSHAKE, PING, PONG};
use crate::connection::Secret;
use crate::win::pipes::is_of_this_session;
use serde_json::{Value, json};
use std::collections::{HashMap, VecDeque};
use std::io::ErrorKind;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::windows::named_pipe::{ClientOptions, NamedPipeClient};
use tokio::sync::{OwnedMutexGuard, watch};
use tokio::time::timeout;

/// How many of its programs can run beside each other: Discord itself and those for trying what is new.
const PIPES: usize = 10;
/// How long Discord has for each answer.
pub const ANSWER: Duration = Duration::from_secs(10);
/// So many events can wait while something is asked. More come from nothing that is Discord.
const WAITING: usize = 2000;
/// And so many bytes of them.
const WAITING_BYTES: usize = 4 << 20;
/// Windows' word for a pipe whose every end is taken.
const PIPE_BUSY: i32 = 231;
/// SECURITY_IDENTIFICATION: whoever made the pipe can see who we are, and not act as us.
const ONLY_SEEN: u32 = 0x0001_0000;

/// Why there is no way, or none any more.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fail {
    NotRunning,
    Busy,
    Denied,
    /// It said goodbye, or was closed.
    Lost,
    /// What came isn't what Discord says.
    Strange,
    /// There was no answer in time.
    Slow,
    /// The client id isn't one that Discord knows.
    Client,
    /// The token isn't taken.
    Token,
    /// It said no: the number of the error.
    No(i64),
}

impl Fail {
    pub fn say(self) -> String {
        match self {
            Self::NotRunning => "Discord isn't running on this PC.".into(),
            Self::Busy => {
                "Another program is using Discord's connection. Trying again automatically.".into()
            }
            Self::Denied => {
                "Discord runs as administrator, so Sidegrid can't reach it. Start Discord normally."
                    .into()
            }
            Self::Lost => "Discord ended the connection. Trying again automatically.".into(),
            Self::Strange => "Unexpected answer from Discord. Trying again automatically.".into(),
            Self::Slow => "Discord doesn't answer. Trying again automatically.".into(),
            Self::Client => "Discord doesn't know this Client ID. Copy it again.".into(),
            Self::Token => "Discord didn't take the sign-in. Trying again automatically.".into(),
            Self::No(number) => {
                format!("Discord returned error {number}. Trying again automatically.")
            }
        }
    }

    /// Of several pipes, which one says the most of what is wrong.
    fn weight(self) -> u8 {
        match self {
            Self::NotRunning => 0,
            Self::Lost | Self::Strange | Self::Slow | Self::No(_) => 1,
            Self::Busy => 2,
            Self::Denied => 3,
            Self::Client => 4,
            Self::Token => 5,
        }
    }
}

/// Whose turn it is at one Discord. A sign-in that somebody waits for goes first.
#[derive(Default)]
pub struct Line {
    turn: Arc<tokio::sync::Mutex<()>>,
    signing: watch::Sender<usize>,
}

/// While this is there, whoever has the line lets go of it.
pub struct First(Arc<Line>);

impl Drop for First {
    fn drop(&mut self) {
        self.0.signing.send_modify(|count| *count -= 1);
    }
}

impl Line {
    /// The one of the pipes with this name.
    pub fn of(place: &str) -> Arc<Self> {
        static ALL: Mutex<Option<HashMap<String, Arc<Line>>>> = Mutex::new(None);
        let mut all = ALL.lock().unwrap_or_else(PoisonError::into_inner);
        let all = all.get_or_insert_default();
        Arc::clone(all.entry(place.to_string()).or_default())
    }

    pub fn first(self: &Arc<Self>) -> First {
        self.signing.send_modify(|count| *count += 1);
        First(Arc::clone(self))
    }

    /// Until somebody signs in.
    pub async fn is_signing(&self) {
        self.is(true).await;
    }

    /// Until nobody does.
    pub async fn is_free(&self) {
        self.is(false).await;
    }

    async fn is(&self, wanted: bool) {
        let mut signing = self.signing.subscribe();
        if signing.wait_for(|n| (*n > 0) == wanted).await.is_err() {
            std::future::pending::<()>().await;
        }
    }

    pub async fn turn(&self) -> OwnedMutexGuard<()> {
        Arc::clone(&self.turn).lock_owned().await
    }
}

/// Something Discord said by itself.
#[derive(Debug, PartialEq)]
pub struct Event {
    pub name: String,
    pub data: Value,
}

/// An open pipe that has been greeted. No `Debug`: a token goes over it.
pub struct Link {
    /// The id of the user who is signed in.
    pub me: String,
    pipe: NamedPipeClient,
    came: Vec<u8>,
    /// What wasn't written yet. It is written on when whoever began it has gone.
    owed: Vec<u8>,
    number: u64,
    /// What waits, each with how many bytes it came in.
    events: VecDeque<(usize, Event)>,
}

fn open(name: &str) -> Result<NamedPipeClient, Fail> {
    let opened = ClientOptions::new()
        .security_qos_flags(ONLY_SEEN)
        .open(name);
    let pipe = opened.map_err(|why| match why.kind() {
        ErrorKind::NotFound => Fail::NotRunning,
        ErrorKind::PermissionDenied => Fail::Denied,
        _ if why.raw_os_error() == Some(PIPE_BUSY) => Fail::Busy,
        _ => Fail::Lost,
    })?;
    // One of another user who is signed in too isn't theirs to speak for.
    if is_of_this_session(&pipe) {
        Ok(pipe)
    } else {
        Err(Fail::NotRunning)
    }
}

/// The first Discord that takes this client, and this token when there is one.
pub async fn find(place: &str, client: &str, token: Option<&Secret>) -> Result<Link, Fail> {
    let mut why = Fail::NotRunning;
    for number in 0..PIPES {
        let one = async {
            let mut link =
                Link::greet(open(&format!(r"\\.\pipe\{place}-{number}"))?, client).await?;
            if let Some(token) = token {
                link.enter(token).await?;
            }
            Ok::<_, Fail>(link)
        };
        match one.await {
            Ok(link) => return Ok(link),
            Err(fail) if fail.weight() > why.weight() => why = fail,
            Err(_) => {}
        }
    }
    Err(why)
}

impl Link {
    async fn greet(pipe: NamedPipeClient, client: &str) -> Result<Self, Fail> {
        let hello = json!({ "v": 1, "client_id": client });
        let mut link = Self {
            me: String::new(),
            pipe,
            came: Vec::new(),
            owed: wire::said(HANDSHAKE, &hello),
            number: 0,
            events: VecDeque::new(),
        };
        let ready = async {
            while link.hear().await?.name != "READY" {}
            Ok(())
        };
        timeout(ANSWER, ready).await.unwrap_or(Err(Fail::Slow))?;
        Ok(link)
    }

    async fn enter(&mut self, token: &Secret) -> Result<(), Fail> {
        let with = json!({ "access_token": token.expose() });
        let entered = self.ask("AUTHENTICATE", with, None, ANSWER).await;
        let entered = entered.map_err(|why| match why {
            Fail::No(4006 | 4009) => Fail::Token,
            why => why,
        })?;
        self.me = entered["user"]["id"].as_str().unwrap_or_default().into();
        Ok(())
    }

    async fn write(&mut self) -> Result<(), Fail> {
        while !self.owed.is_empty() {
            let count = self.pipe.write(&self.owed).await.map_err(|_| Fail::Lost)?;
            self.owed.drain(..count);
        }
        Ok(())
    }

    /// The next thing it says. When whoever waits for it goes, nothing is lost.
    async fn next(&mut self) -> Result<(usize, Value), Fail> {
        loop {
            self.write().await?;
            let Some((what, body)) = wire::take(&mut self.came).map_err(|_| Fail::Strange)? else {
                let read = self.pipe.read_buf(&mut self.came).await;
                match read {
                    Ok(1..) => continue,
                    _ => return Err(Fail::Lost),
                }
            };
            match what {
                FRAME => {
                    let said = serde_json::from_slice(&body).map_err(|_| Fail::Strange)?;
                    return Ok((body.len(), said));
                }
                PING => self.owed.extend(wire::frame(PONG, &body)),
                PONG => {}
                CLOSE => {
                    let said: Value = serde_json::from_slice(&body).unwrap_or_default();
                    return Err(match said["code"].as_i64() {
                        Some(4000) => Fail::Client,
                        Some(4003) => Fail::Token,
                        Some(number) => Fail::No(number),
                        None => Fail::Lost,
                    });
                }
                _ => return Err(Fail::Strange),
            }
        }
    }

    /// The next event. An answer that nobody waits for any more is none.
    pub async fn hear(&mut self) -> Result<Event, Fail> {
        loop {
            if let Some((_, event)) = self.events.pop_front() {
                return Ok(event);
            }
            let (_, mut said) = self.next().await?;
            if said["cmd"] == "DISPATCH" {
                return Ok(event(&mut said));
            }
        }
    }

    /// The events with this name that wait: they came before whatever was answered last.
    pub fn waiting(&mut self, name: &str) -> Vec<Value> {
        let all = std::mem::take(&mut self.events);
        let (own, others): (VecDeque<_>, _) =
            all.into_iter().partition(|(_, one)| one.name == name);
        self.events = others;
        own.into_iter().map(|(_, one)| one.data).collect()
    }

    /// Forgets the events that wait and are like this.
    pub fn forget(&mut self, is_old: impl Fn(&str) -> bool) {
        self.events.retain(|(_, event)| !is_old(&event.name));
    }

    /// Asks one thing, and gives the answer to it. What else comes meanwhile waits.
    pub async fn ask(
        &mut self,
        what: &str,
        with: Value,
        event_name: Option<&str>,
        within: Duration,
    ) -> Result<Value, Fail> {
        self.number += 1;
        let nonce = self.number.to_string();
        let mut asked = json!({ "cmd": what, "nonce": nonce, "args": with });
        if let Some(name) = event_name {
            asked["evt"] = name.into();
        }
        self.owed.extend(wire::said(FRAME, &asked));
        let answer = async {
            loop {
                let (size, mut said) = self.next().await?;
                if said["cmd"] == "DISPATCH" {
                    let bytes: usize = self.events.iter().map(|(size, _)| size).sum();
                    if self.events.len() == WAITING || bytes + size > WAITING_BYTES {
                        return Err(Fail::Strange);
                    }
                    self.events.push_back((size, event(&mut said)));
                } else if said["nonce"] == nonce.as_str() {
                    return match said["evt"] == "ERROR" {
                        true => Err(refused(what, &said["data"])),
                        false => Ok(said["data"].take()),
                    };
                }
            }
        };
        timeout(within, answer).await.unwrap_or(Err(Fail::Slow))
    }
}

fn event(said: &mut Value) -> Event {
    Event {
        name: said["evt"].as_str().unwrap_or_default().to_string(),
        data: said["data"].take(),
    }
}

/// The number it says no with. A sign-in says why in words, and has numbers of its own below 0 for that.
fn refused(what: &str, data: &Value) -> Fail {
    let number = data["code"].as_i64().unwrap_or_default();
    if number == 4007 {
        return Fail::Client;
    }
    let says = data["message"].as_str().unwrap_or_default();
    let known = [
        ("access_denied", CANCELLED),
        ("redirect_uri", REDIRECT),
        ("invalid_scope", SCOPE),
    ];
    let known = known
        .iter()
        .find(|(word, _)| what == "AUTHORIZE" && says.contains(word));
    Fail::No(known.map_or(number, |(_, own)| *own))
}

pub const CANCELLED: i64 = -1;
pub const REDIRECT: i64 = -2;
pub const SCOPE: i64 = -3;
