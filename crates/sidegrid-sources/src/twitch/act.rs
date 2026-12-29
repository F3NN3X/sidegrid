//! What the buttons for streamers do at Twitch: a clip, a marker, the title and category, an ad and a shout-out. Only while the user has
//! them on in the settings, and always for the channel of who is signed in: Twitch says who that is. Nothing is sent
//! a second time when nobody knows whether it was done.
use super::api::{LARGEST, get};
use crate::accounts::twitch::{API, CLIENT, ID, RIGHTS};
use crate::accounts::{Not, with_token};
use crate::connection::Secret;
use crate::host::Context;
use crate::net::service::{Ask, Said, Sent};
use crate::net::{Net, Pace};
use crate::reading::{Asked, Command, Went};
use crate::words::{clean, is_channel};
use serde_json::{Value, json};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;
use tokio::time::{Instant, timeout_at};
use url::Url;

const ON: &str = "safety.twitch";
/// All of it takes no longer: after six seconds the server says that it wasn't done (`values/commands.rs`).
const LASTS: Duration = Duration::from_secs(5);
/// The longest title that Twitch takes, in characters.
const TITLE: usize = 140;
const CATEGORY: usize = 100;
/// The lengths of an ad that Twitch has.
const ADS: [f64; 6] = [30.0, 60.0, 90.0, 120.0, 150.0, 180.0];

const OFF: &str = "Turn on Twitch buttons in Settings › Safety.";
const NO_ONE: &str = "Sign in to Twitch in Data sources.";
const AGAIN: &str =
    "Sign in to Twitch again in Data sources. The buttons need more rights than you gave before.";
const BUSY: &str = "Twitch didn't answer. Look on Twitch whether it was done before you try again.";
const SLOW: &str = "Twitch took too long, so nothing was sent. Try again.";
const ODD: &str = "Twitch didn't take this. Try again later.";

/// What is to be done, with all that was typed looked at.
#[derive(Debug, PartialEq)]
pub(super) enum Act {
    Clip,
    Marker,
    Info {
        title: Option<String>,
        category: Option<String>,
    },
    Ad(u64),
    Shoutout(String),
}

impl Act {
    pub fn of(command: &Command) -> Result<Self, &'static str> {
        let typed = |name: &str| {
            let text = command.with[name].as_str().unwrap_or_default().trim();
            Some(text).filter(|text| !text.is_empty())
        };
        match command.name.as_str() {
            "twitch.clip" => Ok(Self::Clip),
            "twitch.marker" => Ok(Self::Marker),
            "twitch.info" => {
                let short = |name, most: usize, why| match typed(name) {
                    Some(text) if text.chars().count() > most => Err(why),
                    Some(text) => clean(text, most).map(Some).ok_or(why),
                    None => Ok(None),
                };
                let title = short("title", TITLE, "A title has at most 140 characters.")?;
                let category = short("category", CATEGORY, "Enter the category as Twitch has it.")?;
                if title.is_none() && category.is_none() {
                    return Err("Enter a title or a category for this button.");
                }
                Ok(Self::Info { title, category })
            }
            "twitch.ad" => {
                let seconds = command.with["seconds"].as_f64();
                let seconds = seconds.filter(|seconds| ADS.contains(seconds));
                let why = "An ad lasts 30, 60, 90, 120, 150 or 180 seconds.";
                seconds.map(|s| Self::Ad(s as u64)).ok_or(why)
            }
            "twitch.shoutout" => {
                let name = typed("channel").unwrap_or_default();
                let name = name.trim_start_matches('@').to_ascii_lowercase();
                let why = "Enter the name of a Twitch channel for the shout-out.";
                is_channel(&name).then_some(Self::Shoutout(name)).ok_or(why)
            }
            _ => Err("That is not a command of Twitch."),
        }
    }

    /// The right that Twitch wants for it.
    fn right(&self) -> &'static str {
        match self {
            Self::Clip => "clips:edit",
            Self::Marker | Self::Info { .. } => "channel:manage:broadcast",
            Self::Ad(_) => "channel:edit:commercial",
            Self::Shoutout(_) => "moderator:manage:shoutouts",
        }
    }
}

fn said(why: &str) -> Not {
    Not::Said(why.into())
}

