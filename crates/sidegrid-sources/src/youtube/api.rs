//! What is asked of YouTube with the user's token, all of it only read. Every answer costs a part of the day's quota.
use super::Stage;
use crate::accounts::google::API;
use crate::accounts::{Not, with_token};
use crate::connection::{Connection, Secret};
use crate::host::Context;
use crate::net::service::Ask;
use crate::net::{Net, Pace};
use crate::words::{NAME, clean};
use serde_json::Value;
use std::sync::PoisonError;
use url::Url;

/// A page of the chat has at most 200 messages.
const LARGEST: usize = 2 * 1024 * 1024;

/// A broadcast that is on.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Live {
    pub video: String,
    /// None: it has no chat.
    pub chat: Option<String>,
    /// Which save of the connection it was found with: another account's chat isn't read.
    pub saves: u64,
}

fn classify(status: u16, answer: Value) -> Result<Value, Not> {
    if status == 200 && answer.is_object() {
        return Ok(answer);
    }
    let reason = answer["error"]["errors"][0]["reason"].as_str();
    Err(match (status, reason.unwrap_or_default()) {
        (401, _) => Not::Token,
        (_, "quotaExceeded" | "dailyLimitExceeded") => Not::Quota,
        (_, "liveChatEnded" | "liveChatDisabled" | "liveChatNotFound") => Not::Gone,
        (_, "accessNotConfigured") => {
            let say = "Turn on YouTube Data API v3 in your Google project.";
            Not::Said(say.into())
        }
        (_, "liveStreamingNotEnabled") => {
            Not::Said("Live streaming isn't turned on for this channel.".into())
        }
        _ => Not::Said(format!("YouTube answers with an error ({status}).")),
    })
}

async fn get(token: Secret, path: &str, query: &[(&str, &str)]) -> Result<Value, Not> {
    let bad = |_| Not::Said("YouTube data unavailable. Check the connection.".into());
    let url = Url::parse_with_params(&format!("{API}/youtube/v3/{path}"), query).map_err(bad)?;
    let bearer = format!("Bearer {}", token.expose());
    let ask = Ask {
        headers: &[("Authorization", bearer.as_str())],
        pace: Pace::Waits,
        largest: LARGEST,
        ..Ask::of(url)
    };
    let said = Net::shared().map_err(Not::Said)?.service(&ask).await;
    let said = said.map_err(|fail| Not::from_net(&fail, "YouTube"))?;
    classify(said.status, said.json())
}

/// What an answer costs: the chat 5 units, and the rest that is asked here 1.
fn cost(path: &str) -> u32 {
    if path == "liveChat/messages" { 5 } else { 1 }
}

/// Asks, unless the day's quota is used up.
pub(crate) async fn call(
    context: &Context,
    stage: &Stage,
    id: &str,
    path: &str,
    query: &[(&str, &str)],
) -> Result<Value, Not> {
    if stage.quota_until().is_some() {
        return Err(Not::Quota);
    }
    let done = with_token(context, "youtube", id, |token| get(token, path, query)).await;
    match &done {
        Err(Not::Quota) => stage.quota_used_up(),
        // It wasn't asked.
        Err(Not::Waiting | Not::SignedOut) => {}
        _ => stage.spend(cost(path)),
    }
    done
}

fn own(value: &Value) -> Option<String> {
    value.as_str().filter(|t| !t.is_empty()).map(str::to_string)
}

/// The name of the user's channel. Its handle goes on the stage.
pub(super) async fn channel(context: &Context, stage: &Stage, id: &str) -> Result<String, Not> {
    let query = [("part", "snippet"), ("mine", "true")];
    let answer = call(context, stage, id, "channels", &query).await?;
    let no = || Not::Said("This Google account has no YouTube channel.".into());
    let snippet = &answer["items"][0]["snippet"];
    let handle = snippet["customUrl"].as_str().and_then(|h| clean(h, NAME));
    *stage.handle.lock().unwrap_or_else(PoisonError::into_inner) = handle;
    let title = snippet["title"].as_str();
    title.and_then(|t| clean(t, NAME)).ok_or_else(no)
}

/// The broadcast that is on, but none of those that are over: YouTube still lists them for a while.
pub(super) async fn find(
    context: &Context,
    stage: &Stage,
    saved: &Connection,
    over: &[String],
) -> Result<Option<Live>, Not> {
    let query = [("part", "snippet"), ("broadcastStatus", "active")];
    let answer = call(context, stage, &saved.id, "liveBroadcasts", &query).await?;
    let mut all = answer["items"].as_array().into_iter().flatten();
    Ok(all.find_map(|item| {
        let video = own(&item["id"]).filter(|id| !over.contains(id))?;
        let chat = own(&item["snippet"]["liveChatId"]);
        let saves = saved.saves;
        Some(Live { video, chat, saves })
    }))
}

/// How many watch. The outer None: it is over. The inner one: the count is hidden.
pub(super) async fn viewers(
    context: &Context,
    stage: &Stage,
    id: &str,
    video: &str,
) -> Result<Option<Option<u64>>, Not> {
    let query = [("part", "liveStreamingDetails"), ("id", video)];
    let answer = call(context, stage, id, "videos", &query).await?;
    let details = &answer["items"][0]["liveStreamingDetails"];
    if !details.is_object() || !details["actualEndTime"].is_null() {
        return Ok(None);
    }
    let count = &details["concurrentViewers"];
    let count = count.as_u64().or_else(|| count.as_str()?.parse().ok());
    Ok(Some(count))
}
