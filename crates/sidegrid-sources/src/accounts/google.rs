//! Signing in to Google on its own page, which sends the browser back to this PC with a code (`state` and PKCE). The client is the
//! user's own, as in 1.x: YouTube gives each one a quota of its own.
use super::{NotRenewed, Ticket, Tokens, renewed, send, text, tokens};
use crate::connection::{Connection, Secret};
use crate::net::Pace;
use base64::prelude::*;
use sha2::{Digest, Sha256};
use url::Url;

const PAGE: &str = "https://accounts.google.com/o/oauth2/v2/auth";
pub const TOKEN: &str = "https://oauth2.googleapis.com";
pub const API: &str = "https://www.googleapis.com";
/// The two parts of a client: a plain field and a secret.
pub const CLIENT: &str = "client";
pub const SECRET: &str = "secret";
/// Reading, and nothing else. Google's page for `liveChatMessages.list` takes it, so 1.x's `force-ssl` isn't needed.
const SCOPE: &str = "https://www.googleapis.com/auth/youtube.readonly";

/// The page where the user says yes. The address has nothing secret in it: `state` only says that the answer is to this.
pub fn page(connection: &Connection, ticket: &Ticket) -> Result<String, String> {
    let client = connection.text(CLIENT).unwrap_or_default();
    let digest = Sha256::digest(ticket.verifier.as_bytes());
    let challenge = BASE64_URL_SAFE_NO_PAD.encode(digest);
    let all = [
        ("client_id", client),
        ("redirect_uri", &ticket.back),
        ("response_type", "code"),
        ("scope", SCOPE),
        ("state", &ticket.state),
        ("code_challenge", &challenge),
        ("code_challenge_method", "S256"),
        // So that there is a refresh token, also when the user said yes before.
        ("access_type", "offline"),
        ("prompt", "consent"),
    ];
    let url = Url::parse_with_params(PAGE, all);
    url.map(String::from)
        .map_err(|_| "This client ID can't be used.".into())
}

fn secret(connection: &Connection) -> &str {
    connection.secrets.get(SECRET).map_or("", Secret::expose)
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
        ("client_id", connection.text(CLIENT).unwrap_or_default()),
        ("client_secret", secret(connection)),
        ("redirect_uri", &ticket.back),
        ("code_verifier", &ticket.verifier),
    ];
    let said = send("Google", &format!("{TOKEN}/token"), &form, Pace::Person).await;
    let said = said.map_err(|_| "Google can't be reached. Sign in again.")?;
    let answer = said.json();
    match (said.status, text(&answer, "error")) {
        (200, _) => tokens(&answer, None).ok_or("Unexpected Google response. Sign in again."),
        (_, "invalid_client") => {
            Err("Google rejected the client ID or secret. Check both in your Google project.")
        }
        _ => Err("Google sign-in failed. Try again."),
    }
}

pub(super) async fn renew(connection: &Connection, refresh: &Secret) -> Result<Tokens, NotRenewed> {
    let form = [
        ("grant_type", "refresh_token"),
        ("refresh_token", refresh.expose()),
        ("client_id", connection.text(CLIENT).unwrap_or_default()),
        ("client_secret", secret(connection)),
    ];
    let said = send("Google", &format!("{TOKEN}/token"), &form, Pace::Own).await;
    renewed("Google", &said.map_err(NotRenewed::Later)?, refresh)
}

/// Takes back all that the user allowed this client, whichever token it is. Also one that ran out, so there is nothing to renew first.
pub(super) async fn revoke(refresh: &Secret) -> bool {
    let form = [("token", refresh.expose())];
    let said = send("Google", &format!("{TOKEN}/revoke"), &form, Pace::Person).await;
    said.is_ok_and(|said| match said.status {
        200 => true,
        // The user did it there already.
        400 => text(&said.json(), "error") == "invalid_token",
        _ => false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_is_asked_only_for_reading_and_with_the_challenge() {
        let ticket = Ticket {
            back: "http://127.0.0.1:1/sign-in/back".into(),
            state: "st".into(),
            // RFC 7636, appendix B.
            verifier: "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk".into(),
        };
        let connection = Connection::new("y", "Y")
            .with_field(CLIENT, "cid")
            .with_secret(SECRET, "hush");
        let page = Url::parse(&page(&connection, &ticket).expect("a page")).expect("an address");
        let has = |name: &str, is: &str| page.query_pairs().any(|(n, v)| n == name && v == is);
        assert_eq!(page.host_str(), Some("accounts.google.com"));
        assert!(has(
            "code_challenge",
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        ));
        assert!(has("scope", SCOPE) && has("state", "st") && has("client_id", "cid"));
        assert!(!page.as_str().contains("hush") && !page.as_str().contains(&ticket.verifier));
    }
}
