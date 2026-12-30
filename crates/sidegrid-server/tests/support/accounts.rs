//! In the place of Twitch, Google, Steam, Discord and Spotify, all at one address on this PC. Each refresh token works once, and each access token until the
//! next one is given out.
#![allow(dead_code)]
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use tokio_tungstenite::tungstenite::{Message, accept};
use url::form_urlencoded::parse;

pub const CLIENT_SECRET: &str = "google-hush-6120";
pub const STEAM_KEY: &str = "steam-key-3308";
pub const ME: &str = "76561197960287930";
const FRIENDS: [&str; 2] = ["76561197960287931", "76561197960287932"];
const CLAIMED: &str = "https://steamcommunity.com/openid/id/";

#[derive(Default)]
pub struct State {
    /// The path of everything that was asked, and what was in its form.
    pub asked: Vec<String>,
    /// All that was ever given out and is nobody's business.
    pub given: Vec<String>,
    /// The tokens that work now, by the service.
    access: HashMap<&'static str, String>,
    refresh: HashMap<&'static str, String>,
    /// Google's codes that weren't traded yet, with the challenge.
    pub codes: HashMap<String, String>,
    /// The user typed Twitch's code in.
    pub is_typed: bool,
    /// Where tokens are given out says this instead.
    pub answers: Option<u16>,
    pub is_quota_used: bool,
    /// What Spotify says of the player, and for how many seconds it wants to be left alone.
    pub player: Value,
    /// It is answered with this instead.
    pub player_says: Option<u16>,
    /// It takes this long to say so.
    pub slow_player: Duration,
    /// The user's playlists, and all that is on Spotify by its path below `v1`.
    pub spotify: HashMap<&'static str, Value>,
    /// What the user allowed there, when it is less than what was asked for.
    pub allowed: Option<&'static str>,
    pub rests: Option<u32>,
    /// The rights that Twitch was asked for last.
    rights: Vec<String>,
    /// How many seconds an access token is good for. 0: an hour.
    pub lasts: u32,
    /// The answer with a token takes this long.
    pub slow: Duration,
    /// So does one with this in its path, when it is something.
    pub slow_at: &'static str,
    /// Taking a sign-in back is answered with this instead.
    pub revoke_says: Option<u16>,
    /// The Steam profile is open, and this is played.
    pub plays: Option<&'static str>,
    /// The profile has two friends: one with a picture at Steam, and one whose picture is said to be elsewhere.
    pub has_friends: bool,
    /// The profile is open, nothing is played now, and one of two achievements of the last game was reached.
    pub has_played: bool,
    /// Steam doesn't take the key any more.
    pub is_key_gone: bool,
    /// What is said in YouTube's chat.
    pub talk: Vec<&'static str>,
    /// What the chat says to who comes in.
    pub chat: Vec<&'static str>,
    listeners: Vec<Sender<()>>,
}

pub struct Accounts {
    pub at: SocketAddr,
    state: Mutex<State>,
}

pub fn accounts() -> Arc<Accounts> {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
    let accounts = Arc::new(Accounts {
        at: listener.local_addr().expect("its address"),
        state: Mutex::default(),
    });
    let own = Arc::clone(&accounts);
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let (stream, own) = (stream.expect("a connection"), Arc::clone(&own));
            std::thread::spawn(move || own.answer(stream));
        }
    });
    accounts
}

impl State {
    fn give(&mut self, service: &'static str) -> Value {
        let number = self.given.len();
        let [access, refresh] =
            ["access", "refresh"].map(|kind| format!("{service}-{kind}-{number}-kept"));
        self.given.extend([access.clone(), refresh.clone()]);
        self.access.insert(service, access.clone());
        self.refresh.insert(service, refresh.clone());
        let lasts = if self.lasts == 0 { 3600 } else { self.lasts };
        let mut given = json!({ "access_token": access, "refresh_token": refresh, "expires_in": lasts, "token_type": "bearer" });
        if let Some(allowed) = self.allowed {
            given["scope"] = json!(allowed);
        }
        given
    }

