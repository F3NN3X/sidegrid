//! Whether a Twitch channel is live, and how many watch. Asked twice a minute, and only while a page shows it or the chat. The chat is a
//! source of its own, with the same connection: it is told when the stream began.
mod act;
pub(crate) mod api;

use crate::accounts::{Not, while_same};
use crate::chat::{Crowd, From, Viewers, count};
use crate::connection::Connection;
use crate::host::{Context, Run, Source};
use crate::reading::{Reading, State, Stop};
use crate::wake::Wakes;
use api::Channel;
use futures_util::StreamExt;
use futures_util::stream::FuturesUnordered;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::watch;

const EVERY: Duration = Duration::from_secs(30);
/// How often it is looked whether a page shows it.
const LOOK: Duration = Duration::from_secs(1);
/// So many buttons at a time.
const AT_ONCE: usize = 8;
/// Whether the stream of who is signed in is on, also when another channel is shown.
const OWN: &str = "twitch.own";
/// What a connection says while no page shows it.
pub(crate) const NOT_SHOWN: &str = "Signed in. Data loads when a page uses it.";

/// When the stream that is on began, in milliseconds since 1970. None: none is, or it isn't known.
pub(crate) type Began = Arc<watch::Sender<Option<i64>>>;

pub struct Twitch(Began, Crowd);

impl Twitch {
    pub(crate) fn new(began: Began, crowd: Crowd) -> Self {
        Self(began, crowd)
    }
}

impl Source for Twitch {
    fn id(&self) -> &'static str {
        "twitch"
    }
    fn declares(&self) -> &'static [&'static str] {
        &["twitch"]
    }
    fn answers(&self) -> bool {
        true
    }
    fn does_unread(&self) -> bool {
        true
    }
    fn run<'a>(&'a self, context: &'a Context) -> Run<'a> {
        Box::pin(serve(context, self))
    }
}

async fn serve(context: &Context, own: &Twitch) -> Result<(), Stop> {
    tokio::select! {
        done = read(context, own) => done,
        () = press(context) => Ok(()),
    }
}

async fn read(context: &Context, own: &Twitch) -> Result<(), Stop> {
    loop {
        let saved = [context.connections().into_iter().next()];
        let work = run(context, own, saved[0].as_ref());
        while_same(context, &["twitch"], &saved, work).await;
        if context.stopping() {
            return Ok(());
        }
    }
}

/// Does what the buttons ask for, each as it comes: one that waited for another would be done after its time. Beside the reading, which begins
/// anew with each sign-in: what has begun here goes on to its end, or it would be done at Twitch and said not to be.
async fn press(context: &Context) {
    let known = act::Known::default();
    let mut busy = FuturesUnordered::new();
    loop {
        tokio::select! {
            asked = context.asked(), if busy.len() < AT_ONCE => match asked {
                Some(asked) => busy.push(act::one(context, &known, asked)),
                None => return,
            },
            Some(()) = busy.next() => {}
        }
    }
}

fn publish(context: &Context, channel: Option<&str>, now: Option<&Channel>, own: Option<bool>) {
    let viewers = now.and_then(|now| now.viewers);
    context.publish(vec![
        Reading::new("twitch.channel", channel),
        Reading::new("twitch.live", now.map(|now| now.live)),
        Reading::new(OWN, own),
        // Empty while it isn't live: that nobody watches is something else.
        Reading::new("twitch.viewers", viewers),
    ]);
}

/// Waits until a page shows one of these, and says so of the connection while none does.
pub(crate) async fn until_shown(context: &Context, id: &str, names: &[&str]) {
    let is_shown = || names.iter().any(|name| context.wanted(name));
    if is_shown() {
        return;
    }
    let note = Some(NOT_SHOWN.to_string());
    context.connection(id, State::Ok { note });
    while !is_shown() {
        tokio::time::sleep(LOOK).await;
    }
}

/// Says that a connection is read, or why not.
pub(crate) fn tell(context: &Context, id: &str, why: Option<&Not>) {
    let state = match why {
        None => State::Ok { note: None },
        Some(Not::Said(say)) => State::Stopped {
            code: "service".into(),
            say: say.clone(),
        },
        // What was said before still holds, or the server says it.
        Some(_) => return,
    };
    context.state(state.clone());
    context.connection(id, state);
}

/// Reads for one connection, until it is another one.
async fn run(context: &Context, Twitch(began, crowd): &Twitch, saved: Option<&Connection>) {
    began.send_replace(None);
    publish(context, None, None, None);
    context.state(State::Ok { note: None });
    let start = saved.map_or(Viewers::None, |_| Viewers::Unknown);
    count(crowd, From::Twitch, start);
    let Some(saved) = saved else {
        return std::future::pending().await;
    };
    let (mut channel, mut me) = (None, None);
    let mut wakes = Wakes::default();
    loop {
        until_shown(context, &saved.id, &["twitch.*", "chat.*", "chat"]).await;
        match look(context, saved, &mut channel).await {
            Ok(now) => {
                began.send_if_modified(|at| {
                    let is_new = *at != now.began;
                    *at = now.began;
                    is_new
                });
                let own = is_own_live(context, saved, &now, &mut me).await;
                publish(context, channel.as_deref(), Some(&now), own);
                let viewers = match (now.live, now.viewers) {
                    (false, _) => Viewers::None,
                    (true, viewers) => viewers.map_or(Viewers::Unknown, Viewers::Count),
                };
                count(crowd, From::Twitch, viewers);
                tell(context, &saved.id, None);
            }
            Err(why) => {
                count(crowd, From::Twitch, Viewers::Unknown);
                tell(context, &saved.id, Some(&why));
            }
        }
        wakes.rest(EVERY).await;
    }
}

/// None: nobody wants to know, or Twitch doesn't say. `me` is the name of who is signed in, kept once it is known.
async fn is_own_live(
    context: &Context,
    saved: &Connection,
    shown: &Channel,
    me: &mut Option<String>,
) -> Option<bool> {
    if saved.text("channel").unwrap_or_default().trim().is_empty() {
        return Some(shown.live);
    }
    if !context.wanted(OWN) {
        return None;
    }
    if me.is_none() {
        *me = Some(api::own(context, &saved.id).await.ok()?);
    }
    let own = api::channel(context, &saved.id, me.as_deref()?).await;
    own.ok().map(|own| own.live)
}

/// `name` is the channel, kept once it is known.
async fn look(
    context: &Context,
    saved: &Connection,
    name: &mut Option<String>,
) -> Result<Channel, Not> {
    if name.is_none() {
        *name = Some(match api::chosen(context, saved).await? {
            Some(chosen) => chosen,
            None => api::own(context, &saved.id).await?,
        });
    }
    api::channel(context, &saved.id, name.as_deref().unwrap_or_default()).await
}
