//! A connection of a plugin that stays open, on a task of its own: it is opened, signed in to and listened to here. What comes waits in a
//! line until the connection's thread has the script read it. The script has no part in any of this: it can't open one, can't say
//! anything, and hears nothing before the sign-in is done.
//!
//! Nothing that came is dropped, because then what the script knows would be wrong. When the line is full nothing more is read from the
//! server until there is room, so one that says too much only holds itself.
use super::door::{No, REPEATS};
use super::one::{One, lock};
use super::sending::holds;
use serde_json::{Value, json};
use sidegrid_scripts::{Load, Trouble, held};
use sidegrid_sources::asking::{Event, Fail, Heard, Live, Lost};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::{Notify, Semaphore};
use tokio::time::{sleep, timeout};

/// So many are open at once, of all plugins. The next one waits, and what stands in for it goes on.
static OPEN: Semaphore = Semaphore::const_new(32);
const OPENING: Duration = Duration::from_secs(15);
const SIGNING_IN: Duration = Duration::from_secs(10);
/// After so long without a word the other side is asked whether it is there, and has so long to say so.
const SILENCE: Duration = Duration::from_secs(30);
const ANSWER: Duration = Duration::from_secs(20);
/// So many messages wait, and so much, in bytes of memory: a call of the script gets no more either. One alone may be larger.
const MOST: usize = 1000;
const MOST_HELD: usize = 16 * 1024 * 1024;

/// Why it isn't open any more, or never was.
#[derive(Debug, Clone, PartialEq)]
pub enum End {
    No(No),
    /// The server said no to what it was signed in to with.
    Refused,
    /// It never said whether that was right.
    Unsure,
    /// It repeated a key.
    Key,
    /// A message was too large.
    Large,
    /// A message wasn't JSON.
    Form,
    Lost,
}

impl End {
    /// For a person, as a whole sentence.
    pub fn plain(&self) -> String {
        match self {
            Self::No(no) if no.certificate().is_some() => no.plain(),
            Self::No(_) => "Can't open a live connection.".into(),
            Self::Refused => "Live connection rejected the access key.".into(),
            Self::Unsure => "Live connection sign-in timed out.".into(),
            Self::Key => REPEATS.into(),
            Self::Large | Self::Form | Self::Lost => "Live connection lost.".into(),
        }
    }

    /// For the log, when there is more to say. Nothing that came is in it.
    pub fn log(&self) -> Option<String> {
        match self {
            Self::No(No::Path(why)) => Some(why.clone()),
            Self::No(no) => Some(no.plain()),
            Self::Large => Some("a message was too large".into()),
            Self::Form => Some("a message wasn't JSON".into()),
            _ => None,
        }
    }

    /// How long the server or the way to it is to be left alone, when that is known.
    pub fn wait(&self) -> Option<Duration> {
        match self {
            Self::No(No::Net(Fail::Wait(left))) => Some(left.time),
            _ => None,
        }
    }
}

/// How much of the processor reading takes. What is thrown away costs the script nothing, so nothing else holds a server that says too much.
#[derive(Default)]
struct Effort(Duration);

/// So long somebody reads without a rest, and rests four times as long then.
const READING: Duration = Duration::from_millis(50);

impl Effort {
    /// It waited so long for a message, and was busy with it for so long. How long it has to rest now, if it has to.
    fn rests(&mut self, waited: Duration, busy: Duration) -> Option<Duration> {
        self.0 = self.0.saturating_sub(waited / 4) + busy;
        (self.0 >= READING).then(|| std::mem::take(&mut self.0) * 4)
    }
}

#[derive(Default)]
struct Waiting {
    messages: VecDeque<(Value, usize)>,
    held: usize,
    is_ready: bool,
    has_binary: bool,
    end: Option<End>,
}

/// What came and wasn't read yet.
#[derive(Default)]
pub struct Line {
    waiting: Mutex<Waiting>,
    room: Notify,
}

/// How a line is doing.
pub struct Seen {
    /// Open, and signed in.
    pub is_ready: bool,
    pub has_messages: bool,
    pub has_binary: bool,
    pub end: Option<End>,
}

impl Line {
    pub fn look(&self) -> Seen {
        let waiting = lock(&self.waiting);
        Seen {
            is_ready: waiting.is_ready,
            has_messages: !waiting.messages.is_empty(),
            has_binary: waiting.has_binary,
            end: waiting.end.clone(),
        }
    }

