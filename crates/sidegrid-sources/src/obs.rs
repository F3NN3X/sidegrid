//! OBS websocket v5. Only a live, identified session may consume commands. A request
//! belongs to one socket; neither the request nor a pending reply survives reconnect.
use crate::{
    Command, Connection, Context, Reading, Run, Secret, Source, State, finite,
    net::{Reach, may_reach, pace},
    ticker::every,
};
use base64::prelude::*;
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::time::Duration;
use tokio::{
    net::TcpStream,
    time::{Instant, timeout},
};
use tokio_tungstenite::{
    WebSocketStream, client_async_with_config,
    tungstenite::{Message, protocol::WebSocketConfig},
};

mod live;
use live::Live;
#[cfg(test)]
mod tests;

const LIMIT: Duration = Duration::from_secs(4);
#[cfg(not(test))]
const RETRY: Duration = Duration::from_secs(30);
#[cfg(test)]
const RETRY: Duration = Duration::from_millis(300);
/// What OBS closes the socket with when the password is wrong.
const AUTHENTICATION_FAILED: u16 = 4009;
type Socket = WebSocketStream<TcpStream>;
/// General, scenes, inputs and outputs.
const EVENTS: u32 = 1 | 4 | 8 | 64;
/// The audio meters come many times a second, so they are asked for only while somebody looks.
const METERS: u32 = 1 << 16;

#[derive(Default)]
pub struct Obs;
impl Source for Obs {
    fn id(&self) -> &'static str {
        "obs"
    }
    fn declares(&self) -> &'static [&'static str] {
        &["obs"]
    }
    fn run<'a>(&'a self, ctx: &'a Context) -> Run<'a> {
        Box::pin(async move {
            loop {
                let saved = ctx.connections().into_iter().next();
                let changed = async {
                    loop {
                        ctx.changed().await;
                        if ctx.connections().first() != saved.as_ref() {
                            break;
                        }
                    }
                };
                tokio::select! {
                    biased;
                    () = ctx.stopped() => return Ok(()),
                    () = changed => continue,
                    () = run(ctx, saved.as_ref()) => {}
                }
            }
        })
    }
}

const AWAY: &str = "OBS doesn't answer. It may not be running, or its websocket server is off.";

/// Asks once whether OBS lets this one in.
pub(crate) async fn attempt(connection: &Connection) -> Result<(), String> {
    pace::turn(&address_of(connection)).await;
    match timeout(LIMIT, connect(connection)).await {
        Ok(Ok(mut socket)) => {
            let _ = timeout(LIMIT, socket.close(None)).await;
            Ok(())
        }
        Ok(Err(Fail::Stays(why))) => Err(why.into()),
        Ok(Err(Fail::Lost)) | Err(_) => Err(AWAY.into()),
    }
}

async fn run(ctx: &Context, saved: Option<&Connection>) {
    let tell = |state| {
        if let Some(saved) = saved {
            ctx.connection(&saved.id, state);
        }
    };
    let stopped = |say: &str| State::Stopped {
        code: "obs".to_owned(),
        say: say.to_owned(),
    };
    Live::default().publish(ctx, false);
    ctx.state(State::Ok { note: None });
    let mut beat = every(Duration::from_secs(5));
    // Drain commands even during the handshake. A delayed toggle could go on air.
    let ready = async {
        let Some(config) = saved else {
            return std::future::pending().await;
        };
        // Saved over and over it would be asked each time.
        pace::turn(&address_of(config)).await;
        timeout(LIMIT, connect(config))
            .await
            .unwrap_or(Err(Fail::Lost))
    };
    tokio::pin!(ready);
    let result = loop {
        tokio::select! {
            biased;
            _ = ctx.command() => {},
            result = &mut ready => break result,
            _ = beat.tick() => ctx.fresh(),
        }
    };
    // A wrong password or address is not tried again until the connection changes; a lost one is, later.
    let mut stays = false;
    match result {
        Ok(mut socket) => {
            let mic = saved.and_then(|c| c.text("mic")).filter(|s| !s.is_empty());
            tell(State::Ok { note: None });
            let _ = session(ctx, &mut socket, mic).await;
            Live::default().publish(ctx, false);
            ctx.state(State::Ok { note: None });
            tell(stopped(AWAY));
        }
        Err(Fail::Stays(reason)) => {
            stays = true;
            ctx.state(stopped(reason));
            tell(stopped(reason));
        }
        Err(Fail::Lost) => tell(stopped(AWAY)),
    }
    let wait = async {
        if stays {
            std::future::pending::<()>().await;
        } else {
            tokio::time::sleep(RETRY).await;
        }
    };
    tokio::pin!(wait);
    loop {
        tokio::select! {
            _ = ctx.command() => {},
            _ = beat.tick() => ctx.fresh(),
            _ = &mut wait => return,
        }
    }
}

fn auth(password: &str, salt: &str, challenge: &str) -> String {
    let hash = |s: String| BASE64_STANDARD.encode(Sha256::digest(s.as_bytes()));
    hash(format!("{}{challenge}", hash(format!("{password}{salt}"))))
}

