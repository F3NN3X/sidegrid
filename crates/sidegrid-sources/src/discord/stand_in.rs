//! Discord's pipe as its documents have it, for the tests. It shows that both sides here read them in the same way, and not that Discord
//! does. Everybody in it is made up.
use super::wire::{self, CLOSE, FRAME, HANDSHAKE, PING, PONG};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::windows::named_pipe::{NamedPipeServer, ServerOptions};
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};

pub const ME: &str = "1";
pub const CLIENT: &str = "4242";
pub const SERVER: &str = "Example server";

#[derive(Default)]
pub struct World {
    /// The tokens it takes.
    pub tokens: Vec<String>,
    /// Who is in each channel, by their ids.
    pub channels: BTreeMap<String, Vec<String>>,
    pub now: Option<String>,
    pub sound: (bool, bool),
    /// It takes a change of the sound, and doesn't do it.
    pub is_deaf_to_us: bool,
    /// Just before it does a change of the sound it says how it was, as for a change of something else. That it is done is only answered.
    pub is_behind: bool,
    /// This command is never answered.
    pub is_silent: Option<&'static str>,
    /// This one is refused.
    pub refuses: Option<&'static str>,
    /// Somebody comes into the channel with this id right after the one who asks for it was told who is there.
    pub comes: Option<(String, String)>,
    /// Every command that came, with its event.
    pub asked: Vec<String>,
    /// How often a program was greeted, and how many are there now.
    pub greeted: usize,
    pub here: usize,
    pub subscribed: Vec<(String, Value)>,
    pub says: Option<UnboundedSender<Vec<u8>>>,
}

#[derive(Clone)]
pub struct StandIn {
    pub place: String,
    world: Arc<Mutex<World>>,
}

pub fn person(id: &str) -> Value {
    json!({ "nick": format!("Person {id}"), "volume": 100, "mute": false,
        "user": { "id": id, "username": format!("person-{id}"), "bot": false },
        "voice_state": { "mute": false, "deaf": false, "self_mute": false, "self_deaf": false, "suppress": false } })
}

impl World {
    fn channel(&self, id: &str) -> Value {
        let people = self.channels.get(id).into_iter().flatten();
        json!({ "id": id, "guild_id": "7", "name": format!("Channel {id}"), "type": 2,
            "voice_states": people.map(|id| person(id)).collect::<Vec<_>>() })
    }

    fn sound(&self) -> Value {
        json!({ "mute": self.sound.0, "deaf": self.sound.1, "mode": { "type": "VOICE_ACTIVITY" } })
    }

    /// Says it, when it was asked to: for this channel, or of the user.
    pub fn say(&self, event: &str, channel: Option<&str>, data: Value) {
        let with = channel.map_or_else(|| json!({}), |id| json!({ "channel_id": id }));
        if self.subscribed.contains(&(event.to_string(), with)) {
            let said = json!({ "cmd": "DISPATCH", "evt": event, "nonce": null, "data": data });
            self.send(wire::said(FRAME, &said));
        }
    }

    pub fn send(&self, frame: Vec<u8>) {
        if let Some(says) = &self.says {
            let _ = says.send(frame);
        }
    }

    /// The user goes to this channel, or leaves.
    pub fn go(&mut self, to: Option<&str>) {
        if let Some(old) = self.now.take() {
            if let Some(people) = self.channels.get_mut(&old) {
                people.retain(|id| id != ME);
            }
            self.say("VOICE_STATE_DELETE", Some(&old), person(ME));
        }
        self.now = to.map(str::to_string);
        if let Some(to) = to {
            self.channels.entry(to.into()).or_default().push(ME.into());
        }
        let data = json!({ "channel_id": to, "guild_id": to.map(|_| "7") });
        self.say("VOICE_CHANNEL_SELECT", None, data);
    }