    /// As many as one call may get, the oldest first.
    pub fn take(&self) -> Vec<Value> {
        let mut waiting = lock(&self.waiting);
        let (mut taken, mut held) = (Vec::new(), 0);
        while let Some((_, own)) = waiting.messages.front() {
            if !taken.is_empty() && held + own > MOST_HELD {
                break;
            }
            let Some((message, own)) = waiting.messages.pop_front() else {
                break;
            };
            held += own;
            taken.push(message);
        }
        waiting.held -= held;
        drop(waiting);
        self.room.notify_one();
        taken
    }

    /// Puts one in. Whether it is the only one, so somebody has to be told.
    fn put(&self, message: Value) -> bool {
        let own = held(&message);
        let mut waiting = lock(&self.waiting);
        waiting.held += own;
        waiting.messages.push_back((message, own));
        waiting.messages.len() == 1
    }

    async fn has_room(&self) {
        loop {
            {
                let waiting = lock(&self.waiting);
                if waiting.messages.len() < MOST && waiting.held < MOST_HELD {
                    return;
                }
            }
            self.room.notified().await;
        }
    }
}

/// Holds one open until it is lost or its connection is over, and says in the line how that went.
pub async fn hold(one: Arc<One>, name: String, line: Arc<Line>) {
    let holder = Holder {
        says: &one.brought.plugin["live"][&name],
        name: &name,
        one: &one,
        line: &line,
    };
    let end = tokio::select! {
        () = one.ends() => return,
        end = holder.run() => end,
    };
    lock(&line.waiting).end = end.err();
    one.hurry.notify_one();
}

struct Holder<'a> {
    one: &'a One,
    name: &'a str,
    /// What plugin.json says of it.
    says: &'a Value,
    line: &'a Line,
}

/// It never comes to an end that is good.
enum Never {}

fn late<T>(_: T) -> End {
    End::No(Fail::Error("it did not answer in time".into()).into())
}

impl From<Lost> for End {
    fn from(lost: Lost) -> Self {
        match lost {
            Lost::Large => Self::Large,
            Lost::Gone => Self::Lost,
        }
    }
}