    pub fn count(&self, part: &str) -> usize {
        self.asked
            .iter()
            .filter(|asked| asked.contains(part))
            .count()
    }

    /// The access token has run out, and the refresh token hasn't.
    pub fn run_out(&mut self, service: &str) {
        self.access.remove(service);
    }

    /// A code that is traded for tokens by who has what this challenge was made of.
    pub fn code(&mut self, service: &str, challenge: &str) -> String {
        let code = format!("{service}-code-{}-kept", self.given.len());
        self.given.push(code.clone());
        self.codes.insert(code.clone(), challenge.into());
        code
    }

    pub fn is_good(&self, service: &str, token: &str) -> bool {
        self.access.get(service).is_some_and(|own| own == token)
    }

    /// The user takes back what they allowed.
    pub fn sign_out(&mut self, service: &str) {
        self.access.remove(service);
        self.refresh.remove(service);
    }

    /// Everybody in the chat is thrown out.
    pub fn end_chats(&mut self) {
        for listener in self.listeners.drain(..) {
            let _ = listener.send(());
        }
    }

    fn token(&mut self, service: &'static str, form: &HashMap<String, String>) -> (u16, Value) {
        if let Some(status) = self.answers {
            return (status, json!("not now"));
        }
        let field = |name: &str| form.get(name).cloned().unwrap_or_default();
        let is_own = service != "yt" || field("client_secret") == CLIENT_SECRET;
        let is_good = match field("grant_type").as_str() {
            "refresh_token" => self.refresh.get(service) == Some(&field("refresh_token")),
            "authorization_code" => self.codes.remove(&field("code")).is_some_and(|challenge| {
                use sha2::{Digest, Sha256};
                let digest = Sha256::digest(field("code_verifier").as_bytes());
                challenge == base64(&digest)
            }),
            _ if self.is_typed => field("device_code") == "device-code-kept",
            _ => {
                return (
                    400,
                    json!({ "status": 400, "message": "authorization_pending" }),
                );
            }
        };
        if is_good && is_own {
            (200, self.give(service))
        } else {
            (400, json!({ "status": 400, "error": "invalid_grant" }))
        }
    }

