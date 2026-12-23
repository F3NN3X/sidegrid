//! A sign-in by a session: the name and the password are sent once, and what the server gives for them goes along with each request. It is
//! only held here. The script isn't told of it, an answer that repeats it isn't given to the script, and it is written nowhere.
use super::door::{Door, No};
use super::sending::{Sends, at, holds};
use serde_json::{Map, Value};
use sidegrid_sources::Secret;
use sidegrid_sources::asking::{Fail, Said};
use std::time::{Duration, Instant};
use tokio::sync::Mutex;
use url::Url;

/// How long nobody signs in again with a name and a password that weren't taken. Some servers lock out whoever tries a few times.
const REFUSED: Duration = Duration::from_secs(30 * 60);
/// How long a refusal is taken as it is when a new session changed nothing: then it is of something else.
const IN_VAIN: Duration = Duration::from_secs(60);
/// No session is longer.
const LONGEST: usize = 4096;

/// What goes along with a request.
#[derive(Clone)]
pub struct Signed {
    /// As the how manieth it was given.
    number: u64,
    pub headers: Vec<(String, Secret)>,
    pub query: Vec<(String, Secret)>,
}

#[derive(Default)]
struct Now {
    signed: Option<Signed>,
    given: u64,
    refused: Option<Instant>,
    in_vain: Option<Instant>,
}

/// No `Debug`: there is a password in it.
pub struct Session {
    url: Url,
    sends: Sends,
    /// What plugin.json says of it.
    says: Value,
    /// Held while somebody signs in, so nobody else does.
    now: Mutex<Now>,
}

/// Whether a server says no because it doesn't know whoever asks.
pub fn is_refusal(status: u16) -> bool {
    matches!(status, 401 | 403)
}

fn is_recent(at: Option<Instant>, within: Duration) -> bool {
    at.is_some_and(|at| at.elapsed() < within)
}

impl Session {
    /// `from` has the fields, also those that are secret: this is the only place where one is sent.
    pub fn new(url: Url, says: &Value, from: &Map<String, Value>) -> Self {
        Self {
            url,
            sends: Sends::new("POST", says, from),
            says: says.clone(),
            now: Mutex::default(),
        }
    }

    /// Whether an answer of 200 says that the session is over.
    pub fn is_over(&self, body: &[u8]) -> bool {
        let over = self.says.get("over");
        over.is_some_and(|over| {
            serde_json::from_slice(body).is_ok_and(|answer| holds(over, &answer))
        })
    }

    /// The session there is, or a new one.
    pub async fn get(&self, door: &Door) -> Result<Signed, No> {
        let mut now = self.now.lock().await;
        match &now.signed {
            Some(signed) => Ok(signed.clone()),
            None => self.sign_in(&mut now, door).await,
        }
    }

    /// A new one in the place of one that was refused. None: it is no use now.
    pub async fn renew(&self, old: &Signed, door: &Door) -> Result<Option<Signed>, No> {
        let mut now = self.now.lock().await;
        if let Some(signed) = now.signed.as_ref().filter(|s| s.number != old.number) {
            // Somebody else had it renewed meanwhile.
            return Ok(Some(signed.clone()));
        }
        if is_recent(now.in_vain, IN_VAIN) {
            return Ok(None);
        }
        now.signed = None;
        self.sign_in(&mut now, door).await.map(Some)
    }

    /// The new one was refused as well.
    pub async fn was_in_vain(&self) {
        self.now.lock().await.in_vain = Some(Instant::now());
    }

    async fn sign_in(&self, now: &mut Now, door: &Door) -> Result<Signed, No> {
        if is_recent(now.refused, REFUSED) {
            return Err(No::SignIn);
        }
        let said = door.sign_in(self.url.clone(), &self.sends).await?;
        let is_taken = (200..300).contains(&said.status);
        if !is_taken && !matches!(said.status, 400 | 401 | 403 | 422) {
            return Err(Fail::Error(format!("HTTP {}", said.status)).into());
        }
        let given = is_taken.then(|| self.given(&said)).flatten();
        let Some(given) = given else {
            now.refused = Some(Instant::now());
            return Err(No::SignIn);
        };
        door.keys().add(&given);
        now.refused = None;
        now.given += 1;
        let signed = self.signed(&given, now.given);
        now.signed = Some(signed.clone());
        Ok(signed)
    }

    /// The session in what the server answers.
    fn given(&self, said: &Said) -> Option<String> {
        let found = if let Some(name) = self.says["cookie"].as_str() {
            let all = said.headers.get_all("set-cookie").iter();
            let mut all = all.filter_map(|cookie| cookie.to_str().ok()?.split(';').next());
            all.find_map(|cookie| {
                let (own, value) = cookie.split_once('=')?;
                (own.trim() == name).then(|| value.trim().to_string())
            })?
        } else {
            match at(&said.json(), self.says["value"].as_str()?)? {
                Value::String(text) => text.clone(),
                Value::Number(number) => number.to_string(),
                _ => return None,
            }
        };
        let is_plain = found.chars().all(|c| c.is_ascii() && !c.is_ascii_control());
        (is_plain && !found.is_empty() && found.len() <= LONGEST).then_some(found)
    }

    fn signed(&self, given: &str, number: u64) -> Signed {
        let held = |way: &str| {
            let all = self.says[way].as_object().into_iter().flatten();
            let one = |(name, text): (&String, &Value)| {
                let text = text.as_str().unwrap_or_default();
                (name.clone(), Secret::new(text.replace("{session}", given)))
            };
            all.map(one).collect()
        };
        let headers = match self.says["cookie"].as_str() {
            Some(name) => vec![("Cookie".into(), Secret::new(format!("{name}={given}")))],
            None => held("headers"),
        };
        Signed {
            number,
            headers,
            query: held("query"),
        }
    }
}
