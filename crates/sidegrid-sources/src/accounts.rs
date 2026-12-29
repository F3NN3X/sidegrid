//! Signing in to a service, and staying signed in: what is asked of Twitch, Google, Steam, Discord and Spotify for that, and nothing of where
//! a token is kept. That is the server's, which is the only one that has a refresh token. A source asks it for a token each time it needs one.
//!
//! Nothing here says what a token, a key or a code is: not in an error, and not in `Debug`.
pub mod discord;
pub mod google;
pub mod spotify;
pub mod steam;
pub mod twitch;

use crate::connection::{Connection, Secret};
use crate::deck;
use crate::host::Context;
use crate::net::service::{Ask, Said, Sent};
use crate::net::{Fail, Net, Pace};
use crate::sensors::infopanel;
use base64::prelude::*;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::future::Future;
use std::time::Duration;
use tokio::time::{Instant, timeout};
use url::Url;

/// The secrets of a sign-in, by the names they are kept under.
pub const ACCESS: &str = "access";
pub const REFRESH: &str = "refresh";
/// An answer to a sign-in is small.
const LARGEST: usize = 256 * 1024;
/// The longest that anything here takes, with the wait for its turn: when the server stops it waits for a token that is on its way.
pub const LONGEST: Duration = Duration::from_secs(8);

/// What a sign-in gives.
#[derive(Debug, Clone, PartialEq)]
pub struct Tokens {
    pub access: Secret,
    pub refresh: Secret,
    /// When the access token runs out by this PC's clock, in milliseconds since 1970.
    pub until: i64,
    /// When the user signed in, by the same clock. A new token of the same sign-in has the old day. None: it was before this was kept.
    pub since: Option<i64>,
    /// What the user allowed, in the service's own words. None: it isn't kept for this service, or wasn't yet.
    pub rights: Option<String>,
}

/// Why there is no new token.
#[derive(Debug, Clone, PartialEq)]
pub enum NotRenewed {
    /// The service takes the sign-in no more. Asking again changes nothing.
    Refused,
    /// It couldn't be asked: why, in a sentence.
    Later(String),
}

/// Why a source gets no token.
#[derive(Debug, Clone, PartialEq)]
pub enum NoToken {
    /// Nobody is signed in, or not any more.
    SignedOut,
    /// Not right now: why, in a sentence.
    Later(String),
}

/// What the server made for one sign-in, so that only its own answer is taken.
#[derive(Clone)]
pub struct Ticket {
    /// Where the browser comes back to, on this PC.
    pub back: String,
    pub state: String,
    pub verifier: String,
}

/// Where each secret of a source goes: it is sealed for that address and no other. None for a source that keeps none here.
pub fn goes_to(source: &str, secret: &str) -> Option<&'static str> {
    Some(match (source, secret) {
        ("twitch", ACCESS) => twitch::API,
        ("twitch", REFRESH) => twitch::ID,
        ("youtube", ACCESS) => google::API,
        ("youtube", REFRESH | google::SECRET) => google::TOKEN,
        ("steam", steam::KEY) => steam::API,
        ("discord", ACCESS | REFRESH) => discord::HOST,
        ("spotify", ACCESS) => spotify::API,
        ("spotify", REFRESH) => spotify::TOKEN,
        ("deck", deck::KEY) => deck::PLACE,
        // On this PC and nowhere else, at whichever port it has.
        ("infopanel", infopanel::KEY) => "http://127.0.0.1",
        _ => return None,
    })
}

/// New tokens for the refresh token of this connection. The old one may be worth nothing after this.
pub async fn renew(
    source: &str,
    connection: &Connection,
    refresh: &Secret,
) -> Result<Tokens, NotRenewed> {
    match source {
        "twitch" => twitch::renew(refresh, Pace::Own).await,
        "youtube" => google::renew(connection, refresh).await,
        "discord" => discord::renew(connection, refresh).await,
        "spotify" => spotify::renew(connection, refresh).await,
        _ => Err(NotRenewed::Refused),
    }
}

/// Tells the service that these are not wanted any more. Whether they are worth nothing now. `client`: the user's own app, for a service
/// that wants to know which.
pub async fn revoke(source: &str, client: &str, tokens: &Tokens) -> bool {
    let done = async {
        match source {
            "twitch" => twitch::revoke(tokens).await,
            "youtube" => google::revoke(&tokens.refresh).await,
            "discord" => discord::revoke(client, &tokens.refresh).await,
            // It has nothing to ask for that: the user does it there.
            "spotify" => false,
            _ => true,
        }
    };
    timeout(LONGEST, done).await.unwrap_or(false)
}