    fn reply(
        &mut self,
        path: &str,
        query: &str,
        form: &HashMap<String, String>,
        by: &str,
    ) -> (u16, Value) {
        let has = |service| {
            self.access
                .get(service)
                .is_some_and(|t| by == format!("Bearer {t}"))
        };
        let is_steam = path.starts_with("/ISteam") || path.starts_with("/IPlayer");
        if is_steam && (self.is_key_gone || !query.contains(&format!("key={STEAM_KEY}"))) {
            return (403, json!("<html>"));
        }
        if (path.starts_with("/helix") && !has("tw"))
            || (path.starts_with("/youtube") && !has("yt"))
            || (path.starts_with("/v1/") && !has("sp"))
        {
            return (401, json!({ "error": "no" }));
        }
        if path.starts_with("/youtube") && self.is_quota_used {
            let why = json!({ "error": { "errors": [{ "reason": "quotaExceeded" }] } });
            return (403, why);
        }
        if path.starts_with("/v1/") && self.rests.is_some() {
            return (429, json!({}));
        }
        let ok = match path {
            "/api/token" => return self.token("sp", form),
            "/v1/me/player" => match self.player_says {
                Some(status) => return (status, json!({})),
                None => self.player.clone(),
            },
            "/v1/me/library/contains" => json!([true]),
            _ if path.starts_with("/v1/") && self.spotify.contains_key(&path[3..]) => {
                self.spotify[&path[3..]].clone()
            }
            _ if path.starts_with("/v1/playlists/") => return (404, json!({})),
            // A press is answered with nothing.
            _ if path.starts_with("/v1/me/") => json!(""),
            "/oauth2/device" => {
                self.given.push("device-code-kept".into());
                let rights = form.get("scopes").map(String::as_str).unwrap_or_default();
                self.rights = rights.split(' ').map(String::from).collect();
                json!({ "device_code": "device-code-kept", "user_code": "ABCD-1234", "expires_in": 1800,
                    "interval": 1, "verification_uri": "https://www.twitch.tv/activate?device-code=ABCD-1234" })
            }
            "/oauth2/token" => return self.token("tw", form),
            "/token" => return self.token("yt", form),
            "/api/oauth2/token" => return self.token("dc", form),
            "/api/oauth2/token/revoke" => json!({}),
            "/oauth2/revoke" | "/revoke" => {
                if let Some(status) = self.revoke_says {
                    return (status, json!({}));
                }
                // Twitch knows access tokens only, and Google both.
                let token = form.get("token");
                if path == "/oauth2/revoke" && self.access.get("tw") != token {
                    return (400, json!({ "status": 400, "message": "Invalid token" }));
                }
                json!({})
            }
            "/helix/users" if query.contains("login=nobody") => json!({ "data": [] }),
            "/helix/users" => json!({ "data": [{ "login": "me", "id": "77" }] }),
            "/oauth2/validate" => {
                json!({ "client_id": "grn0umkmldaj8vv0km93vvo6cqxeo6", "login": "me", "user_id": "42", "scopes": self.rights })
            }
            "/helix/search/categories" => {
                json!({ "data": [{ "id": "1", "name": "Harbour Lights 2" }, { "id": "3", "name": "Rare One" }] })
            }
            "/helix/games" if query == "name=harbour+lights" => {
                json!({ "data": [{ "id": "2", "name": "Harbour Lights" }] })
            }
            "/helix/games" => json!({ "data": [] }),
            "/helix/channels" | "/helix/chat/shoutouts" | "/helix/clips" => json!({}),
            "/helix/channels/commercial" => {
                json!({ "data": [{ "length": 60, "message": "", "retry_after": 480 }] })
            }
            "/helix/streams" => json!({ "data": [{ "viewer_count": 42 }] }),
            "/youtube/v3/channels" => {
                json!({ "items": [{ "snippet": { "title": "My channel" } }] })
            }
            "/youtube/v3/liveBroadcasts" => {
                json!({ "items": [{ "id": "v1", "snippet": { "liveChatId": "c1" } }] })
            }
            "/youtube/v3/videos" => {
                json!({ "items": [{ "liveStreamingDetails": { "concurrentViewers": "7" } }] })
            }
            "/youtube/v3/liveChat/messages" => {
                let one = |(id, text): (usize, &&str)| {
                    json!({ "id": id.to_string(), "authorDetails": { "displayName": "Kari", "channelId": "c" },
                        "snippet": { "type": "textMessageEvent", "displayMessage": text } })
                };
                let items: Vec<_> = self.talk.iter().enumerate().map(one).collect();
                json!({ "items": items, "nextPageToken": "p" })
            }
            "/ISteamUser/GetFriendList/v1/" if self.has_friends => {
                json!({ "friendslist": { "friends": [{ "steamid": FRIENDS[0] }, { "steamid": FRIENDS[1] }] } })
            }
            "/ISteamUser/GetPlayerSummaries/v2/" if query.contains(FRIENDS[0]) => {
                let one = |id: &str, name: &str, picture: &str| {
                    json!({ "steamid": id, "personaname": name, "personastate": 1, "communityvisibilitystate": 3,
                        "avatarfull": picture })
                };
                json!({ "response": { "players": [
                    one(FRIENDS[0], "Pebble", "https://avatars.steamstatic.com/pebble_full.jpg"),
                    one(FRIENDS[1], "Marlow", "https://pictures.example/marlow_full.jpg"),
                ] } })
            }
            // As much of a picture as anybody here looks at.
            "/pebble_full.jpg" => json!("GIF89a"),
            "/ISteamUser/GetPlayerSummaries/v2/" if self.plays.is_some() => {
                json!({ "response": { "players": [{ "steamid": ME, "personaname": "Me", "personastate": 1,
                    "communityvisibilitystate": 3, "gameid": "570", "gameextrainfo": self.plays }] } })
            }
            "/ISteamUser/GetPlayerSummaries/v2/" if self.has_played => {
                json!({ "response": { "players": [{ "steamid": ME, "personaname": "Me", "personastate": 1,
                    "communityvisibilitystate": 3 }] } })
            }
            "/IPlayerService/GetRecentlyPlayedGames/v1/" if self.has_played => {
                json!({ "response": { "total_count": 1, "games": [{ "appid": 570, "name": "Dota 2",
                    "playtime_2weeks": 60, "playtime_forever": 90 }] } })
            }
            "/ISteamUserStats/GetPlayerAchievements/v1/" if self.has_played => {
                json!({ "playerstats": { "success": true, "achievements": [
                    { "apiname": "A", "achieved": 1, "unlocktime": 1000, "name": "First" },
                    { "apiname": "B", "achieved": 0, "unlocktime": 0, "name": "Second" },
                ] } })
            }
            // A profile that is closed: Steam says 0 for its state, and nothing at all for the rest.
            "/ISteamUser/GetPlayerSummaries/v2/" => json!({ "response": { "players": [{
                "steamid": ME, "personaname": "Me", "personastate": 0, "communityvisibilitystate": 1 }] } }),
            "/ISteamUser/GetFriendList/v1/" => return (401, json!({})),
            _ if is_steam => json!({ "response": {} }),
            _ => return (404, json!({})),
        };
        (200, ok)
    }
}