/// Who a token is of, so that Twitch isn't asked that before each press.
#[derive(Default)]
pub(super) struct Known(Mutex<Option<(Secret, Who, Instant)>>);

#[derive(Clone)]
struct Who {
    id: String,
    rights: Vec<String>,
}

/// Twitch wants to be asked at least once an hour whether a token is still good.
const GOOD_FOR: Duration = Duration::from_secs(10 * 60);

impl Known {
    fn of(&self, token: &Secret) -> Option<Who> {
        let own = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let own = own
            .as_ref()
            .filter(|(of, _, at)| of == token && at.elapsed() < GOOD_FOR);
        own.map(|(_, who, _)| who.clone())
    }

    fn keep(&self, own: Option<(Secret, Who, Instant)>) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = own;
    }
}

/// The id of who the token is of, when it has this right.
async fn who(known: &Known, token: &Secret, right: &str) -> Result<String, Not> {
    debug_assert!(RIGHTS.contains(&right));
    let who = match known.of(token) {
        Some(who) => who,
        None => {
            let who = asked_who(token).await?;
            known.keep(Some((token.clone(), who.clone(), Instant::now())));
            who
        }
    };
    let has = who.rights.iter().any(|own| own == right);
    has.then_some(who.id).ok_or_else(|| said(AGAIN))
}

async fn asked_who(token: &Secret) -> Result<Who, Not> {
    let url = Url::parse(&format!("{ID}/oauth2/validate")).map_err(|_| said(ODD))?;
    let own = format!("OAuth {}", token.expose());
    let ask = Ask {
        headers: &[("Authorization", own.as_str())],
        largest: LARGEST,
        ..Ask::of(url)
    };
    let answer = Net::shared().map_err(Not::Said)?.service(&ask).await;
    let answer = answer.map_err(|_| said("Twitch can't be reached. Check your connection."))?;
    match answer.status {
        200 => {}
        401 => return Err(Not::Token),
        _ => return Err(said(ODD)),
    }
    let answer = answer.json();
    if answer["client_id"] != CLIENT {
        return Err(said(AGAIN));
    }
    let id = id_of(&answer["user_id"]).ok_or_else(|| said(ODD))?;
    let rights = answer["scopes"].as_array().into_iter().flatten();
    let rights = rights
        .filter_map(|one| one.as_str().map(str::to_string))
        .collect();
    Ok(Who { id, rights })
}

/// An id of Twitch is digits, and it goes into an address.
fn id_of(value: &Value) -> Option<String> {
    let id = value.as_str()?;
    let is_id = (1..=20).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_digit());
    is_id.then(|| id.to_string())
}

/// One press, from the last look at who asked to the answer.
struct Press<'a> {
    context: &'a Context,
    known: &'a Known,
    asked: &'a Asked,
    /// It went out, and until there is an answer nobody knows whether it was done.
    is_sent: AtomicBool,
}

