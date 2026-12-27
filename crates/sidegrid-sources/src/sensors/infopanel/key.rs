//! From what somebody pastes to the key that is kept: a token that only reads. The one in a link is good for everything. It is used for
//! making that key, or for taking it back when it couldn't be saved, and then it is forgotten.
use super::super::programs::{Client, Miss, patient};
use super::door::{self, Door};
use super::pasted::Pasted;
use super::{KEY, NONSENSE, find, read};
use crate::connection::{Connection, Secret};
use reqwest::StatusCode;
use serde_json::{Value, json};
use std::collections::HashSet;

/// What the token is called in InfoPanel.
const TOKEN: &str = "Sidegrid";
const TOKENS: &str = "/api/tokens";
/// Said when a key was made that is of no use, and couldn't be taken back.
pub const LEFT: &str = "InfoPanel still lists a key “Sidegrid” that nobody uses. It stays there until it is removed in InfoPanel's editor.";

/// A key that isn't saved yet.
pub struct Made {
    pub key: Secret,
    back: Option<Back>,
}

/// What it takes to have it be none again.
struct Back {
    client: Client,
    door: Door,
    session: Secret,
    /// Its id. None: the answer that had it didn't come.
    id: Option<String>,
    /// Those that were there before.
    before: HashSet<String>,
}

impl Made {
    /// Has InfoPanel forget the key. Whether it did: `true` also when there was nothing to forget.
    pub async fn take_back(self) -> bool {
        match self.back {
            Some(back) => back.take().await.is_ok(),
            None => true,
        }
    }
}

impl Back {
    async fn take(&self) -> Result<(), Miss> {
        let new = match &self.id {
            Some(id) => HashSet::from([id.clone()]),
            None => {
                let now = own(&self.client, &self.door, &self.session).await?;
                now.difference(&self.before).cloned().collect()
            }
        };
        for id in new {
            let path = format!("{TOKENS}/{id}");
            match self.door.delete(&self.client, &path, &self.session).await {
                Ok(()) | Err(Miss::Says(StatusCode::NOT_FOUND)) => {}
                Err(why) => return Err(why),
            }
        }
        Ok(())
    }
}

/// An id goes into an address, so it is only what one looks like.
fn id_of(token: &Value) -> Option<String> {
    let id = token["id"].as_str()?;
    let is_one = !id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric());
    is_one.then(|| id.to_string())
}

/// The ids of the tokens that are called Sidegrid there.
async fn own(client: &Client, door: &Door, session: &Secret) -> Result<HashSet<String>, Miss> {
    let all = read(&door.ask(client, TOKENS, session).await?)?;
    let all = all.as_array().ok_or(Miss::Nonsense)?;
    let own = all.iter().filter(|token| token["name"] == TOKEN);
    Ok(own.filter_map(id_of).collect())
}

/// Makes the key. It has to be saved or taken back. Every request in it ends by itself: whoever stops waiting would leave a key behind.
pub async fn key_of(typed: &Secret) -> Result<Made, String> {
    const NONE: &str = "InfoPanel 2 answers, and gives Sidegrid no key.";
    let pasted = Pasted::read(typed.expose())?;
    if pasted.stays() {
        let key = pasted.token;
        return Ok(Made { key, back: None });
    }
    let client = patient()?;
    let door = answers(&client, &pasted).await?;
    let session = pasted.token;
    let before = own(&client, &door, &session).await.map_err(|_| NONE)?;
    let asked = json!({ "name": TOKEN, "scopes": ["read"] });
    let made = door.post(&client, TOKENS, &session, &asked).await;
    let made = made.and_then(|body| read(&body));
    let id = made.as_ref().ok().and_then(id_of);
    let back = Back {
        client,
        door,
        session,
        id,
        before,
    };
    let key = made.map_err(|_| NONE).and_then(|made| {
        let key = made["token"].as_str().filter(|key| !key.is_empty());
        key.map(Secret::new).ok_or(NONSENSE)
    });
    match key {
        Ok(key) => Ok(Made {
            key,
            back: Some(back),
        }),
        // It can be made all the same, with only the answer lost.
        Err(why) => Err(match back.take().await {
            Ok(()) => why.into(),
            Err(_) => format!("{why} {LEFT}"),
        }),
    }
}

async fn answers(client: &Client, pasted: &Pasted) -> Result<Door, String> {
    const OLD: &str = "InfoPanel doesn't take this link any more: it is good until InfoPanel ends. Start it from a terminal again, and copy the new one.";
    let mut all = door::all(&None).await;
    if let Some(port) = pasted.port {
        let is_running = !all.is_empty();
        all.retain(|door| door.port() == port);
        if is_running && all.is_empty() {
            return Err(OLD.into());
        }
    }
    let found = find(client, all, &pasted.token).await;
    let found = found.map_err(|why| match (why.code, pasted.stays()) {
        ("refused", false) => OLD.into(),
        ("refused", true) => "InfoPanel doesn't take this token.".into(),
        _ => why.say,
    });
    found.map(|(door, _)| door)
}

/// Asks once with what was typed, or with the key that is kept. It makes no token.
pub async fn attempt(connection: &Connection) -> Result<(), String> {
    let typed = connection.secrets.get(KEY).ok_or("Paste the link.")?;
    let pasted = Pasted::read(typed.expose())?;
    answers(&patient()?, &pasted).await.map(|_| ())
}
