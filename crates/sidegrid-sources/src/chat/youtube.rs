//! The chat of the user's broadcast on YouTube, which is asked for again and again: every answer costs 5 of the 10,000 units of a day,
//! so not more than each 10 s unless the user wants it otherwise, and only while a page shows the chat. When half of them are used it is
//! half as often: at most each 20 s, and never slower than each 120 s, so that a long stream has a chat until its end.
use super::window::{From, Message, Window};
use super::{Room, until_shown};
use crate::accounts::Not;
use crate::connection::Connection;
use crate::host::Context;
use crate::youtube::api::{Live, call};
use crate::youtube::{Stage, until};
use jiff::Timestamp;
use serde_json::Value;
use std::sync::PoisonError;
use std::time::Duration;

const EVERY: Duration = Duration::from_secs(10);
const SHORTEST: Duration = Duration::from_secs(5);
const SPARING: Duration = Duration::from_secs(20);
const LONGEST: Duration = Duration::from_secs(120);
/// The wait after it didn't work.
const AGAIN: Duration = Duration::from_secs(30);
/// The longest that the clock isn't looked at: a PC can sleep.
const LOOK: Duration = Duration::from_secs(60);

/// What the user chose, or how often it is asked by itself.
fn chosen(saved: &Connection) -> Duration {
    let seconds = saved.number("chat").filter(|n| n.is_finite());
    seconds.map_or(EVERY, |n| {
        Duration::from_secs_f64(n.max(0.0)).clamp(SHORTEST, LONGEST)
    })
}

/// The wait after an answer, which says itself how long at least.
fn pace(every: Duration, is_half: bool, says: u64) -> Duration {
    let least = if is_half {
        (every * 2).max(SPARING)
    } else {
        every
    };
    Duration::from_millis(says).clamp(least.min(LONGEST), LONGEST)
}

/// Listens for one connection, and never comes back.
pub(super) async fn run(context: &Context, room: &Room, stage: &Stage, saved: Option<&Connection>) {
    let Some(saved) = saved else {
        return std::future::pending().await;
    };
    tokio::join!(
        call_it(room, stage),
        say_quota(room, stage),
        listen(context, room, stage, saved)
    );
}

/// Says that the day's quota is used up for as long as it is, whichever of the two sources found out.
async fn say_quota(room: &Room, stage: &Stage) {
    let mut spent = stage.spent.subscribe();
    loop {
        let Some(at) = stage.quota_until() else {
            if spent.changed().await.is_err() {
                return;
            }
            continue;
        };
        room.trouble(From::YouTube, &until(at));
        let left = at - Timestamp::now().as_millisecond();
        let left = Duration::from_millis(left.max(1000).unsigned_abs());
        tokio::time::sleep(left.min(LOOK)).await;
        if stage.quota_until().is_none() {
            room.is_fine(From::YouTube);
        }
    }
}

/// Says whose channel it is, once that is known.
async fn call_it(room: &Room, stage: &Stage) {
    let mut names = stage.channel.subscribe();
    loop {
        let name = names.borrow_and_update().clone();
        let me = name.as_ref().map(|name| {
            let handle = stage.handle.lock().unwrap_or_else(PoisonError::into_inner);
            handle.clone().unwrap_or_else(|| name.clone())
        });
        room.change(|window| window.me(From::YouTube, me.as_deref()));
        room.call(From::YouTube, name);
        if names.changed().await.is_err() {
            return;
        }
    }
}

async fn listen(context: &Context, room: &Room, stage: &Stage, saved: &Connection) {
    let is_own = |live: &Option<Live>| live.as_ref().is_some_and(|l| l.saves == saved.saves);
    let mut lives = stage.live.subscribe();
    let mut last = None;
    loop {
        // It ends only with the source itself.
        let Ok(live) = lives.wait_for(is_own).await.map(|live| live.clone()) else {
            return;
        };
        let Some(live) = live else { continue };
        // Another broadcast, also one without a chat: what was said in the last one goes.
        if last.as_ref() != Some(&live.video) {
            room.change(|window| window.clear(From::YouTube));
            last = Some(live.video);
        }
        if let Some(chat) = live.chat {
            tokio::select! {
                () = read(context, room, stage, saved, &chat) => {}
                _ = lives.changed() => continue,
            }
        }
        // The broadcast has no chat, or that is over.
        room.is_fine(From::YouTube);
        let _ = lives.changed().await;
    }
}

