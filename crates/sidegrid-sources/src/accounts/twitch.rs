//! Signing in to Twitch with a code that is typed in on its page (device code). Sidegrid is a public client there, so there is no
//! secret of its own. A refresh token of a public client works once: the new one has to be kept before anything else is done.
use super::{NotRenewed, Tokens, now, renewed, send, text, tokens};
use crate::connection::Secret;
use crate::net::{Fail, Pace};
use url::Url;

pub const ID: &str = "https://id.twitch.tv";
pub const API: &str = "https://api.twitch.tv";
/// What Sidegrid is called at Twitch, as in 1.x. It is public, and no key.
pub(crate) const CLIENT: &str = "grn0umkmldaj8vv0km93vvo6cqxeo6";
/// Reading the chat. Whether a channel is live needs no right at all.
const SCOPE: &str = "chat:read";
/// What the buttons for streamers need besides: a clip, a marker with title and category, an ad, and a shout-out. Asked for only while the user
/// has them on.
pub(crate) const RIGHTS: [&str; 4] = [
    "clips:edit",
    "channel:manage:broadcast",
    "channel:edit:commercial",
    "moderator:manage:shoutouts",
];
const CODE_GRANT: &str = "urn:ietf:params:oauth:grant-type:device_code";

/// A code that Twitch gave out. No `Debug`: whoever has `device` gets the tokens.
pub struct Code {
    device: Secret,
    /// The rights that it was asked for with.
    scopes: String,
    /// What the user types in.
    pub code: String,
    /// The page where.
    pub page: String,
    /// Seconds it is good for, and between two asks.
    pub lasts: u64,
    pub every: u64,
}

pub enum Asked {
    /// Nobody typed it in yet.
    Waiting,
    /// It was asked too often.
    Slower,
    Done(Tokens),
    /// Why it is over.
    Over(&'static str),
}

/// Whether this is Twitch's page for codes. The app opens no other.
fn is_own(page: &str) -> bool {
    Url::parse(page).is_ok_and(|url| {
        let is_host = matches!(url.host_str(), Some("twitch.tv" | "www.twitch.tv"));
        url.scheme() == "https" && is_host && url.path() == "/activate"
    })
}

/// `with_buttons`: with the rights that the buttons for streamers need.
pub async fn code(with_buttons: bool) -> Result<Code, String> {
    let rights = RIGHTS.iter().filter(|_| with_buttons);
    let all: Vec<&str> = [SCOPE].iter().chain(rights).copied().collect();
    let scopes = all.join(" ");
    let form = [("client_id", CLIENT), ("scopes", scopes.as_str())];
    let said = send(
        "Twitch",
        &format!("{ID}/oauth2/device"),
        &form,
        Pace::Person,
    )
    .await?;
    let answer = said.json();
    let own = |name| text(&answer, name).to_string();
    let code = Code {
        device: Secret::new(own("device_code")),
        scopes: scopes.clone(),
        code: own("user_code"),
        page: own("verification_uri"),
        lasts: answer["expires_in"].as_u64().unwrap_or(0),
        every: answer["interval"].as_u64().unwrap_or(5).clamp(1, 60),
    };
    let is_code = |c: char| c.is_ascii_alphanumeric() || c == '-';
    let is_good = said.status == 200
        && !code.device.expose().is_empty()
        && (1..=20).contains(&code.code.len())
        && code.code.chars().all(is_code)
        && is_own(&code.page)
        && code.lasts > 0;
    let no = || "Can't get a Twitch code. Try again later.".to_string();
    is_good.then_some(code).ok_or_else(no)
}

/// Whether the code was typed in. When Twitch can't be reached that is as if it wasn't yet. It is asked as often as Twitch says, however
/// it went before.
pub async fn asked(code: &Code) -> Asked {
    let form = [
        ("client_id", CLIENT),
        ("device_code", code.device.expose()),
        ("scopes", code.scopes.as_str()),
        ("grant_type", CODE_GRANT),
    ];
    let said = send("Twitch", &format!("{ID}/oauth2/token"), &form, Pace::Own).await;
    let Ok(said) = said else {
        return Asked::Waiting;
    };
    let answer = said.json();
    if said.status == 200 {
        let done = tokens(&answer, None).map(Asked::Done);
        return done.unwrap_or(Asked::Over("Unexpected Twitch response. Sign in again."));
    }
    let why = [text(&answer, "message"), text(&answer, "error")].join(" ");
    let has = |part: &str| why.to_ascii_lowercase().contains(part);
    if has("authorization_pending") {
        Asked::Waiting
    } else if has("slow_down") {
        Asked::Slower
    } else if has("access_denied") {
        Asked::Over("Twitch sign-in cancelled. Sign in again to connect.")
    } else if has("expired") || has("invalid device code") {
        Asked::Over("Code expired. Sign in again.")
    } else {
        Asked::Over("Twitch sign-in failed. Try again.")
    }
}

pub(super) async fn renew(refresh: &Secret, pace: Pace) -> Result<Tokens, NotRenewed> {
    let form = [
        ("grant_type", "refresh_token"),
        ("refresh_token", refresh.expose()),
        ("client_id", CLIENT),
    ];
    let said = send("Twitch", &format!("{ID}/oauth2/token"), &form, pace).await;
    renewed("Twitch", &said.map_err(NotRenewed::Later)?, refresh)
}

/// Takes back an access token. None: it isn't one any more.
async fn take_back(access: &Secret) -> Option<bool> {
    let form = [("client_id", CLIENT), ("token", access.expose())];
    let said = send(
        "Twitch",
        &format!("{ID}/oauth2/revoke"),
        &form,
        Pace::Person,
    )
    .await;
    match said.map(|said| said.status) {
        Ok(400) => None,
        said => Some(said == Ok(200)),
    }
}

/// Twitch takes back access tokens only. One that has run out leaves the refresh token alive, so that is used up for a last one first.
pub(super) async fn revoke(tokens: &Tokens) -> bool {
    if tokens.until > now()
        && let Some(done) = take_back(&tokens.access).await
    {
        return done;
    }
    match renew(&tokens.refresh, Pace::Person).await {
        Ok(last) => take_back(&last.access).await.unwrap_or(true),
        // It is over there already.
        Err(NotRenewed::Refused) => true,
        Err(NotRenewed::Later(_)) => false,
    }
}

/// What a failure of the network comes down to.
pub(crate) fn why(fail: &Fail) -> super::Not {
    super::Not::from_net(fail, "Twitch")
}
