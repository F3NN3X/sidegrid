//! Signing in to Discord: the program on this PC asks the user, over its pipe, and gives a code that is traded for tokens on the web. The
//! app is the user's own. It is a public client, so there is no secret, and PKCE stands in for it.
use super::{NotRenewed, Ticket, Tokens, challenge, send, text, tokens};
use crate::connection::{Connection, Secret};
use crate::discord::link::{CANCELLED, Fail, Line, REDIRECT, SCOPE, find};
use crate::discord::place;
use crate::net::Pace;
use crate::net::service::Said;
use serde_json::json;
use std::time::Duration;

/// Where the tokens are given out. The access token goes to Discord on this PC, and here only to be taken back.
pub const HOST: &str = "https://discord.com";
/// The user's app: a plain field.
pub const CLIENT: &str = "client";
/// The address the user puts in their app, whatever our port is: Discord wants one, and with its program never opens it.
pub const BACK: &str = "http://127.0.0.1:3922/sign-in/back";
/// Who the user is, who is in their call, and their own mute. Nothing of messages.
const SCOPES: [&str; 4] = ["rpc", "identify", "rpc.voice.read", "rpc.voice.write"];
/// How long the user has to answer. Whoever asks can end it sooner.
const PATIENCE: Duration = Duration::from_secs(5 * 60);

const PUBLIC: &str = "Turn on Public Client in your app, under OAuth2. Then sign in again.";

fn client(connection: &Connection) -> &str {
    connection.text(CLIENT).unwrap_or_default()
}

/// Has Discord ask the user, and gives the code for it. What reads Discord lets go of it for that long.
pub async fn code(connection: &Connection, ticket: &Ticket) -> Result<Secret, String> {
    let no_place = || Fail::NotRunning.say();
    let place = place::place().ok_or_else(no_place)?;
    let line = Line::of(&place);
    let _first = line.first();
    let _turn = line.turn().await;
    let mut link = find(&place, client(connection), None).await.map_err(say)?;
    let with = json!({
        "client_id": client(connection),
        "scopes": SCOPES,
        "code_challenge": challenge(&ticket.verifier),
        "code_challenge_method": "S256",
    });
    let said = link.ask("AUTHORIZE", with, None, PATIENCE).await;
    let said = said.map_err(say)?;
    let code = Some(text(&said, "code")).filter(|code| !code.is_empty());
    code.map(Secret::new)
        .ok_or_else(|| "Unexpected answer from Discord. Sign in again.".into())
}

fn say(why: Fail) -> String {
    match why {
        Fail::NotRunning => "Discord isn't running on this PC. Start it, then sign in.".into(),
        Fail::Slow => "The sign-in took too long. Try again.".into(),
        Fail::Busy => {
            "Another program is using Discord's connection. Close it, then sign in.".into()
        }
        Fail::Lost | Fail::Strange | Fail::Token => {
            "Discord ended the connection. Sign in again.".into()
        }
        Fail::No(CANCELLED) => "Sign-in cancelled. Sign in again to connect.".into(),
        Fail::No(REDIRECT) => {
            "The address under Redirects is missing or different in your app. Copy it again.".into()
        }
        Fail::No(SCOPE) => {
            "Discord didn't allow this. Use an app of your own account, not of a team.".into()
        }
        Fail::No(number) => format!("Discord couldn't sign you in (error {number}). Try again."),
        Fail::Client | Fail::Denied => why.say(),
    }
}

/// Trades the code for tokens.
pub async fn trade(
    connection: &Connection,
    ticket: &Ticket,
    code: &Secret,
) -> Result<Tokens, &'static str> {
    let form = [
        ("grant_type", "authorization_code"),
        ("code", code.expose()),
        ("client_id", client(connection)),
        ("redirect_uri", BACK),
        ("code_verifier", &ticket.verifier),
    ];
    let said = send(
        "Discord",
        &format!("{HOST}/api/oauth2/token"),
        &form,
        Pace::Person,
    )
    .await;
    let said = said.map_err(|_| "Discord's website can't be reached. Sign in again.")?;
    let answer = said.json();
    match (said.status, text(&answer, "error")) {
        (200, _) => tokens(&answer, None).ok_or("Unexpected answer from Discord. Sign in again."),
        (_, "invalid_client") => Err(PUBLIC),
        (_, "invalid_request") if text(&answer, "error_description").contains("redirect_uri") => {
            Err("The address under Redirects is missing or different in your app. Copy it again.")
        }
        _ => Err("Discord sign-in failed. Try again."),
    }
}

pub(super) async fn renew(connection: &Connection, refresh: &Secret) -> Result<Tokens, NotRenewed> {
    let form = [
        ("grant_type", "refresh_token"),
        ("refresh_token", refresh.expose()),
        ("client_id", client(connection)),
    ];
    let said = send(
        "Discord",
        &format!("{HOST}/api/oauth2/token"),
        &form,
        Pace::Own,
    )
    .await;
    renewed(&said.map_err(NotRenewed::Later)?, refresh)
}

/// Only what says that this sign-in is over ends it. A client that is refused is one the user can still put right.
fn renewed(said: &Said, old: &Secret) -> Result<Tokens, NotRenewed> {
    let answer = said.json();
    let later = |say: String| Err(NotRenewed::Later(say));
    match (said.status, text(&answer, "error")) {
        (200, _) => tokens(&answer, Some(old)).map_or_else(
            || later("Unexpected answer from Discord. Retrying automatically.".into()),
            Ok,
        ),
        (400 | 401, "invalid_grant") => Err(NotRenewed::Refused),
        (400 | 401, "invalid_client") => {
            later("Turn on Public Client in your app, under OAuth2.".into())
        }
        (status, _) => later(format!(
            "Discord returned error {status}. Retrying automatically."
        )),
    }
}

/// Takes the sign-in back. The refresh token takes the other one with it.
pub(super) async fn revoke(client: &str, refresh: &Secret) -> bool {
    let form = [
        ("token", refresh.expose()),
        ("token_type_hint", "refresh_token"),
        ("client_id", client),
    ];
    let said = send(
        "Discord",
        &format!("{HOST}/api/oauth2/token/revoke"),
        &form,
        Pace::Person,
    )
    .await;
    said.is_ok_and(|said| said.status == 200)
}

#[test]
fn only_a_sign_in_that_is_over_signs_out() {
    let old = Secret::new("old");
    let said = |status, body: &str| {
        let said = Said {
            headers: Default::default(),
            status,
            is_whole: true,
            body: body.as_bytes().to_vec(),
        };
        renewed(&said, &old)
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
