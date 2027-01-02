//! One deck on one link: it is trusted, finds or makes its deck in the app, and follows it until the link is gone or the user wants it
//! otherwise. Each link has one deck, which is how the app has it.
use super::apps::Found;
use super::decks::{Deck, is_same};
use super::desk::Desk;
use super::fingers::Fingers;
use super::link::{Gone, Link};
use super::shown::{Doing, Shown, is_key};
use super::wire::{self, client_message::Payload as Us, server_message::Payload as Them};
use super::{Ask, Page, picture, port, seal};
use crate::connection::Secret;
use crate::words::{TITLE, clean};
use std::time::Duration;
use tokio::sync::mpsc::Receiver;
use tokio::time::{Instant, sleep_until, timeout_at};

/// How long the app may take to open a deck.
const PATIENCE: Duration = Duration::from_secs(if cfg!(test) { 1 } else { 10 });
/// How long the app may take to close the link after a deck was deleted.
const DELETING: Duration = Duration::from_secs(if cfg!(test) { 1 } else { 3 });
/// What comes in one go is told in one go.
const TOGETHER: Duration = Duration::from_millis(30);
/// A finger that nothing was heard of for this long counts no more.
const FINGER: Duration = Duration::from_secs(if cfg!(test) { 1 } else { 6 });
const SILENT: &str = "Stream Deck app not responding. Check that it's running.";
const LOST: &str = "The Stream Deck app closed the connection.";

/// How a link ended.
#[derive(Debug, PartialEq)]
pub enum End {
    /// The app isn't running.
    Absent,
    /// The user said no.
    Refused,
    /// Something else is wanted now, which needs another link or none.
    Other,
    /// Why, in a sentence, and whether the deck was open before.
    Failed(String, bool),
}

type Done = Result<(), End>;

/// What the app was asked to open, and hasn't yet.
struct Waits {
    number: u32,
    what: What,
    grid: (u32, u32),
    until: Instant,
}

enum What {
    /// A deck that is there, for the user, under this name.
    Own(String),
    /// A new one with this name.
    New(String),
    /// Only to delete it.
    Old(String),
}

/// The deck that is open.
struct Open {
    deck: Deck,
    app: String,
}

struct Session<'a> {
    desk: &'a Desk<'a>,
    id: &'a str,
    link: Link,
    key: Secret,
    fingers: &'a mut Fingers,
    /// The number of the last request. 0 is the question whether we are trusted.
    number: u32,
    asked: bool,
    trusted: bool,
    /// The decks in the app, once it has told them.
    list: Option<Vec<wire::VirtualDevice>>,
    waits: Option<Waits>,
    open: Option<Open>,
    /// Since when there is something new to tell.
    news: Option<Instant>,
}

/// Runs one link of this deck from its beginning to its end.
pub async fn run(
    desk: &Desk<'_>,
    id: &str,
    asks: &mut Receiver<Ask>,
    fingers: &mut Fingers,
) -> End {
    let kept = desk.want.borrow().key.clone();
    let Some((kept, key)) = kept.and_then(|kept| Some((kept.clone(), seal::key(&kept)?))) else {
        return End::Other;
    };
    let Some(port) = desk.port.or_else(port::port) else {
        return End::Absent;
    };
    let link = match Link::open(port, &key).await {
        Ok(link) => link,
        Err(Gone::Absent) => return End::Absent,
        Err(Gone::Lost) => return End::Failed(SILENT.into(), false),
    };
    let mut session = Session {
        trusted: !link.is_unknown,
        desk,
        id,
        link,
        key: kept,
        fingers,
        number: 0,
        asked: false,
        list: None,
        waits: None,
        open: None,
        news: None,
    };
    let end = session.go(asks).await;
    desk.pairing.gone(id);
    session.fingers.lost();
    session.link.close().await;
    end
}

/// At this time, or never.
async fn at(time: Option<Instant>) {
    match time {
        Some(time) => sleep_until(time).await,
        None => std::future::pending().await,
    }
}

