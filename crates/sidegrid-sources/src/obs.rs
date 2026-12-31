//! OBS websocket v5. Only a live, identified session may consume commands. A request
//! belongs to one socket; neither the request nor a pending reply survives reconnect.
use crate::connection::{Connection, Secret};
use crate::host::{Context, Run, Source};
use crate::onair::link::{self, Desk, Fail, LIMIT, Program, SILENT, Socket, receive, send};
use crate::onair::{Air, Which};
use crate::reading::{Asked, Command, Reading, Went, finite};
use crate::ticker::every;
use base64::prelude::*;
use futures_util::StreamExt;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use tokio::time::Instant;
use tokio_tungstenite::tungstenite::Message;

mod live;
use live::Live;
#[cfg(test)]
mod tests;

/// What OBS closes the socket with when the password is wrong.
const AUTHENTICATION_FAILED: u16 = 4009;
/// What OBS answers while it starts, or changes its scene collection.
const NOT_READY: u32 = 207;
/// General, scenes, inputs and outputs.
const EVENTS: u32 = 1 | 4 | 8 | 64;
/// The audio meters come many times a second, so they are asked for only while somebody looks.
const METERS: u32 = 1 << 16;

#[derive(Default)]
pub struct Obs(Arc<Air>);

impl Obs {
    pub(crate) fn new(air: Arc<Air>) -> Self {
        Self(air)
    }
}

impl Source for Obs {
    fn id(&self) -> &'static str {
        "obs"
    }
    fn declares(&self) -> &'static [&'static str] {
        &["obs"]
    }
    fn answers(&self) -> bool {
        true
    }
    fn run<'a>(&'a self, ctx: &'a Context) -> Run<'a> {
        Box::pin(link::keep::<Self>(ctx, &self.0))
    }
}

impl Program for Obs {
    const WHICH: Which = Which::Obs;
    type Greeting = ();

    async fn greet(socket: &mut Socket, config: &Connection) -> Result<(), Fail> {
        greet(socket, config).await
    }

    async fn session(
        desk: &mut Desk<'_>,
        socket: &mut Socket,
        mic: Option<&str>,
        (): (),
    ) -> Result<(), ()> {
        session(desk, socket, mic).await
    }

    fn nothing() -> Vec<Reading> {
        Live::default().readings(false)
    }
}

/// How OBS wants to hear that somebody knows the password, and Streamer.bot too: it is never sent itself.
pub(crate) fn auth(password: &str, salt: &str, challenge: &str) -> String {
    let hash = |s: String| BASE64_STANDARD.encode(Sha256::digest(s.as_bytes()));
    hash(format!("{}{challenge}", hash(format!("{password}{salt}"))))
}

async fn greet(socket: &mut Socket, config: &Connection) -> Result<(), Fail> {
    let hello = receive(socket).await.map_err(|_| Fail::Lost)?;
    if hello["op"] != 0 {
        return Err(Fail::Lost);
    }
    let mut identify = json!({"rpcVersion":1,"eventSubscriptions":EVENTS});
    let challenge = &hello["d"]["authentication"];
    if !challenge.is_null() {
        let password = config.secrets.get("password").map_or("", Secret::expose);
        identify["authentication"] = json!(auth(
            password,
            challenge["salt"].as_str().ok_or(Fail::Lost)?,
            challenge["challenge"].as_str().ok_or(Fail::Lost)?
        ));
    }
    send(socket, json!({"op":1,"d":identify}))
        .await
        .map_err(|_| Fail::Lost)?;
    let identified: Value = loop {
        match socket.next().await {
            Some(Ok(Message::Text(text))) => {
                break serde_json::from_str(&text).map_err(|_| Fail::Lost)?;
            }
            Some(Ok(Message::Ping(_) | Message::Pong(_))) => {}
            Some(Ok(Message::Close(Some(frame))))
                if u16::from(frame.code) == AUTHENTICATION_FAILED =>
            {
                return Err(Fail::Stays("Check the OBS websocket password."));
            }
            _ => return Err(Fail::Lost),
        }
    };
    if identified["op"] != 2 {
        return Err(Fail::Lost);
    }
    Ok(())
}

async fn request(socket: &mut Socket, kind: &str, data: Value) -> Result<(), ()> {
    request_as(socket, kind, kind, data).await
}

/// The same with a name of its own, by which its answer is known.
async fn request_as(socket: &mut Socket, id: &str, kind: &str, data: Value) -> Result<(), ()> {
    let mut d = json!({"requestType":kind,"requestId":id});
    if !data.is_null() {
        d["requestData"] = data;
    }
    send(socket, json!({"op":6,"d":d})).await
}

