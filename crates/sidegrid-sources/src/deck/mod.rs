//! Virtual decks in the Stream Deck app on this PC. The app has a server of its own for them: we make a deck there, the user puts keys on
//! it in the app, and we are told each key's title and picture. A press goes back, and the app does what the key does. Nothing is
//! installed in the app, and what a key does is not known here.
//!
//! Each deck has a link of its own, and all of them one key that the user has the app trust once.
mod apps;
mod decks;
mod desk;
mod fingers;
mod link;
mod pairing;
pub(crate) mod picture;
mod port;
mod seal;
mod session;
mod shown;
mod slot;
#[cfg(any(test, feature = "stand-in"))]
pub mod stand_in;
#[cfg(test)]
mod tests;
mod wire;

pub use decks::{DECKS, Deck, FORGOTTEN, Gone, KEY, LARGEST, MOST, PLACE};
pub use decks::{decks_of, gone_of, is_free, is_same};

use crate::asleep::{Sleep, Sleeps};
use crate::{Command, Context, Run, Source};
use desk::Desk;
use futures_util::StreamExt;
use futures_util::stream::FuturesUnordered;
use std::collections::HashMap;
use std::time::Duration;
use tokio::sync::mpsc::{Sender, channel};

/// A command that no source.json has: a page is gone, and every finger on it.
pub const GONE: &str = "deck.gone";
/// So many things to do can wait for one deck.
const WAITING: usize = 64;
/// How long the decks get to let go of their keys at the end.
const LAST: Duration = Duration::from_millis(500);

/// What a person has a deck do. A finger is somebody's: the page it is on.
#[derive(Debug, Clone)]
enum Ask {
    /// Down and up again.
    Press(u32),
    Down(u32, String),
    Still(u32, String),
    Up(u32, String),
    Gone(String),
    Page(Page),
    /// Every key goes up, and the PC waits for that.
    Lift(Sleep),
}

#[derive(Debug, Clone, Copy)]
enum Page {
    Next,
    Previous,
    /// As the app counts them, from 0.
    Number(u32),
}

#[derive(Default)]
pub struct StreamDeck {
    /// Where a test has its stand-in.
    port: Option<u16>,
}

impl Source for StreamDeck {
    fn id(&self) -> &'static str {
        "deck"
    }

    fn declares(&self) -> &'static [&'static str] {
        &["deck"]
    }

    fn last(&self) -> Duration {
        LAST
    }

    fn run<'a>(&'a self, context: &'a Context) -> Run<'a> {
        Box::pin(async move {
            let desk = Desk::new(context, self.port);
            tokio::join!(run(&desk), desk.apps.keep_up(context));
            Ok(())
        })
    }
}

/// Runs a slot for each deck, and hands each what it is asked, until the source is to stop. While it waits for something else than in the
/// `select`, no slot goes on: so never for what a slot can hold.
async fn run(desk: &Desk<'_>) {
    let mut slots = FuturesUnordered::new();
    let mut doors: HashMap<String, Sender<Ask>> = HashMap::new();
    let mut sleeps = Sleeps::default();
    desk.look();
    loop {
        for id in desk.ids() {
            if !doors.contains_key(&id) {
                let (door, asks) = channel(WAITING);
                doors.insert(id.clone(), door);
                slots.push(slot::run(desk, id, asks));
            }
        }
        tokio::select! {
            biased;
            () = desk.ctx.stopped() => break,
            sleep = sleeps.next() => {
                for door in doors.values() {
                    let _ = door.try_send(Ask::Lift(sleep.clone()));
                }
            }
            () = desk.ctx.changed() => desk.look(),
            () = desk.apps.read.notified() => desk.look(),
            Some(id) = slots.next(), if !slots.is_empty() => { doors.remove(&id); }
            Some(command) = desk.ctx.command() => hand(&command, &doors),
        }
    }
    desk.leave();
    while slots.next().await.is_some() {}
    desk.apps.over();
}

/// Gives a command to its deck. One that has too much to do doesn't do it: a finger that isn't heard of goes up by itself.
fn hand(command: &Command, doors: &HashMap<String, Sender<Ask>>) {
    let text = |key: &str| command.with[key].as_str().unwrap_or_default();
    let by = text("by").to_string();
    if command.name == GONE {
        for door in doors.values() {
            let _ = door.try_send(Ask::Gone(by.clone()));
        }
        return;
    }
    let key = text("key").parse().ok();
    let ask = match (command.name.as_str(), text("finger"), key) {
        ("deck.press", "", Some(key)) => Some(Ask::Press(key)),
        ("deck.press", "down", Some(key)) => Some(Ask::Down(key, by)),
        ("deck.press", "still", Some(key)) => Some(Ask::Still(key, by)),
        ("deck.press", "up", Some(key)) => Some(Ask::Up(key, by)),
        ("deck.page", ..) => page(text("to")).map(Ask::Page),
        _ => None,
    };
    if let (Some(ask), Some(door)) = (ask, doors.get(text("deck"))) {
        let _ = door.try_send(ask);
    }
}

/// `next`, `previous`, or a number as people count them, from 1.
fn page(to: &str) -> Option<Page> {
    match to {
        "next" => Some(Page::Next),
        "previous" => Some(Page::Previous),
        number => Some(Page::Number(number.parse::<u32>().ok()?.checked_sub(1)?)),
    }
}
