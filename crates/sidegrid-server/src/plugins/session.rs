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

/// How long nobody signs in again with a name and a password that weren't taken, up to [`DAY`]. Some servers lock out whoever tries a few
/// times, and some count those without an end.
pub(super) const REFUSED: Duration = Duration::from_secs(30 * 60);
pub(super) const DAY: Duration = Duration::from_secs(24 * 3600);
/// The same when the server said nothing of them, or wasn't ready, up to [`REFUSED`].
pub(super) const QUIET: Duration = Duration::from_secs(60);
/// How long a refusal is taken as it is when a new session changed nothing. It is twice as long each time, up to [`REFUSED`]: some servers
/// give everybody a session, also with a wrong password, and only say no to what is asked with it.
const IN_VAIN: Duration = Duration::from_secs(60);
/// So many addresses are remembered that a session worked for.
const MOST: usize = 500;
/// No session is longer, and no cookie of one. All its cookies together are no longer than the second.
const LONGEST: usize = 4096;
const TOGETHER: usize = 8192;

/// What goes along with a request.
#[derive(Clone)]
pub struct Signed {
    /// As the how manieth it was given.
    number: u64,
    pub headers: Vec<(String, Secret)>,
    pub query: Vec<(String, Secret)>,
}

/// A time in which nobody signs in, or sends a key. Each is twice as long as the one before it, until something went well.
#[derive(Clone, Copy)]
pub(super) struct Pause {
    /// Over when that is past.
    pub until: Option<Instant>,
    next: Duration,
    pub first: Duration,
    longest: Duration,
}

impl Pause {
    pub fn new(first: Duration, longest: Duration) -> Self {
        Self {
            until: None,
            next: first,
            first,
            longest,
        }
    }

    pub fn is_on(&self) -> bool {
        self.until.is_some_and(|until| Instant::now() < until)
    }

    pub fn begin(&mut self) {
        self.until = Some(Instant::now() + self.next);
        self.next = (self.next * 2).min(self.longest);
    }

    pub fn end(&mut self) {
        *self = Self::new(self.first, self.longest);
    }
}

struct Now {
    signed: Option<Signed>,
    given: u64,
    /// When the last one was given.
    since: Option<Instant>,
    /// After a name and a password that weren't taken.
    refused: Pause,
    /// After a sign-in of which nobody knows whether they were, and what to say of it.
    quiet: Pause,
    why: No,
    /// For what no session has worked yet.
    in_vain: Pause,
}