/// Reads one chat until it is over.
async fn read(context: &Context, room: &Room, stage: &Stage, saved: &Connection, chat: &str) {
    let every = chosen(saved);
    let mut page = String::new();
    loop {
        until_shown(context).await;
        let mut query = vec![
            ("part", "snippet,authorDetails"),
            ("maxResults", "200"),
            ("liveChatId", chat),
        ];
        if !page.is_empty() {
            query.push(("pageToken", &page));
        }
        let answer = call(context, stage, &saved.id, "liveChat/messages", &query).await;
        let wait = match answer {
            Ok(answer) => {
                room.is_fine(From::YouTube);
                room.change(|window| {
                    for item in answer["items"].as_array().into_iter().flatten() {
                        take(window, item);
                    }
                });
                page = text(&answer["nextPageToken"]);
                let wait = answer["pollingIntervalMillis"].as_u64().unwrap_or(0);
                pace(every, stage.is_half_used(), wait)
            }
            Err(Not::Gone) => return,
            Err(why) => {
                if let Not::Said(say) = why {
                    room.trouble(From::YouTube, &say);
                }
                // From the last ones again. What was there already is known by its id.
                page.clear();
                AGAIN
            }
        };
        tokio::time::sleep(wait).await;
    }
}

fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_string()
}

fn take(window: &mut Window, item: &Value) {
    let (snippet, by) = (&item["snippet"], &item["authorDetails"]);
    match snippet["type"].as_str().unwrap_or_default() {
        "textMessageEvent" | "superChatEvent" => {
            let shown = text(&snippet["displayMessage"]);
            let typed = text(&snippet["textMessageDetails"]["messageText"]);
            let at = snippet["publishedAt"].as_str();
            let at = at.and_then(|at| at.parse::<Timestamp>().ok());
            window.add(Message {
                from: From::YouTube,
                id: text(&item["id"]),
                by: text(&by["channelId"]),
                name: text(&by["displayName"]),
                text: if shown.is_empty() { typed } else { shown },
                tint: None,
                badge: [
                    ("isChatOwner", "broadcaster"),
                    ("isChatModerator", "mod"),
                    ("isChatSponsor", "sub"),
                ]
                .into_iter()
                .find_map(|(theirs, ours)| (by[theirs] == true).then_some(ours)),
                at: at.unwrap_or_else(Timestamp::now).as_millisecond(),
            });
        }
        "messageDeletedEvent" => {
            let id = text(&snippet["messageDeletedDetails"]["deletedMessageId"]);
            window.take(From::YouTube, &id);
        }
        "userBannedEvent" => {
            let banned = &snippet["userBannedDetails"]["bannedUserDetails"];
            window.take_by(From::YouTube, &text(&banned["channelId"]));
        }
        _ => {}
    }
}

#[test]
fn half_the_quota_is_spent_at_half_the_pace_and_youtube_can_ask_for_less() {
    let all = [(false, 0), (true, 5000), (false, 45_000), (true, 45_000)];
    let waits = |every| all.map(|(is_half, says)| pace(every, is_half, says).as_secs());
    assert_eq!(waits(EVERY), [10, 20, 45, 45]);
    let every = |seconds: f64| chosen(&Connection::new("a", "A").with_field("chat", seconds));
    assert_eq!(waits(every(30.0)), [30, 60, 45, 60]);
    assert_eq!(waits(every(1.0)), [5, 20, 45, 45]);
    assert_eq!(waits(every(900.0)), [120; 4]);
}
