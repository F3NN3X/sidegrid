//! Signing in to Spotify on its own page, which sends the browser back to this PC with a code (`state` and PKCE). The app is the user's
//! own, and there is no secret: PKCE stands in for it. Spotify has no way to take a sign-in back from here.
use super::{NotRenewed, Ticket, Tokens, challenge, only_over, send, text, tokens};
use crate::connection::{Connection, Secret};
use crate::net::Pace;
use serde_json::Value;
use url::Url;

const PAGE: &str = "https://accounts.spotify.com/authorize";
pub const TOKEN: &str = "https://accounts.spotify.com";
pub const API: &str = "https://api.spotify.com";
/// The user's app: a plain field.
pub const CLIENT: &str = "client";
/// What plays, the buttons, the user's own Liked Songs and their playlists. No name and no e-mail address.
const SCOPE: &str = "user-read-playback-state user-modify-playback-state user-library-read user-library-modify playlist-read-private";
/// The one for playlists. A sign-in from before there were any here hasn't got it, and goes on without.
pub const PLAYLISTS: &str = "playlist-read-private";
/// A sign-in is over so long after it, however often it was renewed.
pub const LASTS: i64 = 180 * DAY;
/// So long before that it is said.
pub const SAID: i64 = 14 * DAY;
pub const DAY: i64 = 86_400_000;

const WRONG_CLIENT: &str = "Spotify doesn't know this Client ID. Copy it again from your app.";

fn client(connection: &Connection) -> &str {
    connection.text(CLIENT).unwrap_or_default()
}

/// The page where the user says yes. The address has nothing secret in it: `state` only says that the answer is to this.
pub fn page(connection: &Connection, ticket: &Ticket) -> Result<String, String> {
    let challenge = challenge(&ticket.verifier);
    let all = [
        ("client_id", client(connection)),
        ("redirect_uri", &ticket.back),
        ("response_type", "code"),
        ("scope", SCOPE),
        ("state", &ticket.state),
        ("code_challenge", &challenge),
        ("code_challenge_method", "S256"),
    ];
    let url = Url::parse_with_params(PAGE, all);
    url.map(String::from)
        .map_err(|_| "This Client ID can't be used.".into())
}

/// Trades the code that came back for tokens.
pub async fn trade(
    connection: &Connection,
    ticket: &Ticket,
    code: &str,
) -> Result<Tokens, &'static str> {
    let form = [
        ("grant_type", "authorization_code"),
        ("code", code),
        ("client_id", client(connection)),
        ("redirect_uri", &ticket.back),
        ("code_verifier", &ticket.verifier),
    ];
    let url = format!("{TOKEN}/api/token");
    let said = send("Spotify", &url, &form, Pace::Person).await;
    let said = said.map_err(|_| "Spotify can't be reached. Sign in again.")?;
    let answer = said.json();
    match (said.status, text(&answer, "error")) {
        (200, _) => tokens(&answer, None)
            // It doesn't have to say so when it is all that was asked for.
            .map(|new| with_rights(new, &answer, Some(SCOPE)))
            .ok_or("Unexpected answer from Spotify. Sign in again."),
        (_, "invalid_client") => Err(WRONG_CLIENT),
        _ => Err("Spotify sign-in failed. Try again."),
    }
}

fn with_rights(new: Tokens, answer: &Value, or: Option<&str>) -> Tokens {
    let said = answer["scope"].as_str().filter(|said| said.len() < 1000);
    let rights = said.or(or).map(str::to_string);
    Tokens { rights, ..new }
}

pub(super) async fn renew(connection: &Connection, refresh: &Secret) -> Result<Tokens, NotRenewed> {
    let form = [
        ("grant_type", "refresh_token"),
        ("refresh_token", refresh.expose()),
        ("client_id", client(connection)),
    ];
    let url = format!("{TOKEN}/api/token");
    let said = send("Spotify", &url, &form, Pace::Own).await;
    let said = said.map_err(NotRenewed::Later)?;
    let new = only_over("Spotify", WRONG_CLIENT, &said, refresh)?;
    Ok(with_rights(new, &said.json(), None))
}