fn base64(bytes: &[u8]) -> String {
    const LETTERS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let bits: String = bytes.iter().map(|b| format!("{b:08b}")).collect();
    let letters = bits.as_bytes().chunks(6).map(|six| {
        let six = format!("{:0<6}", String::from_utf8_lossy(six));
        let at = usize::from_str_radix(&six, 2).expect("bits");
        char::from(LETTERS[at])
    });
    letters.collect()
}

fn fields(text: &str) -> HashMap<String, String> {
    parse(text.as_bytes()).into_owned().collect()
}

impl Accounts {
    pub fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().expect("kept")
    }

    /// The user says yes on Google's page: what the browser comes back with.
    pub fn say_yes(&self, page: &str) -> (String, String) {
        let asked = fields(page.split_once('?').expect("a query").1);
        assert_eq!(asked["code_challenge_method"], "S256");
        let mut state = self.state();
        let code = state.code("google", &asked["code_challenge"]);
        (asked["state"].clone(), code)
    }

    fn answer(&self, mut stream: TcpStream) {
        let mut seen = [0u8; 4096];
        let read = stream.peek(&mut seen).unwrap_or(0);
        if String::from_utf8_lossy(&seen[..read])
            .to_lowercase()
            .contains("upgrade: websocket")
        {
            return self.talk(stream);
        }
        let mut all = Vec::new();
        let (head, body) = loop {
            let mut buffer = [0u8; 4096];
            let read = stream.read(&mut buffer).unwrap_or(0);
            all.extend(&buffer[..read]);
            let text = String::from_utf8_lossy(&all).to_string();
            let whole = text.split_once("\r\n\r\n").filter(|(head, body)| {
                let line = head.lines().find_map(|l| {
                    Some(
                        l.to_lowercase()
                            .strip_prefix("content-length:")?
                            .trim()
                            .to_string(),
                    )
                });
                body.len() >= line.and_then(|l| l.parse().ok()).unwrap_or(0)
            });
            match whole {
                Some((head, body)) => break (head.to_string(), body.to_string()),
                None if read == 0 => return,
                None => {}
            }
        };
        let target = head.split(' ').nth(1).unwrap_or_default();
        let (path, query) = target.split_once('?').unwrap_or((target, ""));
        let by = head.lines().find_map(|line| {
            let (name, value) = line.split_once(": ")?;
            name.eq_ignore_ascii_case("authorization").then_some(value)
        });
        let form = fields(&body);
        let mut state = self.state();
        state.asked.push(format!("{target} {body}"));
        let is_slow = !state.slow_at.is_empty() && path.contains(state.slow_at);
        let slow = match path {
            "/v1/me/player" => state.slow_player,
            _ if path.ends_with("/token") || is_slow => state.slow,
            _ => Duration::ZERO,
        };
        if !slow.is_zero() {
            drop(state);
            std::thread::sleep(slow);
            state = self.state();
        }
        let (status, reply) = if path == "/openid/login" {
            let is_asked = form
                .get("openid.mode")
                .is_some_and(|m| m == "check_authentication");
            (200, json!(format!("ns:x\nis_valid:{is_asked}\n")))
        } else {
            state.reply(path, query, &form, by.unwrap_or_default())
        };
        let rests = state.rests.filter(|_| status == 429);
        let after = rests.map_or_else(String::new, |s| format!("Retry-After: {s}\r\n"));
        drop(state);
        let reply = reply
            .as_str()
            .map_or_else(|| reply.to_string(), str::to_string);
        let answer = format!(
            "HTTP/1.1 {status} X\r\n{after}Content-Length: {}\r\nConnection: close\r\n\r\n{reply}",
            reply.len()
        );
        let _ = stream.write_all(answer.as_bytes());
    }

    /// Twitch's chat, for one who listens.
    fn talk(&self, stream: TcpStream) {
        let Ok(mut socket) = accept(stream) else {
            return;
        };
        let mut is_in = false;
        while let Ok(Message::Text(line)) = socket.read() {
            let line = line.as_str();
            if let Some(token) = line.strip_prefix("PASS oauth:") {
                is_in = self.state().access.get("tw").is_some_and(|t| t == token);
                if !is_in {
                    let no = ":tmi.twitch.tv NOTICE * :Login authentication failed\r\n";
                    let _ = socket.send(Message::text(no));
                    // Closed with something unread, what was said would be lost on the way.
                    while socket.read().is_ok() {}
                    return;
                }
            }
            if line.starts_with("JOIN #me") && is_in {
                break;
            }
            // It only listens: whatever else it says is a mistake.
            let known = ["CAP REQ ", "PASS ", "NICK me"];
            assert!(known.iter().any(|k| line.starts_with(k)), "{line}");
        }
        let _ = socket.send(Message::text(":tmi.twitch.tv 001 me :Welcome, GLHF!\r\n"));
        let (end, ended) = channel();
        let lines = {
            let mut state = self.state();
            state.asked.push("the chat of Twitch".into());
            state.listeners.push(end);
            state.chat.clone()
        };
        for (id, text) in lines.iter().filter_map(|line| line.split_once(' ')) {
            let line = format!(
                "@id={id};display-name=Kari;user-id=9;tmi-sent-ts=1784116800000 :kari!kari@kari.tmi.twitch.tv PRIVMSG #me :{text}\r\n"
            );
            let _ = socket.send(Message::text(line));
        }
        let _ = ended.recv_timeout(Duration::from_secs(120));
    }
}

/// What Steam sends the browser back with, after the user signed in on this page.
pub fn steam_says(page: &str) -> String {
    let asked = fields(page.split_once('?').expect("a query").1);
    let claim = format!("{CLAIMED}{ME}");
    let back = asked["openid.return_to"].as_str();
    let mut query = url::form_urlencoded::Serializer::new(String::new());
    for (name, value) in [
        ("openid.ns", "http://specs.openid.net/auth/2.0"),
        ("openid.mode", "id_res"),
        (
            "openid.op_endpoint",
            "https://steamcommunity.com/openid/login",
        ),
        ("openid.claimed_id", claim.as_str()),
        ("openid.identity", claim.as_str()),
        ("openid.return_to", back),
        ("openid.response_nonce", "2026-01-01T00:00:00Zx"),
        ("openid.assoc_handle", "1"),
        (
            "openid.signed",
            "signed,op_endpoint,claimed_id,identity,return_to,response_nonce,assoc_handle",
        ),
        ("openid.sig", "c2ln"),
    ] {
        query.append_pair(name, value);
    }
    let path = back.find("/sign-in").expect("a path");
    format!("{}&{}", &back[path..], query.finish())
}