/// Why there is no connection.
enum Fail {
    /// What trying again cannot mend: it is said as it is, and left until the connection changes.
    Stays(&'static str),
    /// OBS is not running, or the connection was lost on the way.
    Lost,
}

/// The address to open: a saved one is `http://`, which is taken as `ws://`; `ws://` is allowed too.
/// `https://` and `wss://` are refused: this client has no TLS.
fn socket_url(address: &str) -> Result<url::Url, &'static str> {
    let invalid = "Check the OBS websocket address.";
    let mut url = url::Url::parse(address).map_err(|_| invalid)?;
    match url.scheme() {
        "ws" => {}
        "http" => url.set_scheme("ws").map_err(|()| invalid)?,
        "https" | "wss" => return Err("OBS needs an http:// or ws:// address."),
        _ => return Err(invalid),
    }
    if !url.username().is_empty() || url.password().is_some() || url.fragment().is_some() {
        return Err(invalid);
    }
    Ok(url)
}

fn address_of(config: &Connection) -> String {
    let address = config.address.as_ref();
    let address = address.map_or("ws://127.0.0.1:4455", Secret::expose);
    address.trim_end_matches('/').to_string()
}

async fn connect(config: &Connection) -> Result<Socket, Fail> {
    let invalid = Fail::Stays("Check the OBS websocket address.");
    let url = socket_url(&address_of(config)).map_err(Fail::Stays)?;
    // A local OBS socket is the exception to HTTP's loopback rule. Pin the
    // checked addresses by connecting to them directly, including for LAN hosts.
    let host = url.host_str().ok_or(Fail::Lost)?.trim_matches(['[', ']']);
    let port = url.port_or_known_default().ok_or(Fail::Lost)?;
    let addresses: Vec<_> = tokio::net::lookup_host((host, port))
        .await
        .map_err(|_| Fail::Lost)?
        .collect();
    if addresses.is_empty()
        || addresses
            .iter()
            .any(|a| !a.ip().is_loopback() && !may_reach(a.ip(), Reach::Typed))
    {
        return Err(invalid);
    }
    let tcp = TcpStream::connect(&addresses[..])
        .await
        .map_err(|_| Fail::Lost)?;
    let limits = WebSocketConfig::default()
        .max_message_size(Some(1 << 20))
        .max_frame_size(Some(1 << 20));
    let (mut socket, _) = client_async_with_config(url.as_str(), tcp, Some(limits))
        .await
        .map_err(|_| Fail::Lost)?;
    let hello = receive(&mut socket).await.map_err(|_| Fail::Lost)?;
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
    send(&mut socket, json!({"op":1,"d":identify}))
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
    Ok(socket)
}

async fn send(socket: &mut Socket, value: Value) -> Result<(), ()> {
    timeout(LIMIT, socket.send(Message::text(value.to_string())))
        .await
        .map_err(|_| ())?
        .map_err(|_| ())
}
async fn receive(socket: &mut Socket) -> Result<Value, ()> {
    loop {
        match socket.next().await.ok_or(())?.map_err(|_| ())? {
            Message::Text(text) => return serde_json::from_str(&text).map_err(|_| ()),
            Message::Ping(_) | Message::Pong(_) => continue,
            _ => return Err(()),
        }
    }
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

async fn session(ctx: &Context, socket: &mut Socket, mic: Option<&str>) -> Result<(), ()> {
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
    ctx.state(State::Ok { note: None });
    live.publish(ctx, true);
    let mut tick = every(Duration::from_secs(1));
    let mut last = Instant::now();
    let mut probe = last;
    let mut meters = false;
    loop {
        tokio::select! {
            Some(command) = ctx.command() => {
                if let Some((kind, data)) = action(&command, mic, &live) {
                    request(socket, kind, data).await?;
                }
            }
            _ = tick.tick() => {
                if last.elapsed() >= Duration::from_secs(10) {
                    return Err(());
                }
                if probe.elapsed() >= LIMIT {
                    request(socket, "GetVersion", Value::Null).await?;
                    probe = Instant::now();
                }
                if live.streaming == Some(true) && (ctx.wanted("obs.bitrate") || ctx.wanted("obs.dropped")) {
                    request(socket, "GetStreamStatus", Value::Null).await?;
                } else {
                    live.clear_speed();
                }
                if live.active() && ctx.wanted("obs.fps") {
                    request(socket, "GetStats", Value::Null).await?;
                } else {
                    live.fps = Value::Null;
                }
                let looked = mic.is_some() && ctx.wanted("obs.level");
                if looked != meters {
                    meters = looked;
                    let events = if meters { EVENTS | METERS } else { EVENTS };
                    send(socket, json!({"op":3,"d":{"eventSubscriptions":events}})).await?;
                }
                live.level = live.heard.take();
                live.publish(ctx, true);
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
                        ctx.log("OBS declined a request.");
                        continue;
                    }
                    _ => continue,
                }
                live.publish(ctx, true);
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
