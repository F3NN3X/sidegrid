//! What is asked of Spotify's Web API with the user's token. Its limit isn't published, and a wait it asks for can be longer than the ones
//! `net` keeps: so the wait is kept here, all of it, and nothing is asked before.
use crate::accounts::spotify::API;
use crate::accounts::{Not, with_token};
use crate::connection::Secret;
use crate::host::Context;
use crate::net::service::{Ask, Said, Sent};
use crate::net::{Fail, NO_CONNECTION, Net, Pace, Reach};
use crate::reading::Asked;
use serde_json::Value;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;
use tokio::time::{Instant, timeout, timeout_at};
use url::Url;

const LARGEST: usize = 2 * 1024 * 1024;
/// When Spotify doesn't say how long.
const USUAL: Duration = Duration::from_secs(60);
/// Nobody waits longer than this for an answer that can't be right.
const LONGEST: Duration = Duration::from_secs(7 * 86_400);
/// The longest that a read may take, once it is asked.
const READ: Duration = Duration::from_secs(8);
/// A press is over by then, with its token, the way there and the answer: whoever pressed waits a second longer.
pub const PRESS: Duration = Duration::from_secs(5);

const NOT_DONE: &str = "Spotify can't be reached. This wasn't done.";
const UNKNOWN: &str = "Spotify didn't say whether this was done. Look before you try again.";

/// Below this are the playlists, whoever made them.
pub const PLAYLISTS: &str = "/playlists/";

const NO_PREMIUM: &str = "Spotify allows this only with Premium.";
const NOT_ALLOWED: &str = "This Spotify account can't use your app. Add it in your app, under User Management, or use the account you made the app with.";
/// What Spotify made itself is closed to apps.
const CLOSED: &str = "Spotify doesn't show apps what is in this playlist. Play still works.";
const NOT_NOW: &str = "Spotify doesn't allow this right now.";
pub const NOWHERE: &str = "Spotify isn't open on any device. Open it, or choose a device.";

/// The wait Spotify asked for, and the user's app it is for. It outlives the connection: another sign-in to the same app has it too.
#[derive(Default)]
pub struct Break(Mutex<Option<(String, Instant)>>);

impl Break {
    fn begin(&self, client: &str, after: Option<&str>) {
        let time = after.and_then(|text| text.trim().parse().ok());
        let time = time.map_or(USUAL, Duration::from_secs).min(LONGEST);
        // It counts whole seconds.
        let until = Instant::now() + time + Duration::from_secs(1);
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some((client.into(), until));
    }

    /// How long nothing is asked for this app.
    pub fn left(&self, client: &str) -> Option<Duration> {
        let own = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let (_, until) = own.as_ref().filter(|(of, _)| of == client)?;
        until
            .checked_duration_since(Instant::now())
            .filter(|left| !left.is_zero())
    }
}

/// When it is over, by the clock of this PC.
pub fn said(left: Duration) -> String {
    let now = jiff::Zoned::now();
    let until = now.saturating_add(jiff::SignedDuration::try_from(left).unwrap_or_default());
    let how = if until.date() == now.date() {
        "%H:%M"
    } else {
        "%-d %B, %H:%M"
    };
    format!("Spotify wants a break until {}.", until.strftime(how))
}

/// Who asks.
#[derive(Clone, Copy)]
pub struct Api<'a> {
    pub context: &'a Context,
    pub id: &'a str,
    pub client: &'a str,
    pub rest: &'a Break,
    /// The press that this is for. None: a read of its own.
    pub press: Option<&'a Asked>,
}

/// How one is asked: `GET`, or what `PUT`, `POST` and `DELETE` send.
#[derive(Clone, Copy)]
pub enum How<'a> {
    Get,
    Do(&'a str, Option<&'a Value>),
}

fn why(said: &Said) -> Not {
    let answer = said.json();
    let reason = answer["error"]["reason"].as_str().unwrap_or_default();
    let message = answer["error"]["message"].as_str().or_else(|| {
        // Some refusals are no JSON.
        std::str::from_utf8(&said.body).ok()
    });
    let message = message.unwrap_or_default().to_ascii_lowercase();
    let has = |part: &str| message.contains(part);
    match said.status {
        401 => Not::Token,
        403 if reason == "PREMIUM_REQUIRED" || has("premium") => Not::Said(NO_PREMIUM.into()),
        403 if has("not registered") || has("not be registered") => Not::Said(NOT_ALLOWED.into()),
        403 if has("scope") => Not::Said("Sign in to Spotify again under Data sources.".into()),
        403 => Not::Said(NOT_NOW.into()),
        404 if reason == "NO_ACTIVE_DEVICE" || has("device") => Not::Gone,
        status => Not::Said(format!("Spotify returned error {status}.")),
    }
}