impl Press<'_> {
    /// Sends it, unless whoever asked was told meanwhile that it wasn't done, or the user turned it off.
    async fn send(
        &self,
        token: &Secret,
        method: &str,
        path: &str,
        query: &[(&str, &str)],
        body: Option<&Value>,
    ) -> Result<Said, Not> {
        let mut url = Url::parse(&format!("{API}{path}")).map_err(|_| said(ODD))?;
        if !query.is_empty() {
            url.query_pairs_mut().extend_pairs(query);
        }
        let bearer = format!("Bearer {}", token.expose());
        let ask = Ask {
            headers: &[("Authorization", bearer.as_str()), ("Client-Id", CLIENT)],
            sent: Some(Sent::Json(method, body)),
            // It waits behind nothing else that is asked of Twitch.
            aside: true,
            largest: LARGEST,
            takes_any: true,
            ..Ask::of(url)
        };
        if !is_on(self.context) {
            return Err(said(OFF));
        }
        if self.asked.is_gone() {
            return Err(said(SLOW));
        }
        self.is_sent.store(true, Ordering::Relaxed);
        let answer = Net::shared().map_err(Not::Said)?.service(&ask).await;
        let answer = answer.map_err(|_| said(BUSY))?;
        if answer.status == 401 {
            // Refused, so it can be sent again with a new token.
            self.is_sent.store(false, Ordering::Relaxed);
            self.known.keep(None);
            return Err(Not::Token);
        }
        Ok(answer)
    }

    async fn done(&self, token: Secret, act: &Act) -> Result<(), Not> {
        let own = who(self.known, &token, act.right()).await?;
        let own = own.as_str();
        let answer = match act {
            Act::Clip => {
                let query = [("broadcaster_id", own)];
                self.send(&token, "POST", "/helix/clips", &query, None)
                    .await?
            }
            Act::Marker => {
                let body = json!({ "user_id": own });
                self.send(&token, "POST", "/helix/streams/markers", &[], Some(&body))
                    .await?
            }
            Act::Info {
                title,
                category: named,
            } => {
                let mut body = json!({});
                if let Some(title) = title {
                    body["title"] = title.as_str().into();
                }
                // Before anything is changed: a wrong name changes neither.
                if let Some(name) = named {
                    body["game_id"] = category(&token, name).await?.into();
                }
                let query = [("broadcaster_id", own)];
                self.send(&token, "PATCH", "/helix/channels", &query, Some(&body))
                    .await?
            }
            Act::Ad(seconds) => {
                let body = json!({ "broadcaster_id": own, "length": seconds });
                self.send(
                    &token,
                    "POST",
                    "/helix/channels/commercial",
                    &[],
                    Some(&body),
                )
                .await?
            }
            Act::Shoutout(name) => {
                let to = get(
                    token.clone(),
                    "/helix/users",
                    &[("login", name.as_str())],
                    Pace::Own,
                )
                .await?;
                let no = || said("Twitch has no such channel. Check the name for the shout-out.");
                let to = id_of(&to["data"][0]["id"]).ok_or_else(no)?;
                let query = [
                    ("from_broadcaster_id", own),
                    ("to_broadcaster_id", to.as_str()),
                    ("moderator_id", own),
                ];
                self.send(&token, "POST", "/helix/chat/shoutouts", &query, None)
                    .await?
            }
        };
        match answer.status {
            200..=299 if matches!(act, Act::Ad(_)) => ad_of(&answer),
            200..=299 => Ok(()),
            status => Err(said(why(act, status))),
        }
    }
}

/// Twitch says 200 also for an ad that it didn't run, and why in its own words.
fn ad_of(answer: &Said) -> Result<(), Not> {
    let answer = answer.json();
    let ad = &answer["data"][0];
    if ad["length"].as_u64().is_some_and(|length| length > 0) {
        return Ok(());
    }
    if !ad.is_object() {
        return Err(said(BUSY));
    }
    let wait = ad["retry_after"].as_u64().filter(|seconds| *seconds > 0);
    Err(match wait.map(|seconds| seconds.div_ceil(60)) {
        Some(1) => said("Twitch ran no ad. Try again in a minute."),
        Some(minutes) => Not::Said(format!("Twitch ran no ad. Try again in {minutes} minutes.")),
        None => said("Twitch ran no ad. Try again later."),
    })
}

/// Why it wasn't done, in our words: those of Twitch are for programmers.
fn why(act: &Act, status: u16) -> &'static str {
    match (act, status) {
        (Act::Shoutout(_), 429) => {
            "Too soon. Twitch allows a shout-out every 2 minutes, and one an hour for the same channel."
        }
        (Act::Ad(_), 429) => "Too soon for another ad. Try again in a few minutes.",
        (_, 429) => "Too many requests to Twitch. Wait a minute.",
        (_, 500..) => BUSY,
        (Act::Clip, 403) => {
            "Clips are off or restricted on your channel. Check your Twitch settings."
        }
        (Act::Clip, 404) => "You have to be live to make a clip.",
        (Act::Clip, _) => "Twitch can't make a clip of this category.",
        (Act::Marker, 404) => {
            "You have to be live for a marker, with past broadcasts turned on in your Twitch settings."
        }
        (Act::Marker, _) => "Twitch can't set a marker in this stream.",
        (Act::Info { .. }, 400) => {
            "Twitch refused this title or category. Change it and try again."
        }
        (Act::Ad(_), 400 | 403) => "Ads need a live stream of a Twitch affiliate or partner.",
        (Act::Shoutout(_), 400) => {
            "You have to be live to give a shout-out, and it can't be to yourself."
        }
        (Act::Shoutout(_), 403) => "Twitch doesn't allow a shout-out to this channel.",
        _ => ODD,
    }
}