impl Session<'_> {
    fn lost(&self) -> End {
        End::Failed(LOST.into(), self.open.is_some())
    }

    async fn say(&mut self, payload: Us) -> Done {
        let said = self.link.say(payload).await;
        said.map_err(|_| self.lost())
    }

    async fn go(&mut self, asks: &mut Receiver<Ask>) -> End {
        let mut want = self.desk.want.subscribe();
        let mut turn = self.desk.pairing.turn.subscribe();
        let mut done = self.begin().await;
        loop {
            if let Err(end) = done {
                return end;
            }
            let waits = self.waits.as_ref().map(|w| w.until);
            let news = self.news.map(|since| since + TOGETHER);
            let late = self.fingers.next();
            done = tokio::select! {
                _ = want.changed() => self.look().await,
                heard = self.link.hear() => match heard {
                    Ok(Some(message)) => self.hear(message).await,
                    Ok(None) => Ok(()),
                    Err(_) => Err(self.lost()),
                },
                _ = turn.changed(), if !self.trusted && !self.asked => self.ask_trust().await,
                Some(ask) = asks.recv() => self.ask(ask).await,
                () = at(late) => {
                    let late = self.fingers.late(Instant::now());
                    self.up(late).await
                }
                () = at(news) => {
                    self.news = None;
                    self.desk.tell(self.id);
                    Ok(())
                }
                () = at(waits) => Err(End::Failed(SILENT.into(), false)),
            };
        }
    }

    async fn begin(&mut self) -> Done {
        if self.trusted {
            self.desk.pairing.is_known();
            self.desk.answered(&self.key, true);
            return self.is_trusted().await;
        }
        if self.desk.pairing.is_unknown() {
            self.desk.answered(&self.key, false);
        }
        // The question first: until somebody asks, the state says that nobody does.
        let asked = self.ask_trust().await;
        self.desk.doing(self.id, Doing::Unknown);
        asked
    }

    async fn is_trusted(&mut self) -> Done {
        self.trusted = true;
        self.desk.doing(self.id, Doing::Opening);
        let more = wire::ClientCapabilities { is_user_pro: false };
        self.say(Us::ClientCapabilities(more)).await
    }

    /// Has the app ask the user, when it is this one's turn.
    async fn ask_trust(&mut self) -> Done {
        if self.desk.pairing.begin(self.id) {
            self.asked = true;
            let ask = wire::Authenticate { request_id: 0 };
            self.say(Us::Authenticate(ask)).await?;
        }
        self.desk.tell_state();
        Ok(())
    }

    /// The user wants something else, or the same once more.
    async fn look(&mut self) -> Done {
        if self.desk.want.borrow().key.as_ref() != Some(&self.key) {
            self.lift().await?;
            return Err(End::Other);
        }
        let deck = self.desk.deck(self.id);
        let Some(open) = &mut self.open else {
            // What is on its way is looked at when it comes.
            let is_idle = self.trusted && self.waits.is_none() && self.list.is_some();
            return if is_idle { self.next().await } else { Ok(()) };
        };
        match deck {
            Some(deck) if is_same(&deck.name, &open.deck.name) => {
                let is_other = deck.grid() != open.deck.grid();
                open.deck = deck;
                if is_other { self.grid().await } else { Ok(()) }
            }
            None if self.desk.apps.leaves(&open.app) => {
                let app = open.app.clone();
                self.delete(&app).await
            }
            // The next link looks first whether the app can have it under its new name. Nothing goes before that.
            _ => {
                self.lift().await?;
                Err(End::Other)
            }
        }
    }

    /// Has the app use the grid that is wanted. A deck that is opened again keeps the one it had. The keys that are down may be on it no
    /// more.
    async fn grid(&mut self) -> Done {
        let Some((columns, rows)) = self.open.as_ref().map(|o| o.deck.grid()) else {
            return Ok(());
        };
        self.lift().await?;
        let grid = wire::other_grid(columns, rows);
        self.say(Us::UpdateKeypadConfig(grid)).await
    }

    /// What there is to do in the app: first what has to go, then the deck itself.
    async fn next(&mut self) -> Done {
        let (desk, list) = (self.desk, self.list.clone().unwrap_or_default());
        desk.apps.settle(self.id, &list);
        let deck = desk.deck(self.id);
        let find = |deck: &Deck| desk.apps.find(&deck.name, &list);
        let found = deck.as_ref().map_or(Found::Nothing, find);
        if let (Some(Deck { name, .. }), Found::Other) = (&deck, &found) {
            let say =
                format!("Deck {name} already exists in the Stream Deck app. Choose another name.");
            return Err(End::Failed(say, false));
        }
        for old in desk.apps.old(self.id) {
            if list.iter().any(|d| d.id == old) {
                return self.open(old.clone(), What::Old(old), (1, 1)).await;
            }
            desk.apps.went(self.id, &old);
        }
        let Some(deck) = deck else {
            return Err(End::Other);
        };
        let Found::Own(app) = found else {
            return self.make(deck).await;
        };
        desk.apps.has(self.id, &deck.name, &app, false);
        let grid = deck.grid();
        self.open(app, What::Own(deck.name), grid).await
    }

    fn wait(&mut self, what: What, grid: (u32, u32)) -> u32 {
        self.number += 1;
        self.waits = Some(Waits {
            number: self.number,
            what,
            grid,
            until: Instant::now() + PATIENCE,
        });
        self.number
    }

    async fn open(&mut self, app: String, what: What, grid: (u32, u32)) -> Done {
        let open = wire::OpenVirtualDevice {
            request_id: self.wait(what, grid),
            device_id: app,
            keypad_config: Some(wire::keypad(grid.0, grid.1)),
        };
        self.say(Us::OpenVirtualDevice(open)).await
    }

    async fn make(&mut self, deck: Deck) -> Done {
        self.desk.apps.has(self.id, &deck.name, "", false);
        let make = wire::CreateVirtualDevice {
            request_id: self.wait(What::New(deck.name.clone()), deck.grid()),
            keypad_config: Some(wire::keypad(deck.columns, deck.rows)),
            name: deck.name,
            skip_uniqueness_of_name_validation: true,
        };
        self.say(Us::CreateVirtualDevice(make)).await
    }

    async fn hear(&mut self, message: Them) -> Done {
        let is_answer = |number: u32| self.waits.as_ref().is_some_and(|w| w.number == number);
        let is_trust = |number: u32| number == 0 && self.asked && !self.trusted;
        match message {
            Them::Ok(ok) if is_trust(ok.request_id) => {
                self.desk.pairing.answered(true);
                self.desk.answered(&self.key, true);
                self.is_trusted().await?;
            }
            Them::Error(no) if is_trust(no.request_id) => {
                self.desk.pairing.answered(false);
                self.desk.answered(&self.key, false);
                return Err(End::Refused);
            }
            Them::VirtualDeviceList(list) => {
                self.list = Some(list.devices);
                if self.open.is_none() && self.waits.is_none() {
                    self.next().await?;
                }
            }
            Them::VirtualDeviceOpened(opened) if is_answer(opened.request_id) => {
                let app = opened.device.map(|d| d.id).unwrap_or_default();
                self.opened(app).await?;
            }
            Them::Error(no) if is_answer(no.request_id) => self.not_opened(&no.reason).await?,
            Them::Context(context) => self.show(|shown| shown.context(context)),
            Them::ContextUpdate(update) => self.show(|shown| shown.update(update)),
            Them::Icon(icon) => self.picture(&icon),
            _ => {}
        }
        Ok(())
    }

    async fn opened(&mut self, app: String) -> Done {
        let Some(waits) = self.waits.take() else {
            return Ok(());
        };
        let (name, is_new) = match waits.what {
            What::Old(app) if self.desk.apps.leaves(&app) => return self.delete(&app).await,
            // It is wanted again.
            What::Old(_) => return Err(End::Other),
            What::Own(name) => (name, false),
            What::New(name) => (name, true),
        };
        let deck = self.desk.deck(self.id);
        let deck = deck.filter(|d| is_same(&d.name, &name));
        if is_new {
            // Renamed or forgotten while it was made. One that is only missing from what is wanted stays.
            let leaves = deck.is_none() && self.desk.apps.leaves_unmade(self.id);
            self.desk.apps.has(self.id, &name, &app, leaves);
            if leaves {
                return self.delete(&app).await;
            }
        }
        let Some(deck) = deck else {
            return Err(End::Other);
        };
        let is_other = !is_new || deck.grid() != waits.grid;
        self.open = Some(Open { deck, app });
        // These were down when the last link was lost.
        self.lift().await?;
        if is_other {
            self.grid().await?;
        }
        self.desk.doing(self.id, Doing::Ready);
        Ok(())
    }

    async fn not_opened(&mut self, why: &str) -> Done {
        match self.waits.take().map(|w| w.what) {
            // It is gone from the app.
            Some(What::Old(app)) => {
                self.desk.apps.went(self.id, &app);
                self.next().await
            }
            Some(What::Own(name)) => match self.desk.deck(self.id) {
                Some(deck) if is_same(&deck.name, &name) => self.make(deck).await,
                _ => Err(End::Other),
            },
            _ => {
                self.desk.apps.went(self.id, "");
                let why = clean(why, TITLE).unwrap_or_default();
                let say = format!("Stream Deck rejected this deck. {why}");
                Err(End::Failed(say.trim_end().into(), false))
            }
        }
    }

    /// Deletes the deck that is open, and waits for the app to close the link: that is how it says that it is done. When we close first,
    /// or say more, the deck stays.
    async fn delete(&mut self, app: &str) -> Done {
        self.lift().await?;
        self.open = None;
        let delete = wire::DeleteVirtualDevice {};
        self.say(Us::DeleteVirtualDevice(delete)).await?;
        let until = Instant::now() + DELETING;
        let closed = async { while self.link.hear().await.is_ok() {} };
        if timeout_at(until, closed).await.is_ok() {
            self.desk.apps.went(self.id, app);
        }
        Err(End::Other)
    }

    fn show(&mut self, change: impl FnOnce(&mut Shown)) {
        self.desk.change(self.id, change);
        self.news.get_or_insert_with(Instant::now);
    }

    fn picture(&mut self, icon: &wire::Icon) {
        if !is_key(icon.index) {
            return;
        }
        // As a field of a row of the keys: whoever may see those may see it.
        let name = format!("deck.{}.keys.{}.picture", self.id, icon.index);
        let file = icon.image.as_ref().and_then(picture::file);
        let address = file.and_then(|file| self.desk.ctx.picture(&name, file));
        self.show(|shown| match address {
            Some(address) => _ = shown.pictures.insert(icon.index, address),
            None => _ = shown.pictures.remove(&icon.index),
        });
    }

    /// Something a person does. While the deck isn't open it is not done, also not later.
    async fn ask(&mut self, ask: Ask) -> Done {
        let Some(open) = &self.open else {
            return Ok(());
        };
        let until = Instant::now() + FINGER;
        let is_there = |key: u32| key < open.deck.keys();
        match ask {
            Ask::Press(key) if is_there(key) && !self.fingers.is_down(key) => {
                self.press(key, true).await?;
                self.press(key, false).await
            }
            // It is noted first: a link that breaks right here owes the app the way up.
            Ask::Down(key, by) if is_there(key) => match self.fingers.down(key, &by, until) {
                true => self.press(key, true).await,
                false => Ok(()),
            },
            Ask::Press(_) | Ask::Down(..) => Ok(()),
            Ask::Still(key, by) => {
                self.fingers.still(key, &by, until);
                Ok(())
            }
            Ask::Up(key, by) => {
                let up = self.fingers.up(key, &by).then_some(key);
                self.up(up).await
            }
            Ask::Gone(by) => {
                let up = self.fingers.gone(&by);
                self.up(up).await
            }
            Ask::Lift(_sleep) => self.lift().await,
            Ask::Page(Page::Next) => self.say(Us::NextPage(wire::NextPage {})).await,
            Ask::Page(Page::Previous) => self.say(Us::PreviousPage(wire::PreviousPage {})).await,
            Ask::Page(Page::Number(index)) => {
                self.say(Us::PageByIndex(wire::PageByIndex { index })).await
            }
        }
    }

    async fn press(&mut self, index: u32, pressed: bool) -> Done {
        self.say(Us::KeyPress(wire::KeyPress { index, pressed }))
            .await
    }

    async fn up(&mut self, keys: impl IntoIterator<Item = u32>) -> Done {
        for key in keys {
            self.press(key, false).await?;
        }
        Ok(())
    }

    /// Every key goes up.
    async fn lift(&mut self) -> Done {
        if self.open.is_none() {
            return Ok(());
        }
        let keys = self.fingers.lift();
        self.up(keys).await
    }
}
