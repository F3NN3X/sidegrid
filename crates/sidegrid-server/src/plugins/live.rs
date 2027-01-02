//! A connection of a plugin that stays open, on a task of its own: it is opened, signed in to and listened to here. What comes waits in a
//! line until the connection's thread has the script read it. The script has no part in any of this: it can't open one, can't say
//! anything, and hears nothing before the sign-in is done.
//!
//! Nothing that came is dropped, because then what the script knows would be wrong. When the line is full nothing more is read from the
//! server until there is room, so one that says too much only holds itself.
use super::door::{No, repeats};
use super::keys::Repeated;
use super::one::{One, lock};
use super::sending::holds;
use serde_json::{Value, json};
use sidegrid_scripts::{Load, MOST_OF_CALL, Size, Trouble};
use sidegrid_sources::asking::{Effort, Event, Fail, Heard, Live, Lost};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::{Notify, Semaphore};
use tokio::time::timeout;

/// So many are open at once, of all plugins. The next one waits, and what stands in for it goes on.
static OPEN: Semaphore = Semaphore::const_new(32);
const OPENING: Duration = Duration::from_secs(15);
const SIGNING_IN: Duration = Duration::from_secs(10);
/// After so long without a word the other side is asked whether it is there, and has so long to say so.
const SILENCE: Duration = Duration::from_secs(30);
const ANSWER: Duration = Duration::from_secs(20);
/// So many messages wait, and so much, in bytes of memory.
const MOST: usize = 1000;
const MOST_HELD: usize = 16 * 1024 * 1024;

/// Why it isn't open any more, or never was.
#[derive(Debug, Clone, PartialEq)]
pub enum End {
    No(No),
    /// The server said no to what it was signed in to with.
    Refused,
    /// It said that this key may not have this.
    Forbidden,
    /// The key was sent, and it never said whether that was right: it closed, or was silent.
    Unsure,
    /// It repeated a key.
    Key(Repeated),
    /// A message was too large.
    Large,
    /// A message wasn't JSON.
    Form,
    Lost,
}

/// For the log: never what the cookie holds.
pub fn has_cookie(name: &str) -> String {
    format!("what came is held back, as it has the cookie \"{name}\" of the sign-in in it")
}

impl End {
    /// For a person, as a whole sentence.
    pub fn plain(&self) -> String {
        match self {
            Self::No(no) if no.certificate().is_some() => no.plain(),
            Self::No(_) => "Can't open a live connection.".into(),
            Self::Refused | Self::Forbidden => "Live connection rejected the access key.".into(),
            Self::Unsure => "Live connection sign-in wasn't confirmed.".into(),
            Self::Key(what) => repeats(what),
            Self::Large | Self::Form | Self::Lost => "Live connection lost.".into(),
        }
    }

    /// For the log, when there is more to say. Nothing that came is in it.
    pub fn log(&self) -> Option<String> {
        match self {
            Self::No(No::Path(why)) => Some(why.clone()),
            Self::No(no) => Some(no.plain()),
            Self::Key(Repeated::Cookie(name)) => Some(has_cookie(name)),
            Self::Large => Some("a message was too large".into()),
            Self::Form => Some("a message wasn't JSON".into()),
            _ => None,
        }
    }

    /// An ordinary loss: nobody was there, or it broke off. Nothing but time stands in the way of the next.
    pub fn is_loss(&self) -> bool {
        matches!(self, Self::Lost | Self::No(_))
    }

    /// How long the server or the way to it is to be left alone, when that is known.
    pub fn wait(&self) -> Option<Duration> {
        match self {
            Self::No(No::Net(Fail::Wait(left))) => Some(left.time),
            _ => None,
        }
    }
}

#[derive(Default)]
struct Waiting {
    messages: VecDeque<(Value, Size)>,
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
    /// One that is over like this.
    #[cfg(test)]
    pub fn ended(end: End) -> Self {
        let line = Self::default();
        lock(&line.waiting).end = Some(end);
        line
    }

    pub fn look(&self) -> Seen {
        let waiting = lock(&self.waiting);
        Seen {
            is_ready: waiting.is_ready,
            has_messages: !waiting.messages.is_empty(),
            has_binary: waiting.has_binary,
            end: waiting.end.clone(),
        }
    }

    /// As many as one call may get, the oldest first. `given`: what the call gets beside them. One alone that is too large is given all
    /// the same, and the call says so.
    pub fn take(&self, given: Size) -> Vec<Value> {
        let mut waiting = lock(&self.waiting);
        let (mut taken, mut all, mut held) = (Vec::new(), given, 0);
        while let Some((_, own)) = waiting.messages.front() {
            all = all.and(*own);
            if !taken.is_empty() && !all.fits_in(MOST_OF_CALL) {
                break;
            }
            let Some((message, own)) = waiting.messages.pop_front() else {
                break;
            };
            held += own.held;
            taken.push(message);
        }
        waiting.held = waiting.held.saturating_sub(held);
        drop(waiting);
        self.room.notify_one();
        taken
    }

    /// Lets all go that came, for whom it is enough that something did. Whether something had.
    pub fn clear(&self) -> bool {
        let mut waiting = lock(&self.waiting);
        waiting.held = 0;
        let had = !std::mem::take(&mut waiting.messages).is_empty();
        drop(waiting);
        self.room.notify_one();
        had
    }

