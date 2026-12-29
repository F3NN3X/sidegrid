//! Meld Studio, over its web channel: Qt's, as JSON on a websocket, without a password. It says what there is once and then what of it is
//! another one, and waits after each until it hears that this was read. What it can't say (since when, how fast, what was lost) is left out.
use crate::connection::Connection;
use crate::host::{Context, Run, Source};
use crate::onair::link::{
    self, Desk, Fail, LIMIT, Program, SILENT, Socket, receive, receive_any, send, send_message,
};
use crate::onair::{Air, Which};
use crate::reading::{Command, Reading, Went};
use crate::ticker::every;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use tokio::time::Instant;
use tokio_tungstenite::tungstenite::Message;

mod live;
use live::Live;
#[cfg(test)]
mod tests;

/// The kinds of messages.
const SIGNAL: u8 = 1;
const CHANGES: u8 = 2;
const INIT: u8 = 3;
const IDLE: u8 = 4;
const INVOKE: u8 = 6;
const CONNECT: u8 = 7;
const DISCONNECT: u8 = 8;
const RESPONSE: u8 = 10;

/// The one object it has.
const OBJECT: &str = "meld";
/// What is said of a track that is observed.
const GAIN: &str = "gainUpdated";
/// Who observes, as it is told.
const OBSERVER: &str = "sidegrid";

#[derive(Default)]
pub struct Meld(Arc<Air>);

impl Meld {
    pub(crate) fn new(air: Arc<Air>) -> Self {
        Self(air)
    }
}

impl Source for Meld {
    fn id(&self) -> &'static str {
        "meld"
    }
    fn declares(&self) -> &'static [&'static str] {
        &["meld"]
    }
    fn answers(&self) -> bool {
        true
    }
    fn run<'a>(&'a self, ctx: &'a Context) -> Run<'a> {
        Box::pin(link::keep::<Self>(ctx, &self.0))
    }
}

impl Program for Meld {
    const WHICH: Which = Which::Meld;
    type Greeting = Value;

    async fn greet(socket: &mut Socket, _: &Connection) -> Result<Value, Fail> {
        let hello = json!({ "type": INIT, "id": 1 });
        send(socket, hello).await.map_err(|()| Fail::Lost)?;
        loop {
            let said = receive(socket).await.map_err(|()| Fail::Lost)?;
            if said["type"] == RESPONSE && said["id"] == 1 {
                let object = &said["data"][OBJECT];
                return match object.is_object() {
                    true => Ok(object.clone()),
                    false => Err(Fail::Lost),
                };
            }
        }
    }

    async fn session(
        desk: &mut Desk<'_>,
        socket: &mut Socket,
        mic: Option<&str>,
        object: Value,
    ) -> Result<(), ()> {
        session(desk, socket, mic, object).await
    }

    fn nothing() -> Vec<Reading> {
        Live::default().readings(false, None)
    }
}

/// The number that a method or a signal is called by. Its name stands there alone, or with what it takes: `showScene(QString)`.
fn number_of(all: &Value, name: &str) -> Option<Value> {
    let is_it = |one: &&Value| {
        let own = one[0].as_str().unwrap_or_default();
        own.split('(').next() == Some(name)
    };
    let found = all.as_array()?.iter().find(is_it)?;
    found.get(1).filter(|number| number.is_u64()).cloned()
}

/// When it hasn't said for so long that what was asked for is so, it is connected to again: then it says what everything is.
const SETTLING: Duration = Duration::from_secs(30);

const MIC: &str = "mic";
const RECORD: &str = "record";
const STREAM: &str = "stream";

/// It can only be told to turn something over, and says a moment later that it did. A second press meanwhile would turn it back. So what
/// was asked for is kept until it says so.
#[derive(Default)]
struct Turned(HashMap<&'static str, (bool, Instant)>);

impl Turned {
    /// What comes of turning it over. None: it needn't be. `is`: as Meld Studio said last.
    fn turns(
        &self,
        what: &'static str,
        is: Option<bool>,
        on: Option<bool>,
    ) -> Result<Option<Turn>, &'static str> {
        let asked = self.0.get(what).map(|(to, _)| *to);
        // The microphone is turned back at once: the two follow each other. What goes on air isn't guessed about.
        if asked.is_some() && on.is_some() && what != MIC {
            return Err("Meld Studio hasn't confirmed yet. Nothing was changed.");
        }
        let now = asked.or(is);
        if on.is_some() && now.is_none() {
            return Err("Meld Studio doesn't say whether it is on. Nothing was changed.");
        }
        let to = on.or(now.map(|now| !now));
        Ok((on.is_none() || now != on).then_some(Turn { what, to }))
    }

    /// It was sent.
    fn sent(&mut self, Turn { what, to }: Turn) {
        if let Some(to) = to {
            self.0.insert(what, (to, Instant::now()));
        }
    }

    /// Meld Studio said what these are now.
    fn heard(&mut self, live: &Live, mic: Option<&str>) {
        self.0.retain(|what, (to, _)| {
            let is = match *what {
                MIC => live.muted(mic),
                RECORD => live.recording,
                _ => live.streaming,
            };
            is != Some(*to)
        });
    }

    fn is_late(&self) -> bool {
        self.0.values().any(|(_, at)| at.elapsed() >= SETTLING)
    }
}

/// Something that is turned over, and what it is then when that is known.
struct Turn {
    what: &'static str,
    to: Option<bool>,
}

/// What is sent, and with which numbers.
struct Channel {
    object: Value,
    sent: u64,
}

