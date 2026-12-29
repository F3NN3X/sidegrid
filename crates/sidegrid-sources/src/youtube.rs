//! Whether the user is live on YouTube, and how many watch. Only while a page shows it or the chat, because each answer costs a part of
//! the day's quota. The chat is a source of its own: it reads the broadcast that is found here.
pub(crate) mod api;
mod quota;

use crate::accounts::{Not, while_same};
use crate::chat::{Crowd, From, Viewers, count};
use crate::connection::Connection;
use crate::host::{Context, Run, Source};
use crate::reading::{Reading, State, Stop};
use crate::twitch::{tell, until_shown};
use crate::wake::Wakes;
use api::Live;
use jiff::Timestamp;
use jiff::tz::TimeZone;
use quota::Quota;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use tokio::sync::watch;

/// How often a broadcast is looked for, and how often its viewers are counted.
const FIND: Duration = Duration::from_secs(60);
const COUNT: Duration = Duration::from_secs(30);
/// So many broadcasts that are over are remembered.
const OVER: usize = 16;

/// What this source and the chat share: the broadcast that is on, whose channel it is, and one quota.
#[derive(Default)]
pub(crate) struct Stage {
    quota: Mutex<Quota>,
    /// Told when it is used up.
    pub spent: watch::Sender<()>,
    /// Told when the count is another one.
    counted: watch::Sender<()>,
    pub live: watch::Sender<Option<Live>>,
    pub channel: watch::Sender<Option<String>>,
    /// How many watch here and elsewhere.
    pub crowd: Crowd,
    /// What others call the channel in a chat: @handle. Known as soon as `channel` is, if it has one.
    pub handle: Mutex<Option<String>>,
}

impl Stage {
    fn quota(&self) -> std::sync::MutexGuard<'_, Quota> {
        self.quota.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Until when nothing may be asked, in milliseconds since 1970.
    pub fn quota_until(&self) -> Option<i64> {
        self.quota().until(Timestamp::now().as_millisecond())
    }

    fn quota_used_up(&self) {
        self.quota().used_up(Timestamp::now().as_millisecond());
        self.spent.send_replace(());
        self.counted.send_replace(());
    }

    fn spend(&self, units: u32) {
        self.quota().spend(units, Timestamp::now().as_millisecond());
        self.counted.send_replace(());
    }

    /// Whether half of what there is for a day is gone.
    pub fn is_half_used(&self) -> bool {
        self.quota().is_half(Timestamp::now().as_millisecond())
    }
}

pub struct YouTube(Arc<Stage>);

impl YouTube {
    pub(crate) fn new(stage: Arc<Stage>) -> Self {
        Self(stage)
    }
}

impl Source for YouTube {
    fn id(&self) -> &'static str {
        "youtube"
    }
    fn declares(&self) -> &'static [&'static str] {
        &["youtube"]
    }
    fn run<'a>(&'a self, context: &'a Context) -> Run<'a> {
        Box::pin(serve(context, &self.0))
    }
}

/// Reads the count that was kept, and then keeps it each time it is another one. Nothing is written before it could be read.
async fn keep_count(context: &Context, stage: &Stage) {
    let mut counted = stage.counted.subscribe();
    let kept = loop {
        if let Ok(kept) = context.kept().await {
            break kept;
        }
        tokio::time::sleep(FIND).await;
    };
    if let Some(kept) = kept {
        stage.quota().read(&kept);
    }
    while counted.changed().await.is_ok() {
        let told = stage.quota().told();
        context.keep(told).await;
    }
}

async fn serve(context: &Context, stage: &Stage) -> Result<(), Stop> {
    tokio::select! {
        ended = look_on(context, stage) => ended,
        () = keep_count(context, stage) => Ok(()),
    }
}

async fn look_on(context: &Context, stage: &Stage) -> Result<(), Stop> {
    loop {
        let saved = [context.connections().into_iter().next()];
        let work = run(context, stage, saved[0].as_ref());
        while_same(context, &["youtube"], &saved, work).await;
        if context.stopping() {
            return Ok(());
        }
    }
}

/// `live`: whether it is, and how many watch.
fn publish(context: &Context, stage: &Stage, live: Option<(bool, Option<u64>)>) {
    let channel = live.and(stage.channel.borrow().clone());
    let viewers = live.and_then(|(_, viewers)| viewers);
    context.publish(vec![
        Reading::new("youtube.channel", channel),
        Reading::new("youtube.live", live.map(|(is_live, _)| is_live)),
        Reading::new("youtube.viewers", viewers),
    ]);
}

/// What is said while the quota is used up. The time is this PC's own.
pub(crate) fn until(at: i64) -> String {
    let at = Timestamp::from_millisecond(at).unwrap_or_default();
    let at = at.to_zoned(TimeZone::system()).strftime("%H:%M");
    format!("YouTube daily limit reached. Retrying at {at}.")
}

async fn run(context: &Context, stage: &Stage, saved: Option<&Connection>) {
    stage.live.send_replace(None);
    stage.channel.send_replace(None);
    publish(context, stage, None);
    context.state(State::Ok { note: None });
    let start = saved.map_or(Viewers::None, |_| Viewers::Unknown);
    count(&stage.crowd, From::YouTube, start);
    let Some(saved) = saved else {
        return std::future::pending().await;
    };
    let mut over = Vec::new();
    let mut wakes = Wakes::default();
    loop {
        until_shown(context, &saved.id, &["youtube.*", "chat.*", "chat"]).await;
        let wait = match look(context, stage, saved, &mut over).await {
            Ok(live) => {
                publish(context, stage, Some(live));
                let viewers = match live {
                    (false, _) => Viewers::None,
                    (true, viewers) => viewers.map_or(Viewers::Unknown, Viewers::Count),
                };
                count(&stage.crowd, From::YouTube, viewers);
                tell(context, &saved.id, None);
                if live.0 { COUNT } else { FIND }
            }
            Err(Not::Quota) => {
                count(&stage.crowd, From::YouTube, Viewers::Unknown);
                stage.live.send_replace(None);
                publish(context, stage, None);
                let at = stage.quota_until().unwrap_or_default();
                tell(context, &saved.id, Some(&Not::Said(until(at))));
                FIND
            }
            Err(why) => {
                count(&stage.crowd, From::YouTube, Viewers::Unknown);
                tell(context, &saved.id, Some(&why));
                FIND
            }
        };
        wakes.rest(wait).await;
    }
}

/// Whether it is live, and how many watch.
async fn look(
    context: &Context,
    stage: &Stage,
    saved: &Connection,
    over: &mut Vec<String>,
) -> Result<(bool, Option<u64>), Not> {
    let id = &saved.id;
    if stage.channel.borrow().is_none() {
        let channel = api::channel(context, stage, id).await?;
        stage.channel.send_replace(Some(channel));
    }
    let known = stage.live.borrow().clone();
    let live = match known {
        Some(live) => live,
        None => match api::find(context, stage, saved, over).await? {
            Some(live) => live,
            None => return Ok((false, None)),
        },
    };
    match api::viewers(context, stage, id, &live.video).await? {
        Some(viewers) => {
            stage.live.send_if_modified(|now| {
                let is_new = now.as_ref() != Some(&live);
                *now = Some(live);
                is_new
            });
            Ok((true, viewers))
        }
        None => {
            stage.live.send_replace(None);
            if over.len() == OVER {
                over.remove(0);
            }
            over.push(live.video);
            Ok((false, None))
        }
    }
}
