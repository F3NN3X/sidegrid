//! OBS websocket v5. Only a live, identified session may consume commands. A request
//! belongs to one socket; neither the request nor a pending reply survives reconnect.
use crate::connection::{Connection, Secret};
use crate::host::{Context, Run, Source};
use crate::onair::link::{self, Desk, Fail, LIMIT, Program, SILENT, Socket, receive, send};
use crate::onair::{Air, Which};
use crate::reading::{Command, Reading, finite};
use crate::ticker::every;
use base64::prelude::*;
use futures_util::StreamExt;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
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

fn auth(password: &str, salt: &str, challenge: &str) -> String {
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
    let mut d = json!({"requestType":kind,"requestId":kind});
    if !data.is_null() {
        d["requestData"] = data;
    }
    send(socket, json!({"op":6,"d":d})).await
}

fn action(cmd: &Command, mic: Option<&str>, live: &Live) -> Option<(&'static str, Value)> {
    Some(match cmd.name.as_str() {
        "obs.mic" => ("ToggleInputMute", json!({"inputName":mic?})),
        "obs.scene" => (
            "SetCurrentProgramScene",
            live.scene(cmd.with["scene"].as_str()?)?,
        ),
        "obs.replay" => ("SaveReplayBuffer", Value::Null),
        "obs.stream" => ("ToggleStream", Value::Null),
        "obs.record" => ("ToggleRecord", Value::Null),
        "obs.pause" => ("ToggleRecordPause", Value::Null),
        _ => return None,
    })
}

async fn session(desk: &mut Desk<'_>, socket: &mut Socket, mic: Option<&str>) -> Result<(), ()> {
    let mut live = Live::default();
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
    desk.publish(live.readings(true));
    let mut tick = every(Duration::from_secs(1));
    let mut last = Instant::now();
    let mut probe = last;
    let mut meters = false;
    loop {
        tokio::select! {
            Some(command) = desk.command() => {
                if let Some((kind, data)) = action(&command, mic, &live) {
                    request(socket, kind, data).await?;
                }
            }
            _ = tick.tick() => {
                if last.elapsed() >= SILENT {
                    return Err(());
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
                match msg["op"].as_u64() {
                    // Kept until the next second, not sent on as they come.
                    Some(5) if d["eventType"] == "InputVolumeMeters" => {
                        live.meter(&d["eventData"]["inputs"], mic.unwrap_or_default());
                        continue;
                    }
                    Some(5) => event(socket, &mut live, mic, d).await?,
                    Some(7) if d["requestStatus"]["result"] == true => live.reply(d),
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