impl Channel {
    fn has(&self, name: &str) -> bool {
        number_of(&self.object["methods"], name).is_some()
    }

    async fn invoke(&mut self, socket: &mut Socket, name: &str, args: Value) -> Result<(), ()> {
        // One that this Meld Studio doesn't have.
        let Some(method) = number_of(&self.object["methods"], name) else {
            return Ok(());
        };
        self.sent += 1;
        let id = self.sent;
        let call =
            json!({ "type": INVOKE, "object": OBJECT, "method": method, "args": args, "id": id });
        send(socket, call).await
    }

    /// Has it say how far a track's fader is up, or not any more.
    async fn observe(&mut self, socket: &mut Socket, track: &str, is_on: bool) -> Result<(), ()> {
        let Some(signal) = number_of(&self.object["signals"], GAIN) else {
            return Ok(());
        };
        let (kind, name) = match is_on {
            true => (CONNECT, "registerTrackObserver"),
            false => (DISCONNECT, "unregisterTrackObserver"),
        };
        let listen = json!({ "type": kind, "object": OBJECT, "signal": signal });
        send(socket, listen).await?;
        self.invoke(socket, name, json!([OBSERVER, track])).await
    }

    fn is_gain(&self, said: &Value) -> bool {
        let signal = number_of(&self.object["signals"], GAIN);
        said["object"] == OBJECT && signal.is_some_and(|signal| said["signal"] == signal)
    }
}

type Call = (&'static str, Value, Option<Turn>);

/// What is called for a command, and what that turns over. None: it is so already.
fn action(
    command: &Command,
    mic: Option<&str>,
    live: &Live,
    turned: &Turned,
) -> Result<Option<Call>, &'static str> {
    let turn = |what, is, method, args| {
        let turns = turned.turns(what, is, command.on())?;
        Ok(turns.map(|turn| (method, args, Some(turn))))
    };
    Ok(Some(match command.name.as_str() {
        "meld.scene" => {
            let scene = command.with["scene"]
                .as_str()
                .and_then(|name| live.scene(name));
            let scene = scene.ok_or("Meld Studio doesn't have this scene now.")?;
            ("showScene", json!([scene]), None)
        }
        "meld.mic" => {
            let track = live.track(mic);
            let track = track.ok_or("Choose the microphone of Meld Studio under Data sources.")?;
            return turn(MIC, live.muted(mic), "toggleMute", json!([track]));
        }
        "meld.record" => return turn(RECORD, live.recording, "toggleRecord", json!([])),
        "meld.stream" => return turn(STREAM, live.streaming, "toggleStream", json!([])),
        // As long as it can be.
        "meld.replay" => ("sendCommand", json!(["meld.recordClip"]), None),
        "meld.screenshot" => ("sendCommand", json!(["meld.screenshot"]), None),
        _ => return Err("Meld Studio can't do this."),
    }))
}

async fn session(
    desk: &mut Desk<'_>,
    socket: &mut Socket,
    mic: Option<&str>,
    object: Value,
) -> Result<(), ()> {
    let mut live = Live::begin(&object["properties"]);
    let mut channel = Channel { object, sent: 1 };
    let idle = || json!({ "type": IDLE });
    send(socket, idle()).await?;
    desk.publish(live.readings(true, mic));
    let mut tick = every(Duration::from_secs(1));
    let mut last = Instant::now();
    let mut probe = last;
    let mut observed: Option<String> = None;
    let mut turned = Turned::default();
    loop {
        tokio::select! {
            Some(asked) = desk.asked() => {
                let went: Went = match action(&asked.command, mic, &live, &turned) {
                    Ok(None) => Ok(()),
                    Ok(Some((method, args, turn))) if channel.has(method) => {
                        channel.invoke(socket, method, args).await?;
                        turn.into_iter().for_each(|turn| turned.sent(turn));
                        Ok(())
                    }
                    Ok(Some(_)) => Err("This version of Meld Studio can't do this.".into()),
                    Err(why) => Err(why.into()),
                };
                asked.answer(went);
            }
            _ = tick.tick() => {
                if last.elapsed() >= SILENT || turned.is_late() {
                    return Err(());
                }
                if probe.elapsed() >= LIMIT {
                    send_message(socket, Message::Ping(Default::default())).await?;
                    probe = Instant::now();
                }
                let looked = desk.ctx.wanted("meld.level");
                let track = live.track(mic).filter(|_| looked).map(str::to_string);
                if track != observed {
                    if let Some(before) = observed.take() {
                        channel.observe(socket, &before, false).await?;
                    }
                    live.level = None;
                    if let Some(track) = &track {
                        channel.observe(socket, track, true).await?;
                    }
                    observed = track;
                }
                desk.publish(live.readings(true, mic));
            }
            said = receive_any(socket) => {
                let said = said?;
                last = Instant::now();
                let Some(said) = said else { continue };
                if said["type"] == CHANGES {
                    for change in said["data"].as_array().into_iter().flatten() {
                        if change["object"] == OBJECT {
                            live.change(&change["properties"]);
                        }
                    }
                    turned.heard(&live, mic);
                    send(socket, idle()).await?;
                    desk.publish(live.readings(true, mic));
                } else if said["type"] == SIGNAL && channel.is_gain(&said) {
                    // Kept until the next second, not sent on as they come.
                    live.gain(&said["args"], observed.as_deref());
                    turned.heard(&live, mic);
                }
            }
        }
    }
}