    /// Puts one in. Whether it is the only one, so somebody has to be told.
    fn put(&self, message: Value) -> Result<bool, End> {
        // One that can't be counted would take room that nobody knows of.
        let own = Size::of(&message).ok_or(End::Large)?;
        let mut waiting = lock(&self.waiting);
        waiting.held = waiting.held.saturating_add(own.held);
        waiting.messages.push_back((message, own));
        Ok(waiting.messages.len() == 1)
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

/// A server that doesn't know the key says so at once, also after a session was renewed.
fn not_open(no: No) -> End {
    match &no {
        No::SignIn(_) => End::Refused,
        No::Net(Fail::Error(why)) => match why.as_str() {
            "HTTP 401" => End::Refused,
            "HTTP 403" => End::Forbidden,
            _ => End::No(no),
        },
        _ => End::No(no),
    }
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
            let mut events = events.map_err(late)?.map_err(not_open)?;
            self.is_ready();
            loop {
                self.line.has_room().await;
                let event = events.next().await?;
                let came = Instant::now();
                self.event(event)?;
                events.effort.worked(came.elapsed());
            }
        }
        let live = timeout(OPENING, door.live(url)).await;
        let mut live = live.map_err(late)?.map_err(not_open)?;
        if let Some(opens) = door.opens.get(self.name) {
            if let Some(send) = &opens.sign_in {
                self.sign_in(&mut live, send).await?;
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
            let asked = self.says_this(live, &says["when"], &Value::Null);
            timeout(SIGNING_IN, asked).await.map_err(late)??;
        }
        let signed = async {
            live.say(send.to_string()).await?;
            self.says_this(live, &says["done"], &says["refused"]).await
        };
        match timeout(SIGNING_IN, signed).await {
            Ok(Ok(())) => Ok(()),
            Ok(Err(End::Refused)) => Err(End::Refused),
            // The key went out, so it isn't sent again as soon as after any other loss.
            _ => Err(End::Unsure),
        }
    }

    /// Waits until it says this.
    async fn says_this(&self, live: &mut Live, this: &Value, refused: &Value) -> Result<(), End> {
        let mut effort = Effort::default();
        loop {
            effort.rest().await;
            let began = Instant::now();
            let heard = live.hear().await?;
            effort.came(began.elapsed());
            let came = Instant::now();
            if let Heard::Text(text) = heard
                && let Ok(message) = Load::default().json(&text)
            {
                if refused.is_object() && holds(refused, &message) {
                    return Err(End::Refused);
                }
                if holds(this, &message) {
                    return Ok(());
                }
            }
            effort.worked(came.elapsed());
        }
    }

    async fn listen(&self, live: &mut Live) -> Result<Never, End> {
        let mut is_asked = false;
        let mut effort = Effort::default();
        loop {
            effort.rest().await;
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
            effort.came(began.elapsed());
            let came = Instant::now();
            match heard {
                Heard::Text(text) => {
                    let message = self.read(&text)?;
                    self.hand(message)?;
                }
                Heard::Binary => lock(&self.line.waiting).has_binary = true,
                Heard::Life => {}
            }
            effort.worked(came.elapsed());
        }
    }

    /// What a message says, or none when it isn't JSON and should be.
    fn read(&self, text: &str) -> Result<Option<Value>, End> {
        if let Some(what) = self.one.door.keys().found_in(text) {
            return Err(End::Key(what));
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
        let found = keys.found_in(&event.event);
        if let Some(what) = found.or_else(|| keys.found_in(&event.id)) {
            return Err(End::Key(what));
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
        if self.is_wanted(&message) && self.line.put(message)? {
            self.one.hurry.notify_one();
        }
        Ok(())
    }
}

#[test]
fn a_line_gives_what_came_in_order_and_no_more_than_a_call_may_get() {
    let line = Line::default();
    let none = Size::default();
    // Two are a call by their length, though they take little memory.
    let long = |n: usize| json!([n, "x".repeat(3_500_000)]);
    assert_eq!(line.put(long(0)), Ok(true));
    assert!((1..5).all(|n| line.put(long(n)) == Ok(false)));
    assert_eq!(line.take(none), [long(0), long(1)]);
    // What the script keeps takes some of the room.
    let kept = Size {
        text: 2_000_000,
        ..none
    };
    assert_eq!(line.take(kept), [long(2)]);
    assert_eq!(line.take(none), [long(3), long(4)]);
    // Short, and of many parts.
    let many = json!(vec![0; 120_000]);
    assert_eq!(line.put(many.clone()), Ok(true));
    assert_eq!(line.put(many.clone()), Ok(false));
    assert_eq!(line.take(none), std::slice::from_ref(&many));
    assert!(line.clear() && !line.clear());
    // One that is too large by itself is for the call to say.
    assert_eq!(line.put(json!("x".repeat(9_000_000))), Ok(true));
    assert_eq!(line.take(none).len(), 1);
    assert_eq!(lock(&line.waiting).held, 0);
}

/// As deep as a message may be, and then once more in what an event is given as.
#[test]
fn one_that_cannot_be_counted_is_not_taken_in() {
    let line = Line::default();
    let deep = |levels: usize| {
        let text = format!("{}1{}", "[".repeat(levels), "]".repeat(levels));
        let data = Load::default().json(&text).expect("it may be so deep");
        json!({ "event": "message", "id": "", "data": data })
    };
    assert_eq!(line.put(deep(63)), Ok(true));
    let held = lock(&line.waiting).held;
    for _ in 0..3 {
        assert_eq!(line.put(deep(64)), Err(End::Large));
    }
    let waiting = lock(&line.waiting);
    assert_eq!((waiting.messages.len(), waiting.held), (1, held));
}

#[tokio::test]
async fn a_full_line_waits_until_somebody_reads() {
    let line = Line::default();
    for n in 0..MOST {
        line.has_room().await;
        assert!(line.put(json!(n)).is_ok());
    }
    let is_full = timeout(Duration::from_millis(50), line.has_room()).await;
    assert!(is_full.is_err());
    assert_eq!(line.take(Size::default()).len(), MOST);
    line.has_room().await;
}