/// What is sent for a command. What it is already is sent too: what OBS said last can be old, and it answers that it is so.
fn action(
    cmd: &Command,
    mic: Option<&str>,
    live: &Live,
) -> Result<(&'static str, Value), &'static str> {
    // To the other way, to on, and to off.
    let turn = |[other, on, off]: [&'static str; 3]| match cmd.on() {
        Some(true) => (on, Value::Null),
        Some(false) => (off, Value::Null),
        None => (other, Value::Null),
    };
    Ok(match cmd.name.as_str() {
        "obs.mic" => {
            let name = mic.ok_or("Choose the microphone of OBS under Data sources.")?;
            match cmd.on() {
                Some(on) => ("SetInputMute", json!({"inputName":name,"inputMuted":on})),
                None => ("ToggleInputMute", json!({"inputName":name})),
            }
        }
        "obs.scene" => {
            let scene = cmd.with["scene"].as_str().and_then(|name| live.scene(name));
            let scene = scene.ok_or("OBS doesn't have this scene now.")?;
            ("SetCurrentProgramScene", scene)
        }
        "obs.replay" => ("SaveReplayBuffer", Value::Null),
        "obs.stream" => turn(["ToggleStream", STARTS, STOPS]),
        "obs.record" => turn(["ToggleRecord", "StartRecord", "StopRecord"]),
        "obs.pause" => turn(["ToggleRecordPause", "PauseRecord", "ResumeRecord"]),
        _ => return Err("OBS can't do this."),
    })
}

const STARTS: &str = "StartStream";
const STOPS: &str = "StopStream";
/// A stream that OBS said it starts, and that isn't live yet, can still become so for this long. OBS calls it not running until then.
const CONNECTING: Duration = Duration::from_secs(30);

/// How what was asked went, by the answer to it. `is_starting`: a stream that isn't live yet can still be on its way.
fn went(kind: &str, status: &Value, is_starting: bool) -> Went {
    if status["result"] == true {
        return Ok(());
    }
    match (kind, status["code"].as_u64()) {
        (STOPS, Some(501)) if is_starting => {
            Err("OBS is still starting the stream. Stop it once it's live.".into())
        }
        // It was so already: running, not running, paused or not paused. What isn't recorded isn't paused either.
        (STARTS | "StartRecord", Some(500))
        | (STOPS | "StopRecord", Some(501))
        | ("PauseRecord", Some(502))
        | ("ResumeRecord", Some(501 | 503)) => Ok(()),
        ("PauseRecord", Some(501)) => Err("OBS isn't recording.".into()),
        _ => Err("OBS refused this.".into()),
    }
}

/// Asks how all of it is now.
async fn ask_all(socket: &mut Socket, mic: Option<&str>) -> Result<(), ()> {
    for kind in [
        "GetStreamStatus",
        "GetRecordStatus",
        "GetSceneList",
        "GetReplayBufferStatus",
    ] {
        request(socket, kind, Value::Null).await?;
    }
    if let Some(name) = mic {
        request(socket, "GetInputMute", json!({"inputName":name})).await?;
    }
    Ok(())
}

async fn session(desk: &mut Desk<'_>, socket: &mut Socket, mic: Option<&str>) -> Result<(), ()> {
    let mut live = Live::default();
    ask_all(socket, mic).await?;
    let mut is_early = false;
    desk.publish(live.readings(true));
    let mut tick = every(Duration::from_secs(1));
    let mut last = Instant::now();
    let mut probe = last;
    let mut meters = false;
    // Who waits to hear how it went, by the name of the request.
    let mut waiting: HashMap<String, (Asked, &'static str, Instant)> = HashMap::new();
    let mut starting: Option<Instant> = None;
    let mut asks = 0_u64;
    loop {
        tokio::select! {
            Some(asked) = desk.asked() => match action(&asked.command, mic, &live) {
                Ok((kind, data)) => {
                    asks += 1;
                    let id = format!("do-{asks}");
                    request_as(socket, &id, kind, data).await?;
                    waiting.insert(id, (asked, kind, Instant::now()));
                }
                Err(why) => asked.answer(Err(why.into())),
            },
            _ = tick.tick() => {
                if last.elapsed() >= SILENT {
                    return Err(());
                }
                waiting.retain(|_, (_, _, at)| at.elapsed() < SILENT);
                if std::mem::take(&mut is_early) {
                    ask_all(socket, mic).await?;
                }
                if probe.elapsed() >= LIMIT {
                    request(socket, "GetVersion", Value::Null).await?;
                    probe = Instant::now();
                }
                if live.streaming == Some(true) && (desk.wanted("bitrate") || desk.wanted("dropped")) {
                    request(socket, "GetStreamStatus", Value::Null).await?;
                } else {
                    live.clear_speed();
                }
                if live.active() && desk.wanted("fps") {
                    request(socket, "GetStats", Value::Null).await?;
                } else {
                    live.fps = Value::Null;
                }
                let looked = mic.is_some() && desk.wanted("level");
                if looked != meters {
                    meters = looked;
                    let events = if meters { EVENTS | METERS } else { EVENTS };
                    send(socket, json!({"op":3,"d":{"eventSubscriptions":events}})).await?;
                }
                live.level = live.heard.take();
                desk.publish(live.readings(true));
            }
            msg = receive(socket) => {
                let msg = msg?;
                last = Instant::now();
                let d = &msg["d"];
                let id = d["requestId"].as_str().filter(|_| msg["op"] == 7);
                if let Some((asked, kind, _)) = id.and_then(|id| waiting.remove(id)) {
                    let status = &d["requestStatus"];
                    let is_starting = starting.is_some_and(|at| at.elapsed() < CONNECTING);
                    if status["result"] == true && matches!(kind, STARTS | STOPS) {
                        starting = (kind == STARTS).then(Instant::now);
                    }
                    asked.answer(went(kind, status, is_starting));
                }
                match msg["op"].as_u64() {
                    // Kept until the next second, not sent on as they come.
                    Some(5) if d["eventType"] == "InputVolumeMeters" => {
                        live.meter(&d["eventData"]["inputs"], mic.unwrap_or_default());
                        continue;
                    }
                    Some(5) => {
                        event(socket, &mut live, mic, d).await?;
                        let state = d["eventData"]["outputState"].as_str().unwrap_or_default();
                        if d["eventType"] == "StreamStateChanged" {
                            // Also one that a toggle, a hotkey or somebody at OBS starts.
                            if state.ends_with("_STARTING") {
                                starting = Some(Instant::now());
                            } else if ["_STARTED", "_STOPPED"].iter().any(|end| state.ends_with(end)) {
                                starting = None;
                            }
                        }
                    }
                    Some(7) if d["requestStatus"]["result"] == true => live.reply(d),
                    // It lets others in before its scenes are there, and tells nobody when they are.
                    Some(7) if d["requestStatus"]["code"] == NOT_READY => {
                        is_early = true;
                        continue;
                    }
                    // An OBS with no replay buffer says so by refusing this.
                    Some(7) if d["requestId"] == "GetReplayBufferStatus" => continue,
                    Some(7) => {
                        desk.ctx.log("OBS declined a request.");
                        continue;
                    }
                    _ => continue,
                }
                desk.publish(live.readings(true));
            }
        }
    }
}

async fn event(
    socket: &mut Socket,
    live: &mut Live,
    mic: Option<&str>,
    d: &Value,
) -> Result<(), ()> {
    let data = &d["eventData"];
    match d["eventType"].as_str() {
        Some(
            "SceneCreated"
            | "SceneRemoved"
            | "SceneNameChanged"
            | "SceneListChanged"
            | "CurrentProgramSceneChanged"
            | "CurrentSceneCollectionChanged",
        ) => request(socket, "GetSceneList", Value::Null).await?,
        Some("StreamStateChanged") => {
            // While it tries to connect again OBS may call it not active. A key that says "Go live" then would end the stream.
            let state = data["outputState"].as_str().unwrap_or_default();
            if !state.ends_with("_RECONNECTING") {
                live.output(true, data);
            }
            if live.streaming == Some(true) {
                request(socket, "GetStreamStatus", Value::Null).await?;
            }
        }
        Some("RecordStateChanged") => {
            // OBS calls a paused recording not active; its status says what is true.
            let state = data["outputState"].as_str().unwrap_or_default();
            if !state.ends_with("_PAUSED") {
                live.output(false, data);
            }
            if live.recording == Some(true) {
                request(socket, "GetRecordStatus", Value::Null).await?;
            }
        }
        Some("ReplayBufferStateChanged") => live.buffer = data["outputActive"].clone(),
        Some("InputMuteStateChanged") if mic.is_some() && data["inputName"].as_str() == mic => {
            live.muted = data["inputMuted"].clone()
        }
        Some("InputCreated" | "InputRemoved" | "InputNameChanged") if mic.is_some() => {
            live.muted = Value::Null;
            request(socket, "GetInputMute", json!({"inputName":mic})).await?;
        }
        _ => {}
    }
    Ok(())
}
