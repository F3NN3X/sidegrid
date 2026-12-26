//! The chats of the user's streams in one list, the newest at the end: Twitch's and YouTube's, with the connections of those two. It
//! only reads, and only while a page shows it. What is said there is in memory alone: never on the disk, and never in the log.
mod irc;
mod twitch;
mod window;
mod youtube;

use crate::accounts::while_same;
use crate::connection::Connection;
use crate::host::{Context, Run, Source};
use crate::reading::{Reading, State, Stop};
use crate::twitch::Began;
use crate::youtube::Stage;
use futures_util::future::join3;
use serde_json::Value;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use tokio::sync::{Notify, watch};
pub(crate) use window::From;
use window::Window;

/// Whose connections it reads with, in the order of [`From`].
const SOURCES: [&str; 2] = ["twitch", "youtube"];
/// However fast people write, the list goes out only so often.
const BETWEEN: Duration = Duration::from_millis(250);
const LOOK: Duration = Duration::from_secs(1);

/// How many watch on one of the two, as its own source reads it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Viewers {
    /// It isn't connected, or not live.
    #[default]
    None,
    /// It is connected, and nobody knows how many watch.
    Unknown,
    Count(u64),
}

/// Those of each of the two, in the order of [`From`].
pub(crate) type Crowd = Arc<watch::Sender<[Viewers; 2]>>;

/// Says how many watch there now.
pub(crate) fn count(crowd: &Crowd, from: From, viewers: Viewers) {
    crowd.send_if_modified(|all| std::mem::replace(&mut all[from as usize], viewers) != viewers);
}

/// All of them. A part is never told as if it were all.
fn sum(all: [Viewers; 2]) -> Option<u64> {
    let counts = all.into_iter().filter(|one| *one != Viewers::None);
    let counts = counts.map(|one| match one {
        Viewers::Count(count) => Some(count),
        _ => None,
    });
    let all: Vec<u64> = counts.collect::<Option<_>>()?;
    all.into_iter().reduce(u64::saturating_add)
}

#[test]
fn a_part_of_the_viewers_is_never_told_as_all_of_them() {
    use Viewers::{Count, None as Nobody, Unknown};
    assert_eq!(sum([Count(3), Count(4)]), Some(7));
    assert_eq!(sum([Count(3), Nobody]), Some(3));
    assert_eq!(sum([Count(3), Unknown]), None);
    assert_eq!(sum([Nobody, Nobody]), None);
}

pub struct Chat {
    stage: Arc<Stage>,
    began: Began,
}

impl Chat {
    pub(crate) fn new(stage: Arc<Stage>, began: Began) -> Self {
        Self { stage, began }
    }
}

impl Source for Chat {
    fn id(&self) -> &'static str {
        "chat"
    }
    fn declares(&self) -> &'static [&'static str] {
        &["chat"]
    }
    fn run<'a>(&'a self, context: &'a Context) -> Run<'a> {
        Box::pin(serve(context, self))
    }
}

/// What is known of one of the two.
#[derive(Default)]
struct Side {
    is_there: bool,
    channel: Option<String>,
    /// Why it isn't read.
    trouble: Option<String>,
}

#[derive(Default)]
struct Room {
    window: Mutex<Window>,
    sides: Mutex<[Side; 2]>,
    /// Told when something is to be shown.
    is_new: Notify,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Room {
    fn change(&self, change: impl FnOnce(&mut Window)) {
        change(&mut lock(&self.window));
        self.is_new.notify_one();
    }

    fn side(&self, from: From, change: impl FnOnce(&mut Side)) {
        change(&mut lock(&self.sides)[from as usize]);
        self.is_new.notify_one();
    }

    fn call(&self, from: From, channel: Option<String>) {
        self.side(from, |side| side.channel = channel);
    }

    fn trouble(&self, from: From, say: &str) {
        self.side(from, |side| side.trouble = Some(say.to_string()));
    }

    fn is_fine(&self, from: From) {
        self.side(from, |side| side.trouble = None);
    }

    /// Begins with another connection, or none: what was said with the last one goes.
    fn begin(&self, from: From, saved: Option<&Connection>) {
        let is_there = saved.is_some();
        self.change(|window| {
            window.clear(from);
            window.me(from, None);
        });
        self.side(from, |side| {
            *side = Side {
                is_there,
                ..Side::default()
            };
        });
    }

    /// The values, and how the source is doing.
    fn now(&self) -> (Vec<Reading>, State) {
        let sides = lock(&self.sides);
        let there: Vec<_> = sides.iter().filter(|side| side.is_there).collect();
        let channels: Vec<_> = there.iter().filter_map(|s| s.channel.clone()).collect();
        let troubles: Vec<_> = there.iter().filter_map(|s| s.trouble.clone()).collect();
        let rows = if there.is_empty() {
            Value::Null
        } else {
            lock(&self.window).rows()
        };
        let channel = (!channels.is_empty()).then(|| channels.join(" · "));
        let values = vec![
            Reading::new("chat", rows),
            Reading::new("chat.channel", channel),
        ];
        let say = troubles.join(" ");
        let state = if !there.is_empty() && troubles.len() == there.len() {
            let code = "service".into();
            State::Stopped { code, say }
        } else {
            let note = Some(say).filter(|say| !say.is_empty());
            State::Ok { note }
        };
        (values, state)
    }
}

fn is_shown(context: &Context) -> bool {
    context.wanted("chat") || context.wanted("chat.channel")
}

async fn until_shown(context: &Context) {
    while !is_shown(context) {
        tokio::time::sleep(LOOK).await;
    }
}

async fn serve(context: &Context, chat: &Chat) -> Result<(), Stop> {
    let room = Room::default();
    let all = join3(
        follow(context, &room, chat, From::Twitch),
        follow(context, &room, chat, From::YouTube),
        show(context, &room, &chat.stage.crowd),
    );
    tokio::select! {
        biased;
        () = context.stopped() => {}
        _ = all => {}
    }
    Ok(())
}

/// Reads one of the two, with the connection it has now. Another connection there is nothing to the other one.
async fn follow(context: &Context, room: &Room, chat: &Chat, from: From) {
    let source = [SOURCES[from as usize]];
    loop {
        let saved = [context.connections_of(source[0]).into_iter().next()];
        let own = saved[0].as_ref();
        room.begin(from, own);
        let work = async {
            match from {
                From::Twitch => twitch::run(context, room, &chat.began, own).await,
                From::YouTube => youtube::run(context, room, &chat.stage, own).await,
            }
        };
        while_same(context, &source, &saved, work).await;
        if context.stopping() {
            return;
        }
    }
}

async fn show(context: &Context, room: &Room, crowd: &Crowd) {
    let mut told = None;
    let mut crowd = crowd.subscribe();
    loop {
        let (mut values, state) = room.now();
        let all = *crowd.borrow_and_update();
        values.push(Reading::new("chat.viewers", sum(all)));
        context.publish(values);
        if told.as_ref() != Some(&state) {
            context.state(state.clone());
            told = Some(state);
        }
        tokio::time::sleep(BETWEEN).await;
        tokio::select! {
            () = room.is_new.notified() => {}
            Ok(()) = crowd.changed() => {}
        }
    }
}