    fn answer(&mut self, asked: &Value) -> Result<Value, (i64, &'static str)> {
        let what = asked["cmd"].as_str().unwrap_or_default();
        let (with, event) = (&asked["args"], asked["evt"].as_str());
        self.asked
            .push(format!("{what} {}", event.unwrap_or_default()));
        if self.refuses == Some(what) {
            return Err((4003, "Invalid guild"));
        }
        match what {
            "AUTHENTICATE" => {
                let token = with["access_token"].as_str().unwrap_or_default();
                let is_one = self.tokens.iter().any(|own| own == token);
                let me = json!({ "user": { "id": ME }, "scopes": [] });
                is_one.then_some(me).ok_or((4009, "Invalid token"))
            }
            "AUTHORIZE" => Ok(json!({ "code": "the-code" })),
            "SUBSCRIBE" => {
                self.subscribed
                    .push((event.unwrap_or_default().into(), with.clone()));
                Ok(json!({ "evt": event }))
            }
            "UNSUBSCRIBE" => {
                let old = (event.unwrap_or_default().to_string(), with.clone());
                self.subscribed.retain(|own| *own != old);
                Ok(json!({ "evt": event }))
            }
            "GET_VOICE_SETTINGS" => Ok(self.sound()),
            "SET_VOICE_SETTINGS" => {
                assert_eq!(
                    with.as_object().map(|with| with.len()),
                    Some(1),
                    "only one field"
                );
                if self.is_behind {
                    self.say("VOICE_SETTINGS_UPDATE", None, self.sound());
                }
                if !self.is_deaf_to_us {
                    self.sound.0 = with["mute"].as_bool().unwrap_or(self.sound.0);
                    self.sound.1 = with["deaf"].as_bool().unwrap_or(self.sound.1);
                }
                if !self.is_behind {
                    self.say("VOICE_SETTINGS_UPDATE", None, self.sound());
                }
                Ok(self.sound())
            }
            "GET_SELECTED_VOICE_CHANNEL" => {
                Ok(self.now.as_ref().map_or(Value::Null, |id| self.channel(id)))
            }
            "SELECT_VOICE_CHANNEL" => {
                let to = with["channel_id"].as_str().map(str::to_string);
                if to.is_some() && self.now.is_some() && with["force"] != true {
                    return Err((5003, "Select voice force required"));
                }
                self.go(to.as_deref());
                Ok(to.map_or(Value::Null, |id| self.channel(&id)))
            }
            "GET_CHANNEL" => {
                let id = with["channel_id"].as_str().unwrap_or_default().to_string();
                Ok(self.channel(&id))
            }
            "GET_GUILDS" => Ok(json!({ "guilds": [{ "id": "7", "name": SERVER }] })),
            "GET_CHANNELS" => {
                let voice = self.channels.keys().map(|id| self.channel(id));
                let text = json!({ "id": "99", "name": "Words", "type": 0 });
                Ok(json!({ "channels": voice.chain([text]).collect::<Vec<_>>() }))
            }
            "GET_GUILD" => Ok(json!({ "id": "7", "name": SERVER })),
            _ => Err((4002, "Invalid command")),
        }
    }

    fn take(&mut self, what: u32, body: &[u8]) {
        let said: Value = serde_json::from_slice(body).unwrap_or_default();
        match what {
            HANDSHAKE if said["client_id"] != CLIENT => {
                let why = json!({ "code": 4000, "message": "Invalid Client ID" });
                self.send(wire::said(CLOSE, &why));
            }
            HANDSHAKE => {
                self.greeted += 1;
                let ready = json!({ "cmd": "DISPATCH", "evt": "READY", "data": { "v": 1 } });
                self.send(wire::said(FRAME, &ready));
                self.send(wire::frame(PING, b"still there"));
            }
            FRAME => {
                let (cmd, nonce) = (&said["cmd"], &said["nonce"]);
                let answer = self.answer(&said);
                if self.is_silent.is_some_and(|silent| cmd == silent) {
                    return;
                }
                let answer = match answer {
                    Ok(data) => json!({ "cmd": cmd, "nonce": nonce, "evt": null, "data": data }),
                    Err((code, why)) => {
                        let data = json!({ "code": code, "message": why });
                        json!({ "cmd": cmd, "nonce": nonce, "evt": "ERROR", "data": data })
                    }
                };
                self.send(wire::said(FRAME, &answer));
                let asked = said["args"]["channel_id"].as_str();
                if cmd == "GET_CHANNEL"
                    && let Some((channel, who)) = self.comes.take_if(|(id, _)| Some(&**id) == asked)
                {
                    self.say("VOICE_STATE_CREATE", Some(&channel), person(&who));
                }
            }
            PONG => self.asked.push("PONG".into()),
            _ => {}
        }
    }
}

impl StandIn {
    pub fn open(world: World) -> Self {
        static NUMBER: AtomicU32 = AtomicU32::new(0);
        let number = NUMBER.fetch_add(1, Ordering::Relaxed);
        let place = format!("sidegrid-test-{}-{number}", std::process::id());
        let stand_in = Self {
            place,
            world: Arc::new(Mutex::new(world)),
        };
        let own = stand_in.clone();
        // The second of the names: the first Discord isn't there.
        let name = format!(r"\\.\pipe\{}-1", stand_in.place);
        let mut pipe = ServerOptions::new().create(&name).expect("a pipe");
        tokio::spawn(async move {
            loop {
                pipe.connect().await.expect("a program");
                let next = ServerOptions::new().create(&name).expect("another");
                let this = std::mem::replace(&mut pipe, next);
                tokio::spawn(own.clone().speak(this));
            }
        });
        stand_in
    }

    pub fn world(&self) -> MutexGuard<'_, World> {
        self.world.lock().unwrap_or_else(PoisonError::into_inner)
    }

    async fn speak(self, mut pipe: NamedPipeServer) {
        let (says, mut said) = unbounded_channel();
        {
            let mut world = self.world();
            world.says = Some(says);
            world.subscribed.clear();
            world.here += 1;
        }
        let mut came = Vec::new();
        loop {
            tokio::select! {
                Some(frame) = said.recv() => {
                    if pipe.write_all(&frame).await.is_err() {
                        break;
                    }
                }
                read = pipe.read_buf(&mut came) => {
                    if !matches!(read, Ok(1..)) {
                        break;
                    }
                    while let Ok(Some((what, body))) = wire::take(&mut came) {
                        self.world().take(what, &body);
                    }
                }
                else => break,
            }
        }
        self.world().here -= 1;
    }
}
