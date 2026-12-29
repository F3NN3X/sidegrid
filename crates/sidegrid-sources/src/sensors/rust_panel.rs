//! Rust Panel on another PC. It lets nobody read without a key, and gives one for a code that it shows there. The key goes only to the
//! address it came from: never through a proxy or a redirect, and never to a page. On this PC it asks for none.
use super::programs::{Client, Miss, Not, Refusal, large, patient, readings_within, there};
use super::wire;
use crate::connection::{Connection, Secret};
use crate::reading::Stop;
use reqwest::Url;
use serde_json::{Value, json};

/// What its connection belongs to, and the secret in it. Nobody makes one by hand: it is the last address of it and its key.
pub const ID: &str = "rust-panel";
pub const KEY: &str = "key";
/// As many letters as a code has. A wrong one costs one of a few tries there, so what can't be one isn't sent.
const LETTERS: usize = 6;
const LONGEST: usize = 200;

const WANTS: &str =
    "On the other PC, open Rust Panel settings › Data API › “Let a PC in”. Enter the code here.";
const ENDED: &str = "Access revoked. Get a new code in Rust Panel.";
const NO_CODE: &str = "Enter the six letters shown under Data API in Rust Panel on the other PC.";
const WRONG: &str = "Rust Panel rejected the code. Request a new code and try again.";
const TOO_MANY: &str = "Too many attempts. Wait one minute and request a new code.";
const LOST: &str = "No key received from Rust Panel. Request a new code.";

/// What the sensors are read from, with its key when it has given one.
#[derive(Clone)]
pub(super) struct Api {
    pub base: String,
    pub key: Option<Secret>,
}

/// How, to which host and to which port.
fn origin(address: &str) -> Option<(String, String, u16)> {
    let url = Url::parse(address).ok()?;
    let host = url.host_str()?.to_string();
    Some((url.scheme().to_string(), host, url.port_or_known_default()?))
}

/// The key that was given by what is at this address.
pub(super) fn key_for(address: &str, connections: &[Connection]) -> Option<Secret> {
    let at = origin(address)?;
    let is_at = |own: &&Connection| {
        let own = own.address.as_ref();
        own.and_then(|own| origin(own.expose())).as_ref() == Some(&at)
    };
    connections.iter().find(is_at)?.secrets.get(KEY).cloned()
}

/// It wants a key. `had`: it was given one before, and that is no good any more.
pub(super) fn refused(had: bool) -> Stop {
    Stop::new("pair", if had { ENDED } else { WANTS })
}

/// Has the one at this address let this PC in. `Ok` with no key: it needs none, or takes the one that is kept, or it can't be asked
/// now and there is no code to trade.
pub async fn key_of(
    address: &str,
    code: Option<&Secret>,
    kept: Option<&Secret>,
) -> Result<Option<Secret>, Refusal> {
    key_within(wire::LARGEST, address, code, kept).await
}

/// The same, with no more read of its readings than this.
pub(super) async fn key_within(
    most: usize,
    address: &str,
    code: Option<&Secret>,
    kept: Option<&Secret>,
) -> Result<Option<Secret>, Refusal> {
    let wants = |say: &str| Refusal {
        say: say.into(),
        pairs: true,
    };
    // A proxy can't say whether it wants a code.
    let client = patient()?.straight();
    let (base, place) = there(address)?;
    let came = readings_within(most, &client, &base, kept).await;
    // Any page answers something. A code that was typed is only not needed where there are readings.
    let came = came.and_then(|body| match code {
        Some(_) => wire::parse(&body).map(|_| ()).map_err(|_| Miss::Nonsense),
        None => Ok(()),
    });
    match (came, code) {
        (Err(Miss::Pair), Some(code)) => {
            let code: String = code.expose().split_whitespace().collect();
            if code.len() != LETTERS || !code.bytes().all(|b| b.is_ascii_alphabetic()) {
                return Err(wants(NO_CODE));
            }
            let key = trade(&client, &base, &code).await.map_err(wants)?;
            Ok(Some(key))
        }
        (Err(Miss::Pair), None) => Err(wants(refused(kept.is_some()).say.as_str())),
        (Err(Miss::Large), Some(_)) => Err(wants(large("Rust Panel", most).say.as_str())),
        // The code wasn't used, and nobody may think that it was.
        (Err(miss), Some(_)) => Err(wants(Not::from(&miss).stop(&place).say.as_str())),
        _ => Ok(None),
    }
}

async fn trade(client: &Client, base: &str, code: &str) -> Result<Secret, &'static str> {
    let pc = std::env::var("COMPUTERNAME").unwrap_or_else(|_| "another PC".into());
    let asked = json!({ "code": code, "name": format!("Sidegrid on {pc}") });
    let came = client.pair(format!("{base}/api/pair"), &asked).await;
    let body = came.map_err(|miss| match miss {
        Miss::Says(status) if status.as_u16() == 429 => TOO_MANY,
        Miss::Says(status) if status.as_u16() == 403 => WRONG,
        _ => LOST,
    })?;
    let said: Value = serde_json::from_slice(&body).map_err(|_| LOST)?;
    let is_key = |key: &&str| {
        key.starts_with("rpk_") && key.len() <= LONGEST && key.bytes().all(|b| b.is_ascii_graphic())
    };
    let key = said["key"].as_str().filter(is_key);
    key.map(Secret::new).ok_or(LOST)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_is_only_for_the_address_it_came_from() {
        let mut own = Connection::new("rp", "Rust Panel").with_secret(KEY, "rpk_made-up");
        own.address = Some(Secret::new("http://192.168.1.20:39210"));
        let has = |address: &str| key_for(address, std::slice::from_ref(&own)).is_some();
        assert!(has("http://192.168.1.20:39210") && has("http://192.168.1.20:39210/"));
        for other in [
            "http://192.168.1.20:39211",
            "https://192.168.1.20:39210",
            "http://192.168.1.21:39210",
            "http://192.168.1.20",
            "http://192.168.1.20:39210@pc.example",
            "http://127.0.0.1:39210",
        ] {
            assert!(!has(other), "{other}");
        }
    }
}