impl Holder<'_> {
    async fn run(&self) -> Result<Never, End> {
        let _turn = OPEN.acquire().await.map_err(|_| End::Lost)?;
        let door = &self.one.door;
        let path = self.says["path"].as_str().unwrap_or_default();
        let url = door.url(path, &door.fields).map_err(End::No)?;
        if self.says["kind"] == "events" {
            let events = timeout(OPENING, door.events(url)).await;
            let mut events = events.map_err(late)?.map_err(End::No)?;
            self.is_ready();
            let mut effort = Effort::default();
            loop {
                self.line.has_room().await;
                let began = Instant::now();
                let event = events.next().await?;
                let came = Instant::now();
                self.event(event)?;
                if let Some(rest) = effort.rests(came - began, came.elapsed()) {
                    sleep(rest).await;
                }
            }
        }
        let live = timeout(OPENING, door.live(url)).await;
        let mut live = live.map_err(late)?.map_err(End::No)?;
        if let Some(opens) = door.opens.get(self.name) {
            if let Some(send) = &opens.sign_in {
                let signed = timeout(SIGNING_IN, self.sign_in(&mut live, send)).await;
                signed.map_err(|_| End::Unsure)??;
            }
            for message in &opens.start {
                live.say(message.to_string()).await?;
            }
        }
        self.is_ready();
        self.listen(&mut live).await
    }

    fn is_ready(&self) {
        lock(&self.line.waiting).is_ready = true;
        self.one.hurry.notify_one();
    }

    /// What is said before this is done is nobody's to hear: a server can say there what it likes.
    async fn sign_in(&self, live: &mut Live, send: &Value) -> Result<(), End> {
        let says = &self.says["signIn"];
        if says.get("when").is_some() {
            while !self.is(live, &says["when"], &Value::Null).await? {}
        }
        live.say(send.to_string()).await?;
        while !self.is(live, &says["done"], &says["refused"]).await? {}
        Ok(())
    }

    /// Whether the next thing it says is this.
    async fn is(&self, live: &mut Live, this: &Value, refused: &Value) -> Result<bool, End> {
        let Heard::Text(text) = live.hear().await? else {
            return Ok(false);
        };
        let Ok(message) = Load::default().json(&text) else {
            return Ok(false);
        };
        if refused.is_object() && holds(refused, &message) {
            return Err(End::Refused);
        }
        Ok(holds(this, &message))
    }

    async fn listen(&self, live: &mut Live) -> Result<Never, End> {
        let mut is_asked = false;
        let mut effort = Effort::default();
        loop {
            self.line.has_room().await;
            let began = Instant::now();
            let wait = if is_asked { ANSWER } else { SILENCE };
            let heard = match timeout(wait, live.hear()).await {
                Ok(heard) => heard?,
                Err(_) if is_asked => return Err(End::Lost),
                Err(_) => {
                    live.ping().await?;
                    is_asked = true;
                    continue;
                }
            };
            is_asked = false;
            let came = Instant::now();
            match heard {
                Heard::Text(text) => {
                    let message = self.read(&text)?;
                    self.hand(message)?;
                }
                Heard::Binary => lock(&self.line.waiting).has_binary = true,
                Heard::Life => {}
            }
            if let Some(rest) = effort.rests(came - began, came.elapsed()) {
                sleep(rest).await;
            }
        }
    }

    /// What a message says, or none when it isn't JSON and should be.
    fn read(&self, text: &str) -> Result<Option<Value>, End> {
        if self.one.door.keys().are_in(text) {
            return Err(End::Key);
        }
        let load = Load::default();
        let read = match self.says["as"] == "text" {
            true => load.plain(text.to_string()),
            false => load.json(text),
        };
        match read {
            Ok(message) => Ok(Some(message)),
            Err(Trouble::Big) => Err(End::Large),
            Err(_) => Ok(None),
        }
    }

    fn event(&self, event: Event) -> Result<(), End> {
        let keys = self.one.door.keys();
        if keys.are_in(&event.event) || keys.are_in(&event.id) {
            return Err(End::Key);
        }
        // With nothing in it, its name says it all.
        let data = match event.data.is_empty() {
            true => Some(Value::Null),
            false => self.read(&event.data)?,
        };
        let is_read = data.is_some();
        let message = json!({ "event": event.event, "id": event.id, "data": data });
        // One that nobody asked for may hold what it likes.
        let is_wanted = self.is_wanted(&message);
        self.hand((is_read || !is_wanted).then_some(message))
    }

    fn is_wanted(&self, message: &Value) -> bool {
        let only = &self.says["only"];
        !only.is_object() || holds(only, message)
    }

    fn hand(&self, message: Option<Value>) -> Result<(), End> {
        let Some(message) = message else {
            // Many say a word now and then to keep it open, and that is no message.
            return match self.says["only"].is_object() && self.says["kind"] != "events" {
                true => Ok(()),
                false => Err(End::Form),
            };
        };
        if self.is_wanted(&message) && self.line.put(message) {
            self.one.hurry.notify_one();
        }
        Ok(())
    }
}

#[test]
fn a_line_gives_what_came_in_order_and_no_more_than_a_call_may_get() {
    let line = Line::default();
    // One that takes most of the room, twice, and a small one.
    let large = json!("x".repeat(MOST_HELD - 1000));
    assert!(line.put(large.clone()));
    assert!(!line.put(large.clone()));
    assert!(!line.put(json!(3)));
    assert_eq!(line.take(), std::slice::from_ref(&large));
    assert_eq!(line.take(), [large, json!(3)]);
    assert!(line.take().is_empty() && line.put(json!(4)));
}

#[test]
fn whoever_reads_without_a_rest_gets_a_fifth_of_the_time() {
    let ms = Duration::from_millis;
    let mut effort = Effort::default();
    let rests: Vec<_> = (0..10)
        .filter_map(|_| effort.rests(ms(0), ms(10)))
        .collect();
    assert_eq!(rests, [ms(200), ms(200)]);
    // Now and then a large one is nothing.
    assert!((0..100).all(|_| effort.rests(ms(1000), ms(40)).is_none()));
}

#[tokio::test]
async fn a_full_line_waits_until_somebody_reads() {
    let line = Line::default();
    for n in 0..MOST {
        line.has_room().await;
        line.put(json!(n));
    }
    let is_full = timeout(Duration::from_millis(50), line.has_room()).await;
    assert!(is_full.is_err());
    assert_eq!(line.take().len(), MOST);
    line.has_room().await;
}