/// What the user can do themselves when that didn't work.
pub fn not_revoked(source: &str) -> &'static str {
    match source {
        "twitch" => "Couldn't revoke Twitch access. Remove Sidegrid in Twitch Connections.",
        "discord" => {
            "Couldn't revoke Discord access. Remove your app in Discord, under User Settings > Authorized Apps."
        }
        "spotify" => {
            "Sidegrid deleted its Spotify sign-in. To end it at Spotify too, remove your app at spotify.com/account/apps."
        }
        "infopanel" => {
            "Sidegrid deleted its local key. Revoke it in the InfoPanel 2 editor. A pasted token keeps all its permissions until then."
        }
        _ => {
            "Couldn't revoke Google access. Remove Sidegrid from linked apps in your Google Account."
        }
    }
}

/// What a page or a program is told of the verifier (PKCE): only who has that one can trade the code.
fn challenge(verifier: &str) -> String {
    BASE64_URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

fn now() -> i64 {
    jiff::Timestamp::now().as_millisecond()
}

fn text<'a>(answer: &'a Value, name: &str) -> &'a str {
    answer[name].as_str().unwrap_or_default()
}

/// The tokens in an answer. Without a new refresh token the old one stays.
fn tokens(answer: &Value, old: Option<&Secret>) -> Option<Tokens> {
    let is_one = |t: &&str| !t.is_empty() && t.bytes().all(|b| b.is_ascii_graphic());
    let new = |name: &str| Some(text(answer, name)).filter(is_one).map(Secret::new);
    let seconds = answer["expires_in"].as_i64().unwrap_or(3600);
    Some(Tokens {
        access: new("access_token")?,
        refresh: new("refresh_token").or_else(|| old.cloned())?,
        until: now() + seconds.clamp(60, 90 * 86_400) * 1000,
        since: Some(now()),
        rights: None,
    })
}

/// Sends a form to where a service signs in, or why it can't be reached. Half of the time is kept for the answer: a refresh that was
/// sent and not waited for can cost the sign-in.
async fn send(service: &str, url: &str, form: &[(&str, &str)], pace: Pace) -> Result<Said, String> {
    let net = Net::shared()?;
    let url = Url::parse(url).map_err(|_| "This address can't be used.")?;
    let ask = Ask {
        headers: &[("Accept", "application/json")],
        sent: Some(Sent::Form(form)),
        pace,
        largest: LARGEST,
        by: Some(Instant::now() + LONGEST / 2),
        ..Ask::of(url)
    };
    let said = timeout(LONGEST, net.service(&ask)).await;
    let said = said.unwrap_or_else(|_| Err(Fail::Error("it did not answer in time".into())));
    said.map_err(|fail| match pace {
        Pace::Person => fail.once(service),
        _ => fail.of(service),
    })
}

/// Whether the message of an answer has this in it.
fn says(answer: &Value, what: &str) -> bool {
    text(answer, "message").to_ascii_lowercase().contains(what)
}

/// Whether it is the refresh token itself that the service doesn't take any more. Only that ends a sign-in: anything else that is wrong
/// can be put right, and then the same token works. Twitch has no word for it but its message, or a 401 of its own that blames no client.
fn is_refused(answer: &Value) -> bool {
    text(answer, "error") == "invalid_grant"
        || says(answer, "refresh token")
        || (answer["status"] == 401 && !says(answer, "client"))
}

/// What came of asking for new tokens.
fn renewed(service: &str, said: &Said, old: &Secret) -> Result<Tokens, NotRenewed> {
    let answer = said.json();
    match said.status {
        200 => tokens(&answer, Some(old)).ok_or_else(|| {
            let say = format!("Unexpected response from {service}. Check the connection.");
            NotRenewed::Later(say)
        }),
        400 | 401 if is_refused(&answer) => Err(NotRenewed::Refused),
        400 | 401 if text(&answer, "error") == "invalid_client" || says(&answer, "client") => {
            let say = format!(
                "{service} rejected the client ID or secret. If you entered them yourself, check both. You stay signed in."
            );
            Err(NotRenewed::Later(say))
        }
        status => {
            let say = format!("{service} returned error {status}. Retrying automatically.");
            Err(NotRenewed::Later(say))
        }
    }
}

/// The same for an app of the user's own that has no secret. Only what says that this sign-in is over ends it: a client that is refused is
/// one the user can still put right, and `wrong_client` says how.
fn only_over(
    service: &str,
    wrong_client: &str,
    said: &Said,
    old: &Secret,
) -> Result<Tokens, NotRenewed> {
    let answer = said.json();
    let later = |say: String| Err(NotRenewed::Later(say));
    match (said.status, text(&answer, "error")) {
        (200, _) => tokens(&answer, Some(old)).map_or_else(
            || {
                later(format!(
                    "Unexpected answer from {service}. Retrying automatically."
                ))
            },
            Ok,
        ),
        (400 | 401, "invalid_grant") => Err(NotRenewed::Refused),
        (400 | 401, "invalid_client") => later(wrong_client.into()),
        (status, _) => later(format!(
            "{service} returned error {status}. Retrying automatically."
        )),
    }
}