impl Api<'_> {
    /// Asks, unless Spotify wants a break. None: it answered with nothing, which is an answer too. `path` is below what is the user's, or
    /// begins with `/`.
    pub async fn call(
        &self,
        how: How<'_>,
        path: &str,
        query: &[(&str, &str)],
    ) -> Result<Option<Value>, Not> {
        // Whether something is on its way that can't be taken back.
        let sent = AtomicBool::new(false);
        let once = |token| self.once(token, how, path, query, &sent);
        let work = with_token(self.context, "spotify", self.id, once);
        let Some(press) = self.press else {
            return work.await;
        };
        let went = timeout_at(press.at + PRESS, work).await;
        went.unwrap_or_else(|_| {
            let is_sent = sent.load(Ordering::Relaxed);
            Err(Not::Said(if is_sent { UNKNOWN } else { NOT_DONE }.into()))
        })
    }

    async fn once(
        &self,
        token: Secret,
        how: How<'_>,
        path: &str,
        query: &[(&str, &str)],
        sent: &AtomicBool,
    ) -> Result<Option<Value>, Not> {
        if let Some(left) = self.rest.left(self.client) {
            return Err(Not::Said(said(left)));
        }
        let bad = |_| Not::Said("This can't be asked of Spotify.".into());
        let below = if path.starts_with('/') { "" } else { "/me/" };
        let mut url = Url::parse(&format!("{API}/v1{below}{path}")).map_err(bad)?;
        if !query.is_empty() {
            url.query_pairs_mut().extend_pairs(query);
        }
        let bearer = format!("Bearer {}", token.expose());
        // Whoever pressed was told that it wasn't done, so nothing may be done any more.
        let go = || {
            let is_over = |press: &Asked| press.is_gone() || Instant::now() >= press.at + PRESS;
            let may = !self.press.is_some_and(is_over);
            sent.store(may && matches!(how, How::Do(..)), Ordering::Relaxed);
            may
        };
        let ask = Ask {
            headers: &[("Authorization", bearer.as_str())],
            sent: match how {
                How::Get => None,
                How::Do(method, body) => Some(Sent::Json(method, body)),
            },
            pace: Pace::Own,
            largest: LARGEST,
            go: Some(&go),
            longest: Some(READ),
            // The wait is read here, and an answer without a body is one.
            takes_any: true,
            ..Ask::of(url)
        };
        let answer = Net::shared().map_err(Not::Said)?.service(&ask).await;
        let is_sent = sent.swap(false, Ordering::Relaxed);
        let answer = answer.map_err(|fail| match &fail {
            Fail::Error(why) if is_sent && why != NO_CONNECTION => Not::Said(UNKNOWN.into()),
            fail => Not::from_net(fail, "Spotify"),
        })?;
        match answer.status {
            200..=299 if !answer.is_whole => Err(Not::Said("Spotify's answer was cut off.".into())),
            200..=299 => Ok(Some(answer.json()).filter(|answer| !answer.is_null())),
            429 => {
                self.rest.begin(self.client, answer.header("retry-after"));
                let left = self.rest.left(self.client).unwrap_or(USUAL);
                Err(Not::Said(said(left)))
            }
            404 if path.starts_with(PLAYLISTS) => Err(Not::Said(CLOSED.into())),
            _ => Err(why(&answer)),
        }
    }
}

/// Whether a picture is one of Spotify's own, so that nothing else is asked for what an answer says.
fn is_own(url: &Url) -> bool {
    let host = url.host_str().unwrap_or_default();
    url.scheme() == "https"
        && [".scdn.co", ".spotifycdn.com"]
            .iter()
            .any(|end| host.ends_with(end))
}

/// A cover, as it is. It needs no token, and is kept in memory only.
pub async fn cover(address: &str) -> Option<Vec<u8>> {
    let url = Url::parse(address).ok().filter(is_own)?;
    let net = Net::shared().ok()?;
    let largest = crate::host::PICTURE_LARGEST;
    let got = net.get(&url, Reach::Public, "image/*", None, largest);
    let got = timeout(READ, got).await.ok()?.ok()?;
    match got {
        crate::net::Answer::New(got) => Some(got.body),
        crate::net::Answer::Same { .. } => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_spotifys_own_pictures_are_fetched() {
        let is = |address: &str| is_own(&Url::parse(address).expect("an address"));
        assert!(is("https://i.scdn.co/image/ab67"));
        assert!(is("https://image-cdn-ak.spotifycdn.com/image/ab67"));
        for wrong in [
            "http://i.scdn.co/image/ab67",
            "https://scdn.co.example/image",
            "https://evilscdn.co/image",
            "https://192.168.1.1/image",
        ] {
            assert!(!is(wrong), "{wrong}");
        }
    }

    #[test]
    fn a_refusal_says_what_the_user_can_do() {
        let said = |status, body: &str| {
            why(&Said {
                headers: Default::default(),
                status,
                is_whole: true,
                body: body.as_bytes().to_vec(),
            })
        };
        let premium = r#"{"error":{"status":403,"message":"x","reason":"PREMIUM_REQUIRED"}}"#;
        assert_eq!(said(403, premium), Not::Said(NO_PREMIUM.into()));
        let stranger =
            "User not registered in the Developer Dashboard. Check settings on developer.";
        assert_eq!(said(403, stranger), Not::Said(NOT_ALLOWED.into()));
        let rule = r#"{"error":{"status":403,"message":"Player command failed: Restriction violated","reason":"UNKNOWN"}}"#;
        assert_eq!(said(403, rule), Not::Said(NOT_NOW.into()));
        let nowhere = r#"{"error":{"status":404,"message":"x","reason":"NO_ACTIVE_DEVICE"}}"#;
        assert_eq!(said(404, nowhere), Not::Gone);
        assert_eq!(said(401, "{}"), Not::Token);
    }

    #[tokio::test(start_paused = true)]
    async fn a_break_of_many_hours_is_kept_to_its_end_and_only_for_that_app() {
        let rest = Break::default();
        rest.begin("one", Some("20000"));
        tokio::time::sleep(Duration::from_secs(19_999)).await;
        assert!(rest.left("one").is_some() && rest.left("two").is_none());
        tokio::time::sleep(Duration::from_secs(3)).await;
        assert!(rest.left("one").is_none());
    }
}
