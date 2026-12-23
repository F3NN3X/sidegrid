//! A sign-in by a session: the name and the password are sent once, and what the server gives for them goes along with each request. It is
//! only held here. The script isn't told of it, an answer that repeats it isn't given to the script, and it is written nowhere.
use super::door::{Door, No};
use super::one::lock;
use super::sending::{Sends, at, holds};
use serde_json::{Map, Value};
use sidegrid_sources::Secret;
use sidegrid_sources::asking::{Said, is_past};
use std::collections::HashSet;
use std::time::{Duration, Instant};
use tokio::sync::Mutex;
use url::Url;

/// How long nobody signs in again with a name and a password that weren't taken. Some servers lock out whoever tries a few times.
const REFUSED: Duration = Duration::from_secs(30 * 60);
/// How long a refusal is taken as it is when a new session changed nothing. It is twice as long each time, up to [`REFUSED`]: some servers
/// give everybody a session, also with a wrong password, and only say no to what is asked with it.
const IN_VAIN: Duration = Duration::from_secs(60);
/// So many addresses are remembered that a session worked for.
const MOST: usize = 500;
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

struct Now {
    signed: Option<Signed>,
    given: u64,
    /// When the last one was given.
    since: Option<Instant>,
    refused: Option<Instant>,
    /// For what no session has worked yet nobody signs in again before this, and how long that is the next time.
    again: Option<Instant>,
    pause: Duration,
}

impl Now {
    fn was_in_vain(&mut self) {
        self.again = Some(Instant::now() + self.pause);
        self.pause = (self.pause * 2).min(REFUSED);
    }
}

/// No `Debug`: there is a password in it.
pub struct Session {
    url: Url,
    sends: Sends,
    /// What plugin.json says of it.
    says: Value,
    /// Held while somebody signs in, so nobody else does.
    now: Mutex<Now>,
    /// The addresses that a session worked for. When one of them is refused, the session is over.
    worked: std::sync::Mutex<HashSet<String>>,
}

/// Whether a server says no because it doesn't know whoever asks.
pub fn is_refusal(status: u16) -> bool {
    matches!(status, 401 | 403)
}

fn is_recent(at: Option<Instant>, within: Duration) -> bool {
    at.is_some_and(|at| at.elapsed() < within)
}

/// What a cookie of this name holds, unless it is sent to take one away.
fn cookie_of<'a>(cookie: &'a str, name: &str) -> Option<&'a str> {
    let mut parts = cookie.split(';');
    let (own, value) = parts.next()?.split_once('=')?;
    let value = value.trim();
    let mut ends = parts.filter_map(|part| part.split_once('='));
    let is_gone = ends.any(
        |(what, when)| match what.trim().to_ascii_lowercase().as_str() {
            "max-age" => when.trim().parse::<i64>().is_ok_and(|seconds| seconds <= 0),
            "expires" => is_past(when),
            _ => false,
        },
    );
    let is_it = own.trim() == name && !is_gone && !matches!(value, "" | "\"\"" | "deleted");
    is_it.then_some(value)
}

impl Session {
    /// `from` has the fields, also those that are secret: this is the only place where one is sent.
    pub fn new(url: Url, says: &Value, from: &Map<String, Value>) -> Self {
        Self {
            url,
            sends: Sends::new("POST", says, from),
            says: says.clone(),
            now: Mutex::new(Now {
                signed: None,
                given: 0,
                since: None,
                refused: None,
                again: None,
                pause: IN_VAIN,
            }),
            worked: std::sync::Mutex::default(),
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

    /// It was right for this address.
    pub fn has_worked(&self, url: &Url) {
        let mut worked = lock(&self.worked);
        if worked.contains(url.as_str()) {
            return;
        }
        if worked.len() >= MOST {
            worked.clear();
        }
        worked.insert(url.to_string());
    }

    /// A new one in the place of one that was refused for this address. None: it is no use now, because the one there is was given a
    /// moment ago, or because a new one didn't help the last time.
    pub async fn renew(&self, old: &Signed, url: &Url, door: &Door) -> Result<Option<Signed>, No> {
        let mut now = self.now.lock().await;
        if let Some(signed) = now.signed.as_ref().filter(|s| s.number != old.number) {
            // Somebody else had it renewed meanwhile.
            return Ok(Some(signed.clone()));
        }
        if !lock(&self.worked).contains(url.as_str()) {
            if now.again.is_some_and(|again| Instant::now() < again) {
                return Ok(None);
            }
            if is_recent(now.since, IN_VAIN) {
                now.was_in_vain();
                return Ok(None);
            }
        }
        now.signed = None;
        self.sign_in(&mut now, door).await.map(Some)
    }

    /// What came of a new one: when it was refused too, the name and the password may be wrong by now, so nothing counts as proof any more.
    pub async fn renewed(&self, is_refused: bool) {
        let mut now = self.now.lock().await;
        if is_refused {
            lock(&self.worked).clear();
            now.was_in_vain();
        } else {
            (now.again, now.pause) = (None, IN_VAIN);
        }
    }

    /// Whatever the server answers without a session is a no, and only when it says nothing at all it may be asked again soon.
    async fn sign_in(&self, now: &mut Now, door: &Door) -> Result<Signed, No> {
        if is_recent(now.refused, REFUSED) {
            return Err(No::SignIn);
        }
        let said = door.sign_in(self.url.clone(), &self.sends).await?;
        // Many send whoever signed in on to a page. The session is in that answer, and nobody goes there.
        let is_taken = (200..400).contains(&said.status);
        let Some(given) = is_taken.then(|| self.given(&said)).flatten() else {
            now.refused = Some(Instant::now());
            return Err(No::SignIn);
        };
        let named = self.says["cookie"].as_str();
        let named = named.map(|name| format!("{name}={given}"));
        door.keys().add(&given, named);
        now.refused = None;
        now.since = Some(Instant::now());
        now.given += 1;
        let signed = self.signed(&given, now.given);
        now.signed = Some(signed.clone());
        Ok(signed)
    }

    /// The session in what the server answers.
    fn given(&self, said: &Said) -> Option<String> {
        let found = if let Some(name) = self.says["cookie"].as_str() {
            let all = said.headers.get_all("set-cookie").iter();
            let mut all = all.filter_map(|cookie| cookie_of(cookie.to_str().ok()?, name));
            all.next_back()?.to_string()
        } else {
            match at(&said.json(), self.says["at"].as_str()?)? {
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

#[test]
fn a_cookie_that_takes_one_away_is_no_session() {
    let of = |cookie: &'static str| cookie_of(cookie, "SID");
    assert_eq!(of("SID=abc; HttpOnly; Max-Age=3600"), Some("abc"));
    assert_eq!(
        of("SID=a=b; Expires=Wed, 01 Jan 2070 00:00:00 GMT"),
        Some("a=b")
    );
    for gone in [
        "SID=",
        "SID=deleted; path=/",
        "SID=abc; Max-Age=0",
        "SID=abc; expires=Thu, 01 Jan 1970 00:00:00 GMT",
        "SID=abc; Expires=Thu, 01-Jan-1970 00:00:01 GMT",
        "OTHER=abc",
    ] {
        assert_eq!(of(gone), None, "{gone}");
    }
}