/// Why something that needs a token didn't work.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Not {
    /// The token isn't taken.
    Token,
    /// The server knows, and says so itself.
    SignedOut,
    /// It wasn't asked: a wait after the last failure is on.
    Waiting,
    /// The daily quota is used up.
    Quota,
    /// What was asked about is over.
    Gone,
    /// Why, in a sentence.
    Said(String),
}

impl Not {
    pub(crate) fn from_net(fail: &crate::net::Fail, service: &str) -> Self {
        match fail {
            crate::net::Fail::Wait(_) => Self::Waiting,
            fail => Self::Said(fail.of(service)),
        }
    }
}

impl From<NoToken> for Not {
    fn from(why: NoToken) -> Self {
        match why {
            NoToken::SignedOut => Self::SignedOut,
            NoToken::Later(say) => Self::Said(say),
        }
    }
}

/// Asks with the token of a connection of `source`. When that isn't taken: once more with a new one.
pub(crate) async fn with_token<T, F>(
    context: &Context,
    source: &str,
    id: &str,
    ask: impl Fn(Secret) -> F,
) -> Result<T, Not>
where
    F: Future<Output = Result<T, Not>>,
{
    let mut token = context.token(source, id, None).await?;
    for _ in 0..2 {
        match ask(token.clone()).await {
            Err(Not::Token) => token = context.token(source, id, Some(&token)).await?,
            done => return done,
        }
    }
    Err(Not::Waiting)
}

/// Does this for as long as the first connection of each source is the one in `saved`, which is what `work` goes by. None: one is another
/// by now, or the source is to stop.
pub(crate) async fn while_same<T>(
    context: &Context,
    sources: &[&str],
    saved: &[Option<Connection>],
    work: impl Future<Output = T>,
) -> Option<T> {
    let is_same = || {
        let first = |source: &&str| context.connections_of(source).into_iter().next();
        sources.iter().map(first).eq(saved.iter().cloned())
    };
    let other = async {
        // Before it is looked at, so that no change falls in between.
        let mut changes = context.changes();
        while is_same() {
            if changes.changed().await.is_err() {
                std::future::pending::<()>().await;
            }
        }
    };
    tokio::select! {
        biased;
        () = context.stopped() => None,
        () = other => None,
        done = work => Some(done),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_refusal_is_the_services_own_and_an_old_refresh_token_stays() {
        let said = |status, body: &str| Said {
            headers: Default::default(),
            status,
            is_whole: true,
            body: body.as_bytes().to_vec(),
        };
        let old = Secret::new("old");
        let new = json!({ "access_token": "a", "expires_in": 3600 }).to_string();
        let done = renewed("X", &said(200, &new), &old).expect("new ones");
        assert!(done.refresh == old && done.until > now() + 3_500_000);
        assert!(!format!("{done:?}").contains("old"));
        let refused = renewed("X", &said(400, r#"{"error":"invalid_grant"}"#), &old);
        assert_eq!(refused, Err(NotRenewed::Refused));
        for (status, message) in [(400, "Invalid refresh token"), (401, "invalid token")] {
            let body = json!({ "status": status, "message": message }).to_string();
            let refused = renewed("X", &said(status, &body), &old);
            assert_eq!(refused, Err(NotRenewed::Refused), "{message}");
        }
        let client = "X rejected the client ID or secret. If you entered them yourself, check both. You stay signed in.";
        for (status, body) in [
            (401, r#"{"error":"invalid_client"}"#),
            (400, r#"{"status":400,"message":"invalid client"}"#),
            (401, r#"{"status":401,"message":"invalid client secret"}"#),
        ] {
            let later = renewed("X", &said(status, body), &old);
            assert_eq!(later, Err(NotRenewed::Later(client.into())), "{body}");
        }
        for (status, body) in [
            (400, "<html>"),
            (400, r#"{"error":"invalid_request"}"#),
            (401, "{}"),
            (403, "{}"),
            (200, "{}"),
        ] {
            let later = renewed("X", &said(status, body), &old);
            assert!(matches!(later, Err(NotRenewed::Later(_))), "{status}");
        }
    }

    #[test]
    fn without_a_secret_only_a_sign_in_that_is_over_signs_out() {
        let old = Secret::new("old");
        let said = |status, body: &str| {
            let said = Said {
                headers: Default::default(),
                status,
                is_whole: true,
                body: body.as_bytes().to_vec(),
            };
            only_over("X", "Copy it again.", &said, &old)
        };
        let over = said(400, r#"{"error":"invalid_grant"}"#);
        assert_eq!(over, Err(NotRenewed::Refused));
        for (status, body) in [
            (401, r#"{"error":"invalid_client"}"#),
            (400, r#"{"error":"invalid_request"}"#),
            (401, "{}"),
            (429, "{}"),
            (200, "{}"),
        ] {
            assert!(
                matches!(said(status, body), Err(NotRenewed::Later(_))),
                "{body}"
            );
        }
    }
}