/// The id of the category that is called just this. By its name first: a search lists the most watched, and a rare one isn't among them.
async fn category(token: &Secret, name: &str) -> Result<String, Not> {
    let is_it = |one: &&Value| {
        let own = one["name"].as_str().unwrap_or_default();
        own.to_lowercase() == name.to_lowercase()
    };
    for (path, query) in [
        ("/helix/games", vec![("name", name)]),
        (
            "/helix/search/categories",
            vec![("query", name), ("first", "100")],
        ),
    ] {
        let found = get(token.clone(), path, &query, Pace::Own).await?;
        let mut all = found["data"].as_array().into_iter().flatten();
        if let Some(id) = all.find(is_it).and_then(|one| id_of(&one["id"])) {
            return Ok(id);
        }
    }
    Err(Not::Said(format!("Twitch has no category called {name}.")))
}

fn is_on(context: &Context) -> bool {
    context.setting(ON) == Some(Value::Bool(true))
}

/// Does one, and says how it went before whoever asked gives up. One that nobody waits for any more isn't done: they were told so.
pub(super) async fn one(context: &Context, known: &Known, asked: Asked) {
    if asked.is_gone() {
        return;
    }
    let press = Press {
        context,
        known,
        asked: &asked,
        is_sent: AtomicBool::new(false),
    };
    let went = timeout_at(asked.at + LASTS, act(&press)).await;
    let is_sent = press.is_sent.into_inner();
    let went = went.unwrap_or_else(|_| Err(if is_sent { BUSY } else { SLOW }.into()));
    asked.answer(went);
}

async fn act(press: &Press<'_>) -> Went {
    let Press { context, asked, .. } = press;
    if !is_on(context) {
        return Err(OFF.into());
    }
    let act = Act::of(&asked.command)?;
    let saved = context.connections().into_iter().next().ok_or(NO_ONE)?;
    let done = with_token(context, "twitch", &saved.id, |token| {
        press.done(token, &act)
    })
    .await;
    done.map_err(|not| match not {
        Not::Said(why) => why,
        Not::Token | Not::SignedOut => NO_ONE.into(),
        _ => ODD.into(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_ad_that_twitch_didnt_run_isnt_done() {
        let of = |body: Value| {
            let went = ad_of(&Said {
                status: 200,
                body: body.to_string().into_bytes(),
                is_whole: true,
                headers: Default::default(),
            });
            went.map_err(|not| match not {
                Not::Said(why) => why,
                _ => String::new(),
            })
        };
        let ad = |length: u64, wait: u64| json!({ "data": [{ "length": length, "message": "x", "retry_after": wait }] });
        assert_eq!(of(ad(60, 480)), Ok(()));
        let later = "Twitch ran no ad. Try again in 7 minutes.";
        assert_eq!(of(ad(0, 400)), Err(later.into()));
        assert!(of(ad(0, 0)).is_err());
        assert_eq!(of(Value::Null), Err(BUSY.into()));
    }

    #[test]
    fn what_is_typed_is_looked_at_before_anything_is_sent() {
        let of = |name: &str, with: Value| {
            Act::of(&Command {
                name: name.into(),
                with,
            })
        };
        let info = |title: &str, category: &str| {
            of(
                "twitch.info",
                json!({ "title": title, "category": category }),
            )
        };
        let title = Some("Boats, all evening".to_string());
        assert_eq!(
            info(" Boats, all evening ", ""),
            Ok(Act::Info {
                title,
                category: None
            })
        );
        assert!(info("", " ").is_err() && info(&"x".repeat(141), "").is_err());
        let ad = |seconds: Value| of("twitch.ad", json!({ "seconds": seconds }));
        assert_eq!(ad(json!(60)), Ok(Act::Ad(60)));
        assert!(ad(json!(45)).is_err() && ad(json!(-30)).is_err() && ad(Value::Null).is_err());
        let to = |channel: &str| of("twitch.shoutout", json!({ "channel": channel }));
        assert_eq!(
            to("@Harbour_Post"),
            Ok(Act::Shoutout("harbour_post".into()))
        );
        assert!(to("a&moderator_id=1").is_err() && to("").is_err());
        assert_eq!(
            (
                id_of(&json!("12")),
                id_of(&json!("1&a=2")),
                id_of(&json!(12))
            ),
            (Some("12".into()), None, None)
        );
    }
}
