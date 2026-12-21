//! What is asked of Twitch with the user's token: who they are, and whether a channel is live.
use crate::accounts::twitch::{API, CLIENT, why};
use crate::accounts::{Not, with_token};
use crate::connection::{Connection, Secret};
use crate::host::Context;
use crate::net::service::Ask;
use crate::net::{Net, Pace};
use crate::words::{NAME, clean};
use jiff::Timestamp;
use serde_json::Value;
use url::Url;

const LARGEST: usize = 256 * 1024;

pub(crate) struct Channel {
    pub live: bool,
    /// None while it isn't live.
    pub viewers: Option<u64>,
    /// When it went live, in milliseconds since 1970.
    pub began: Option<i64>,
}

/// The name the user typed, as Twitch writes it. None: they typed none.
fn typed(saved: &Connection) -> Result<Option<String>, Not> {
    let typed = saved.text("channel").unwrap_or_default().trim();
    if typed.is_empty() {
        return Ok(None);
    }
    let name = typed.rsplit('/').find(|part| !part.is_empty());
    let name = name.unwrap_or_default().trim_start_matches(['@', '#']);
    // It goes into a line of the chat, so nothing else may be in it.
    let fits = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    if (1..=25).contains(&name.len()) && name.bytes().all(fits) {
        return Ok(Some(name.to_ascii_lowercase()));
    }
    let say = "This is no name of a Twitch channel. Look at it, or leave it empty for your own.";
    Err(Not::Said(say.into()))
}

/// The channel the user chose, once Twitch says that there is one. None: their own.
pub(crate) async fn chosen(context: &Context, saved: &Connection) -> Result<Option<String>, Not> {
    let Some(name) = typed(saved)? else {
        return Ok(None);
    };
    let ask = |token| get(token, "/helix/users", Some(("login", name.as_str())));
    let answer = with_token(context, "twitch", &saved.id, ask).await?;
    if answer["data"][0].is_object() {
        return Ok(Some(name));
    }
    Err(Not::Said(
        "There is no Twitch channel with this name.".into(),
    ))
}

async fn get(token: Secret, path: &str, query: Option<(&str, &str)>) -> Result<Value, Not> {
    let bad = |_| Not::Said("Twitch can't be asked this.".into());
    let mut url = Url::parse(&format!("{API}{path}")).map_err(bad)?;
    if let Some((name, value)) = query {
        url.query_pairs_mut().append_pair(name, value);
    }
    let bearer = format!("Bearer {}", token.expose());
    let ask = Ask {
        url,
        headers: &[("Authorization", bearer.as_str()), ("Client-Id", CLIENT)],
        form: None,
        pace: Pace::Waits,
        largest: LARGEST,
        by: None,
    };
    let said = Net::shared().map_err(Not::Said)?.service(&ask).await;
    let said = said.map_err(|fail| why(&fail))?;
    match said.status {
        200 => Ok(said.json()),
        401 => Err(Not::Token),
        status => Err(Not::Said(format!(
            "Twitch answers with an error ({status})."
        ))),
    }
}

/// The name of who is signed in.
pub(crate) async fn own(context: &Context, id: &str) -> Result<String, Not> {
    let ask = |token| get(token, "/helix/users", None);
    let answer = with_token(context, "twitch", id, ask).await?;
    let name = answer["data"][0]["login"].as_str();
    let name = name.and_then(|name| clean(name, NAME));
    let name = name.filter(|name| name.bytes().all(|b| b.is_ascii_graphic()));
    let no = || Not::Said("Twitch doesn't say whose account this is.".into());
    name.map(|name| name.to_ascii_lowercase()).ok_or_else(no)
}

pub(crate) async fn channel(context: &Context, id: &str, name: &str) -> Result<Channel, Not> {
    let ask = |token| get(token, "/helix/streams", Some(("user_login", name)));
    let answer = with_token(context, "twitch", id, ask).await?;
    let Some(all) = answer["data"].as_array() else {
        let say = "Twitch answers with something that can't be used.";
        return Err(Not::Said(say.into()));
    };
    let live = all.first();
    let began = live.and_then(|live| live["started_at"].as_str()?.parse::<Timestamp>().ok());
    Ok(Channel {
        live: live.is_some(),
        viewers: live.and_then(|live| live["viewer_count"].as_u64()),
        began: began.map(Timestamp::as_millisecond),
    })
}