impl Now {
    /// Nobody knows whether the name and the password are right.
    fn is_open(&mut self, why: No) {
        self.quiet.begin();
        self.why = why;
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

/// What the last cookie of this name in an answer holds.
fn came<'a>(said: &'a Said, name: &str) -> Option<&'a str> {
    let all = said.headers.get_all("set-cookie").iter();
    let mut all = all.filter_map(|cookie| cookie_of(cookie.to_str().ok()?, name));
    all.next_back()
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
                refused: Pause::new(REFUSED, DAY),
                quiet: Pause::new(QUIET, REFUSED),
                why: No::Unanswered,
                in_vain: Pause::new(IN_VAIN, REFUSED),
            }),
            worked: std::sync::Mutex::default(),
        }
    }

    /// Whether an answer of 200 says that the session is over.
    pub fn is_over(&self, body: &[u8]) -> bool {
        let over = self.says.get("ended");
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

    /// Nothing is known of this address any more.
    pub fn forget(&self, url: &Url) {
        lock(&self.worked).remove(url.as_str());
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
            if now.in_vain.is_on() {
                return Ok(None);
            }
            if is_recent(now.since, IN_VAIN) {
                now.in_vain.begin();
                return Ok(None);
            }
        }
        now.signed = None;
        self.sign_in(&mut now, door).await.map(Some)
    }

    /// What came of a new one for this address. When it was refused too where one worked before, the name and the password may be wrong by
    /// now, so nothing counts as proof any more. An address that never worked says nothing of the others.
    pub async fn renewed(&self, is_refused: bool, url: &Url) {
        let mut now = self.now.lock().await;
        if is_refused {
            let mut worked = lock(&self.worked);
            if worked.contains(url.as_str()) {
                worked.clear();
            }
            now.in_vain.begin();
        } else {
            now.in_vain.end();
        }
    }

    /// The name and the password go out here, and nowhere else. What comes of it decides how long they don't go out again.
    async fn sign_in(&self, now: &mut Now, door: &Door) -> Result<Signed, No> {
        if now.refused.is_on() {
            return Err(No::SignIn(None));
        }
        if now.quiet.is_on() {
            return Err(now.why.clone());
        }
        // From before they are sent: whoever asked can be gone before there is an answer, and then nothing below this is done.
        let before = now.quiet;
        now.is_open(No::Unanswered);
        let said = door.sign_in(self.url.clone(), &self.sends).await;
        now.quiet = before;
        let said = match said {
            Ok(said) => said,
            Err(no) => {
                if !no.is_unsent() {
                    now.is_open(No::Unanswered);
                }
                return Err(no);
            }
        };
        let has_worked = !lock(&self.worked).is_empty();
        if matches!(said.status, 502..=504) || (said.status == 500 && has_worked) {
            now.is_open(No::Unready);
            return Err(No::Unready);
        }
        // Many send whoever signed in on to a page. The session is in that answer, and nobody goes there.
        let is_taken = (200..400).contains(&said.status);
        let Some(given) = is_taken.then(|| self.given(&said)).flatten() else {
            if is_taken && !said.is_whole {
                now.is_open(No::Unanswered);
                return Err(No::Unanswered);
            }
            now.quiet.end();
            now.refused.begin();
            lock(&self.worked).clear();
            return Err(No::SignIn(is_taken.then(|| self.lacks(&said)).flatten()));
        };
        door.keys().add(&given);
        now.quiet.end();
        now.refused.end();
        now.since = Some(Instant::now());
        now.given += 1;
        let signed = self.signed(&given, now.given);
        now.signed = Some(signed.clone());
        Ok(signed)
    }

    /// As if every pause was over, but not forgotten.
    #[cfg(test)]
    pub async fn waited(&self) {
        let mut now = self.now.lock().await;
        (now.refused.until, now.quiet.until, now.in_vain.until) = (None, None, None);
    }

    /// The cookies that are the session. None when it stands in the answer.
    fn cookies(&self) -> Vec<&str> {
        match &self.says["cookie"] {
            Value::Array(all) => all.iter().filter_map(Value::as_str).collect(),
            one => one.as_str().into_iter().collect(),
        }
    }

    /// The first cookie that didn't come.
    fn lacks(&self, said: &Said) -> Option<String> {
        let mut all = self.cookies().into_iter();
        all.find(|name| came(said, name).is_none())
            .map(str::to_string)
    }

    /// The session in what the server answers: each of its cookies with its name, or the one value. None when a part of it is missing.
    fn given(&self, said: &Said) -> Option<Vec<(Option<&str>, String)>> {
        let cookies = self.cookies();
        let found: Vec<_> = if cookies.is_empty() {
            let text = match at(&said.json(), self.says["at"].as_str()?)? {
                Value::String(text) => text.clone(),
                Value::Number(number) => number.to_string(),
                _ => return None,
            };
            vec![(None, text)]
        } else {
            let one = |name| Some((Some(name), came(said, name)?.to_string()));
            cookies.into_iter().map(one).collect::<Option<_>>()?
        };
        let is_fine = |text: &str| {
            let is_plain = text.chars().all(|c| c.is_ascii() && !c.is_ascii_control());
            is_plain && !text.is_empty() && text.len() <= LONGEST
        };
        let together: usize = found.iter().map(|(_, text)| text.len()).sum();
        (together <= TOGETHER && found.iter().all(|(_, text)| is_fine(text))).then_some(found)
    }

    fn signed(&self, given: &[(Option<&str>, String)], number: u64) -> Signed {
        let value = given.first().map_or("", |(_, text)| text);
        let held = |way: &str| {
            let all = self.says[way].as_object().into_iter().flatten();
            let one = |(name, text): (&String, &Value)| {
                let text = text.as_str().unwrap_or_default();
                (name.clone(), Secret::new(text.replace("{session}", value)))
            };
            all.map(one).collect()
        };
        let cookies = given
            .iter()
            .filter_map(|(name, text)| Some(format!("{}={text}", (*name)?)));
        let cookies: Vec<_> = cookies.collect();
        let headers = match cookies.is_empty() {
            true => held("headers"),
            false => vec![("Cookie".into(), Secret::new(cookies.join("; ")))],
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
