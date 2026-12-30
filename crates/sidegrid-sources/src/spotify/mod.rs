//! What plays in the user's Spotify, wherever it plays, and the buttons for it. Read over its Web API with an app of the user's own.
//!
//! One read is for everybody, and there is none while nothing shows it. While Spotify wants a break, the four plain buttons go through
//! Windows, if Spotify plays on this PC. Everything is kept in memory only, and goes with the connection.
use crate::accounts::spotify::{CLIENT, DAY, LASTS, PLAYLISTS as ALLOWED, SAID};
use crate::accounts::{Not, while_same};
use crate::connection::Connection;
use crate::host::{Context, Run, Source};
use crate::media::Act;
use crate::media::beside::{Beside, Did};
use crate::reading::{Asked, Command, Reading, State, Stop, Went, finite};
use crate::ticker::every;
use serde_json::{Value, json};
use std::collections::HashSet;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use tokio::time::{Instant, sleep_until};

mod api;
mod lists;
mod now;
mod open;
mod search;

use api::{Api, Break, How, NOWHERE, PLAYLISTS, PRESS, cover};
use lists::{Held, LISTS, Of, PAGE, Page, SONGS, Shelf};
use now::{Now, Repeat, devices, is_device, queue};

/// How often it is read while it plays, and while it doesn't.
const PLAYS: Duration = Duration::from_secs(10);
const RESTS: Duration = Duration::from_secs(30);
/// Spotify knows of a press a little later.
const AFTER: Duration = Duration::from_secs(1);
/// The longest wait after answers that were none. It doubles up to there.
const LONGEST: Duration = Duration::from_secs(300);
/// What was read is forgotten when nothing shows it for so long, or when it can't be read any more.
const FORGET: Duration = Duration::from_secs(60);
/// What comes next is read for so long after somebody looked at it.
const LOOKED: Duration = Duration::from_secs(150);
/// How long the card says what a press did.
const TOLD: Duration = Duration::from_secs(4);
/// An episode is moved in by so many seconds.
const SKIP: f64 = 15.0;

/// How often it is looked which pages are open: whoever opens one waits for it.
const LOOKS: Duration = Duration::from_millis(300);
/// A page that stays open is read again after this. And one that says what is missing, when that costs no call.
const STAYS: Duration = Duration::from_secs(300);
const LACKS: Duration = Duration::from_secs(2);
/// So many of Liked Songs are started at once.
const STARTS: usize = 50;

const ADD: &str = "Add Spotify in Data sources first.";
const NOT_ALLOWED: &str = "To see your playlists, sign in to Spotify again under Data sources. This sign-in is from before Sidegrid had them, and the rest works without.";
const CHANGED: &str = "This list has changed. Go back and open it again.";
const SIGN_IN: &str = "Sign in to Spotify under Data sources first.";

pub struct Spotify {
    beside: Arc<Beside>,
    rest: Break,
    /// The pages that something was told of.
    told: Mutex<HashSet<Page>>,
}

impl Spotify {
    pub fn new(beside: Arc<Beside>) -> Self {
        Self {
            beside,
            rest: Break::default(),
            told: Mutex::default(),
        }
    }

    fn told(&self) -> std::sync::MutexGuard<'_, HashSet<Page>> {
        self.told.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Nothing is known, and nothing that was read is kept.
    fn nothing(&self, ctx: &Context) {
        nothing(ctx);
        self.no_pages(ctx);
    }

    fn no_pages(&self, ctx: &Context) {
        let pages = std::mem::take(&mut *self.told());
        ctx.publish(pages.iter().flat_map(Page::empty).collect());
    }
}

impl Source for Spotify {
    fn id(&self) -> &'static str {
        "spotify"
    }
    fn declares(&self) -> &'static [&'static str] {
        &["spotify"]
    }
    fn answers(&self) -> bool {
        true
    }
    fn run<'a>(&'a self, ctx: &'a Context) -> Run<'a> {
        Box::pin(async move {
            ctx.state(State::Ok { note: None });
            while !ctx.stopping() {
                let saved = ctx.connections().into_iter().next();
                self.nothing(ctx);
                let work = async {
                    match &saved {
                        Some(saved) => Card::of(self, ctx, saved).go().await,
                        None => refuse(ctx).await,
                    }
                };
                while_same(ctx, &["spotify"], std::slice::from_ref(&saved), work).await;
            }
            self.nothing(ctx);
            Ok::<(), Stop>(())
        })
    }
}

/// All but the pages.
fn nothing(ctx: &Context) {
    let mut all = Now::readings(None);
    all.retain(|one| one.name != "spotify.on");
    let more = [
        "on",
        "cover",
        "position",
        "liked",
        "queue",
        "devices",
        "says",
        "told",
        "no-queue",
        "no-devices",
    ];
    all.extend(more.map(|name| Reading::empty(format!("spotify.{name}"))));
    ctx.publish(all);
    ctx.leave_pictures("spotify", &Default::default());
}

async fn refuse(ctx: &Context) {
    let mut beat = every(Duration::from_secs(5));
    loop {
        tokio::select! {
            Some(asked) = ctx.asked() => asked.answer(Err(ADD.into())),
            _ = beat.tick() => ctx.fresh(),
        }
    }
}

/// Why something isn't there, for whoever looks at it.
fn say(why: Not) -> String {
    match why {
        Not::SignedOut => SIGN_IN.into(),
        Not::Gone | Not::Quota => NOWHERE.into(),
        Not::Waiting | Not::Token => "Spotify can't be reached. Try again.".into(),
        Not::Said(say) => say,
    }
}

/// Whether Liked Songs has to be changed for this press. The button that was touched is of `song`, and another one can play by now, or
/// somebody was quicker.
fn changes(
    now: &str,
    liked: Option<bool>,
    song: Option<&str>,
    on: Option<bool>,
) -> Result<Option<bool>, String> {
    if song.is_some_and(|song| song != now) {
        return Err("Another one plays by now. Nothing was changed.".into());
    }
    let liked = liked.ok_or("Spotify didn't say yet whether you like this. Try again.")?;
    Ok(Some(on.unwrap_or(!liked)).filter(|on| *on != liked))
}

/// What is said at the connection of a sign-in that ends soon.
fn ends(since: Option<i64>, now: i64) -> Option<String> {
    let end = since?.saturating_add(LASTS);
    if end - now > SAID {
        return None;
    }
    let days = (end - now).max(0) / DAY;
    let when = match days {
        0 => "today".to_string(),
        1 => "tomorrow".to_string(),
        days => format!("in {days} days"),
    };
    Some(format!(
        "Spotify ends this sign-in {when}, six months after it began. Sign in again to go on."
    ))
}

fn after(fails: u32) -> Duration {
    PLAYS.saturating_mul(1 << fails.min(6)).min(LONGEST)
}

/// What is read by itself, and when it may be again after it didn't come.
#[derive(Default)]
struct Tries {
    fails: u32,
    next: Option<Instant>,
}

impl Tries {
    fn may(&self) -> bool {
        self.next.is_none_or(|next| next <= Instant::now())
    }

    /// Longer each time, also when another one plays by then.
    fn went(&mut self, is_there: bool) {
        self.fails = if is_there {
            0
        } else {
            self.fails.saturating_add(1)
        };
        self.next = (!is_there).then(|| Instant::now() + after(self.fails));
    }
}

/// One thing that is read. One at a time, and a press cuts in: it is read again then.
#[derive(Debug, Clone, PartialEq)]
enum What {
    Player,
    /// Whether this one is in Liked Songs.
    Liked(String),
    Queue,
    Devices,
    /// One of playlists or songs, and where it is asked for.
    Page(Page, String),
}

type Said = Result<Option<Value>, Not>;
type Reads<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

async fn read(api: Api<'_>, what: What) -> (What, Said) {
    let offset = match &what {
        What::Page(page, _) => page.offset(),
        _ => 0,
    };
    let (limit, offset) = (PAGE.to_string(), offset.to_string());
    let (path, with) = match &what {
        What::Player => ("player", vec![("additional_types", "track,episode")]),
        What::Liked(uri) => ("library/contains", vec![("uris", uri.as_str())]),
        What::Queue => ("player/queue", vec![]),
        What::Devices => ("player/devices", vec![]),
        What::Page(_, path) => {
            let mut with = vec![("limit", &*limit), ("offset", &*offset)];
            if path.starts_with(PLAYLISTS) {
                with.push(("additional_types", "track,episode"));
            }
            (path.as_str(), with)
        }
    };
    let said = api.call(How::Get, path, &with).await;
    (what, said)
}

/// What comes of it. Without one it never does.
async fn of<T>(reads: &mut Option<Reads<'_, T>>) -> T {
    match reads {
        Some(reads) => reads.await,
        None => std::future::pending().await,
    }
}

/// Until the next read of what plays: at its end, or as usual. Spotify can go on saying that one plays which is over, so that is once for each:
/// `ended` is the one it was for.
fn until_next(now: Option<&Now>, position: Option<f64>, ended: &mut Option<String>) -> Duration {
    let Some(now) = now.filter(|now| now.playing) else {
        return RESTS;
    };
    let left = now.length.zip(position);
    let left = left.map(|(length, position)| (length - position).max(0.0));
    let wait = left.map_or(PLAYS, |left| Duration::from_secs_f64(left) + AFTER);
    let key = format!("{:?}", now.key());
    if wait >= PLAYS || ended.as_ref() == Some(&key) {
        return PLAYS;
    }
    *ended = Some(key);
    wait
}

/// One connection, for as long as it is this one.
struct Card<'a> {
    source: &'a Spotify,
    ctx: &'a Context,
    api: Api<'a>,
    now: Option<Now>,
    /// The position that was read, and when.
    anchor: Option<(Instant, f64)>,
    /// When it was read last, in a way that worked.
    read: Option<Instant>,
    fails: u32,
    next: Instant,
    /// Until when the card says what a press did.
    told: Option<Instant>,
    /// The cover that belongs to it, by its address, and whether it is there.
    cover: Option<String>,
    has_cover: bool,
    liked: Option<bool>,
    /// What plays whose end was waited for.
    ended: Option<String>,
    /// When somebody looked at what comes next.
    looked: Option<Instant>,
    has_queue: bool,
    has_devices: bool,
    likes: Tries,
    queues: Tries,
    lists: Tries,
    covers: Tries,
    shelf: Shelf,
    /// What was searched for lately.
    lately: search::Lately,
}

impl<'a> Card<'a> {
    fn of(source: &'a Spotify, ctx: &'a Context, saved: &'a Connection) -> Self {
        let api = Api {
            context: ctx,
            id: &saved.id,
            client: saved.text(CLIENT).unwrap_or_default(),
            rest: &source.rest,
            press: None,
        };
        Self {
            source,
            ctx,
            api,
            now: None,
            anchor: None,
            read: None,
            fails: 0,
            next: Instant::now(),
            told: None,
            cover: None,
            has_cover: false,
            liked: None,
            ended: None,
            looked: None,
            has_queue: false,
            has_devices: false,
            likes: Tries::default(),
            queues: Tries::default(),
            lists: Tries::default(),
            covers: Tries::default(),
            shelf: Shelf::default(),
            lately: search::Lately::default(),
        }
    }

    async fn go(mut self) {
        let ctx = self.ctx;
        let mut beside = self.source.beside.seen();
        let mut changes = ctx.changes();
        let mut beat = every(Duration::from_secs(1));
        let mut looks = every(LOOKS);
        let mut seen = Instant::now();
        // Once at the start, also when nothing shows it: whoever has just signed in wants to see that it works.
        let mut is_first = true;
        let mut reading: Option<Reads<'a, (What, Said)>> = None;
        // Beside all else: it is somebody else's server, and nobody waits for it.
        let mut covering: Option<Reads<'a, (String, Option<Vec<u8>>)>> = None;
        loop {
            let is_shown = ctx.wanted("spotify.*");
            if is_shown {
                seen = Instant::now();
            }
            let is_due = is_first || is_shown;
            if is_due && reading.is_none() {
                let what = self.due();
                reading = what.map(|what| Box::pin(read(self.api, what)) as Reads<'a, _>);
            }
            if covering.is_none()
                && let Some(address) = self.lacks_cover()
            {
                covering = Some(Box::pin(async move {
                    let bytes = cover(&address).await;
                    (address, bytes)
                }));
            }
            tokio::select! {
                biased;
                Some(asked) = ctx.asked() => {
                    reading = None;
                    self.press(asked).await;
                }
                (what, said) = of(&mut reading) => {
                    reading = None;
                    is_first &= what != What::Player;
                    self.came(&what, said);
                }
                (address, bytes) = of(&mut covering) => {
                    covering = None;
                    self.show_cover(&address, bytes);
                }
                Ok(()) = beside.changed() => {
                    self.next = self.next.min(Instant::now() + Duration::from_millis(300));
                }
                // Somebody can have signed in again.
                Ok(()) = changes.changed(), if self.fails > 0 => {
                    is_first = true;
                    self.next = Instant::now();
                }
                () = sleep_until(self.next), if is_due && reading.is_none() => {}
                _ = beat.tick() => {
                    ctx.fresh();
                    self.lately.let_go();
                    if seen.elapsed() > FORGET && (self.read.is_some() || !self.shelf.is_empty()) {
                        self.forget();
                        self.next = Instant::now();
                    }
                    self.beat();
                }
                // Somebody can have opened a page.
                _ = looks.tick(), if is_shown && reading.is_none() => {}
            }
        }
    }

    /// Nothing that was read stays.
    fn forget(&mut self) {
        self.forget_playing();
        self.shelf = Shelf::default();
        self.source.no_pages(self.ctx);
    }

    /// Nothing is known of what plays. The pages stay: they are read by themselves, and as old as they are.
    fn forget_playing(&mut self) {
        (self.now, self.anchor, self.read) = (None, None, None);
        (self.cover, self.liked, self.has_cover) = (None, None, false);
        (self.has_queue, self.has_devices) = (false, false);
        nothing(self.ctx);
    }

    fn position(&self) -> Option<f64> {
        let (at, position) = self.anchor?;
        let now = self.now.as_ref()?;
        let gone = if now.playing {
            at.elapsed().as_secs_f64()
        } else {
            0.0
        };
        let position = position + gone;
        Some(now.length.map_or(position, |top| position.min(top)))
    }

    fn beat(&mut self) {
        if self.told.is_some_and(|until| until <= Instant::now()) {
            self.told = None;
            self.ctx.publish(vec![Reading::empty("spotify.told")]);
        }
        if self.now.as_ref().is_some_and(|now| now.playing) {
            self.show_position();
        }
        // What plays is another one by now, and nobody could say which.
        let length = self.now.as_ref().and_then(|now| now.length);
        let is_over = length.is_some() && self.position() >= length;
        let is_old = is_over || self.read.is_some_and(|at| at.elapsed() > FORGET);
        if self.fails > 0 && is_old && self.read.is_some() {
            self.forget_playing();
            self.show_trouble(None);
        }
    }

    fn show_position(&self) {
        let position = self.position().map_or(Value::Null, |s| finite(s.floor()));
        self.ctx
            .publish(vec![Reading::new("spotify.position", position)]);
    }

    fn tell(&mut self, what: &str) {
        self.told = Some(Instant::now() + TOLD);
        self.ctx.publish(vec![Reading::new("spotify.told", what)]);
    }

    /// Why there is nothing new. None: as it was said last, once everything else is gone.
    fn show_trouble(&self, say: Option<&str>) {
        let own = self.api.rest.left(self.api.client).map(api::said);
        if let Some(say) = say.map(str::to_string).or(own) {
            self.ctx.publish(vec![Reading::new("spotify.says", say)]);
        }
    }

    /// What is to be read now: what plays, and else what goes with it.
    fn due(&mut self) -> Option<What> {
        if self.next <= Instant::now() {
            return Some(What::Player);
        }
        if let Some((page, path)) = self.page() {
            return Some(What::Page(page, path));
        }
        if self.api.rest.left(self.api.client).is_some() {
            return None;
        }
        let is_read = self.fails == 0;
        let uri = self.now.as_ref().and_then(|now| now.uri.clone());
        if let Some(uri) = uri.filter(|_| is_read && self.liked.is_none() && self.likes.may()) {
            return Some(What::Liked(uri));
        }
        let is_looked = self.looked.is_some_and(|at| at.elapsed() < LOOKED);
        if !self.has_queue && is_looked && self.queues.may() {
            return Some(What::Queue);
        }
        // Without anything that plays, where it could is what somebody wants to know.
        let wants = is_looked || (is_read && self.now.is_none());
        (!self.has_devices && wants && self.lists.may()).then_some(What::Devices)
    }

    fn came(&mut self, what: &What, said: Said) {
        match (what, said) {
            (What::Player, Ok(answer)) => {
                self.fails = 0;
                self.read = Some(Instant::now());
                let note = ends(self.ctx.signed_in(self.api.id), now_ms());
                self.ctx.connection(self.api.id, State::Ok { note });
                self.ctx.publish(vec![Reading::empty("spotify.says")]);
                self.show(Now::read(answer.as_ref()));
                let wait = until_next(self.now.as_ref(), self.position(), &mut self.ended);
                self.next = Instant::now() + wait;
            }
            (What::Player, Err(why)) => self.failed(why),
            (What::Liked(uri), said) => {
                let liked = said.ok().flatten().and_then(|said| said[0].as_bool());
                self.likes.went(liked.is_some());
                if self.now.as_ref().and_then(|now| now.uri.as_ref()) == Some(uri) {
                    self.liked = liked;
                    let liked = liked.map_or(Value::Null, Value::from);
                    self.ctx.publish(vec![Reading::new("spotify.liked", liked)]);
                }
            }
            (What::Page(page, _), said) => self.show_page(page, said),
            (What::Queue, said) => {
                self.queues.went(said.is_ok());
                let said = match said {
                    Ok(said) => said,
                    Err(why) => return self.lacks("no-queue", &say(why)),
                };
                self.has_queue = true;
                let goes_round = |now: &Now| now.shuffle || now.repeat != Repeat::Off;
                let goes_round = self.now.as_ref().is_some_and(goes_round);
                let list = said.map_or(json!([]), |said| queue(&said, goes_round));
                self.show_list("queue", list, "Nothing comes next.");
            }
            (What::Devices, said) => {
                self.lists.went(said.is_ok());
                let said = match said {
                    Ok(said) => said,
                    Err(why) => return self.lacks("no-devices", &say(why)),
                };
                self.has_devices = true;
                let list = said.map_or(json!([]), |said| devices(&said));
                self.show_list("devices", list, "Spotify isn't open on any device.");
            }
        }
    }

    /// Only a list that came can have nothing in it.
    fn show_list(&self, name: &str, list: Value, nothing: &str) {
        let is_empty = list.as_array().is_none_or(Vec::is_empty);
        let why = is_empty.then_some(nothing).map_or(Value::Null, Value::from);
        self.ctx.publish(vec![
            Reading::new(format!("spotify.{name}"), list),
            Reading::new(format!("spotify.no-{name}"), why),
        ]);
    }

    /// Why a list isn't there: without it, that would look like an empty one.
    fn lacks(&self, name: &str, say: &str) {
        self.ctx
            .publish(vec![Reading::new(format!("spotify.{name}"), say)]);
    }

    fn failed(&mut self, why: Not) {
        self.fails = self.fails.saturating_add(1);
        let wait = after(self.fails);
        let left = self.api.rest.left(self.api.client);
        self.next = Instant::now() + left.unwrap_or(wait);
        let say = match why {
            // The server says it at the connection. Signing in again wakes this up.
            Not::SignedOut => {
                self.forget();
                self.lately = search::Lately::default();
                return self.show_trouble(Some(SIGN_IN));
            }
            Not::Waiting | Not::Token => return,
            Not::Quota | Not::Gone => NOWHERE.to_string(),
            Not::Said(say) => say,
        };
        self.show_trouble(Some(&say));
        let code = "spotify".into();
        self.ctx
            .connection(self.api.id, State::Stopped { code, say });
    }

    fn show(&mut self, new: Option<Now>) {
        let was = self.now.take();
        let is_other = was.as_ref().map(Now::key) != new.as_ref().map(Now::key);
        let position = new.as_ref().and_then(|now| now.position);
        self.anchor = position.map(|position| (Instant::now(), position));
        self.now = new;
        self.ctx.publish(Now::readings(self.now.as_ref()));
        self.show_position();
        if is_other {
            self.liked = None;
            (self.has_queue, self.has_devices) = (false, self.now.is_some() && self.has_devices);
            self.ctx.publish(vec![
                Reading::empty("spotify.liked"),
                Reading::empty("spotify.queue"),
                Reading::empty("spotify.no-queue"),
            ]);
        }
        let cover = self.now.as_ref().and_then(|now| now.cover.clone());
        if cover != self.cover {
            // Another one's isn't left there.
            (self.cover, self.has_cover, self.covers) = (cover, false, Tries::default());
            self.ctx.publish(vec![Reading::empty("spotify.cover")]);
        }
    }

    fn lacks_cover(&self) -> Option<String> {
        let address = self.cover.as_ref()?;
        (!self.has_cover && self.covers.may()).then(|| address.clone())
    }

    /// The cover just as it came.
    fn show_cover(&mut self, address: &str, bytes: Option<Vec<u8>>) {
        if self.cover.as_deref() != Some(address) {
            return;
        }
        let own = bytes.and_then(|bytes| self.ctx.picture("spotify.cover", bytes));
        self.has_cover = own.is_some();
        self.covers.went(own.is_some());
        let own = own.map_or(Value::Null, Value::from);
        self.ctx.publish(vec![Reading::new("spotify.cover", own)]);
    }

    async fn press(&mut self, asked: Asked) {
        // Whoever pressed heard that it wasn't done, so it isn't any more.
        if asked.is_gone() {
            return;
        }
        let went = self.does(&asked).await;
        asked.answer(went);
    }

    async fn does(&mut self, asked: &Asked) -> Went {
        let command = &asked.command;
        let name = command.name.strip_prefix("spotify.").unwrap_or_default();
        if name == "open" {
            let now = self.now.as_ref().and_then(|now| now.uri.clone());
            let from = command.with["from"].as_str();
            open::open(from.map_or(now, |from| self.shelf.address(from)).as_deref());
            return Ok(());
        }
        if self.api.rest.left(self.api.client).is_some() {
            let playing = self.now.as_ref().map(|now| now.playing);
            if let Some((act, playing)) = through_windows(name, command.on(), playing) {
                return self.beside(act, playing, asked.at + PRESS).await;
            }
        }
        let api = Api {
            press: Some(asked),
            ..self.api
        };
        let text = |key: &str| command.with[key].as_str().unwrap_or_default();
        if name == search::FIND {
            asked.find(self.find(api, text("words")).await.map_err(say)?);
            return Ok(());
        }
        let done = self.ask(api, name, command).await;
        if !matches!(name, "look" | "like") {
            self.next = Instant::now() + AFTER;
        }
        done.map_err(|why| {
            let say = say(why);
            // A press can be the first to hear of a break.
            if let Some(left) = self.api.rest.left(self.api.client) {
                self.fails = self.fails.max(1);
                self.next = Instant::now() + left;
                self.show_trouble(Some(&say));
            }
            say
        })
    }

    /// Has it done by Spotify on this PC, while its website isn't asked.
    async fn beside(&mut self, act: Act, playing: Option<bool>, by: Instant) -> Went {
        let is_play = matches!(act, Act::Play);
        let is_other = matches!(act, Act::Next | Act::Back);
        match self.source.beside.ask(act, playing, by).await {
            Did::Not => return Err(self.at_rest()),
            Did::Refused => return Err("Spotify didn't do this.".into()),
            Did::Unknown => return Err("Windows didn't say whether this was done.".into()),
            Did::Done => {}
        }
        if is_other {
            self.forget_playing();
            self.show_trouble(None);
        } else {
            self.is_now(|now| now.playing = is_play);
        }
        Ok(())
    }

    fn at_rest(&self) -> String {
        let left = self.api.rest.left(self.api.client).unwrap_or_default();
        format!(
            "{} Until then the buttons work only for Spotify on this PC.",
            api::said(left)
        )
    }

    async fn ask(&mut self, api: Api<'_>, name: &str, command: &Command) -> Result<(), Not> {
        let put = How::Do("PUT", None);
        let post = How::Do("POST", None);
        let playing = self.now.as_ref().is_some_and(|now| now.playing);
        match name {
            "play" => {
                let on = command.on().unwrap_or(!playing);
                let path = if on { "player/play" } else { "player/pause" };
                api.call(put, path, &[]).await?;
                self.is_now(|now| now.playing = on);
            }
            "next" => _ = api.call(post, "player/next", &[]).await?,
            "back" => _ = api.call(post, "player/previous", &[]).await?,
            "skip" => {
                let nowhere = || Not::Said("Nothing is playing.".into());
                let position = self.position().ok_or_else(nowhere)?;
                let by = if command.with["ahead"] == true {
                    SKIP
                } else {
                    -SKIP
                };
                let to = (position + by).max(0.0);
                let ms = format!("{:.0}", to * 1000.0);
                let with = [("position_ms", ms.as_str())];
                api.call(put, "player/seek", &with).await?;
                self.anchor = Some((Instant::now(), to));
                self.show_position();
            }
            "shuffle" => {
                let was = self.now.as_ref().is_some_and(|now| now.shuffle);
                let on = command.on().unwrap_or(!was);
                let with = [("state", if on { "true" } else { "false" })];
                api.call(put, "player/shuffle", &with).await?;
                self.has_queue = false;
                self.is_now(|now| now.shuffle = on);
            }
            "repeat" => {
                let now = self.now.as_ref();
                let new = now
                    .map(|now| now.repeat.next(&now.refused))
                    .unwrap_or_default();
                let with = [("state", new.sent())];
                api.call(put, "player/repeat", &with).await?;
                self.has_queue = false;
                self.is_now(|now| now.repeat = new);
            }
            "like" => self.like(api, command).await?,
            "start" => self.start(api, command).await?,
            search::PLAY => {
                let uri = command.with["uri"].as_str().unwrap_or_default();
                let body = search::played(uri);
                let body = body.ok_or_else(|| Not::Said("This can't be played here.".into()))?;
                let how = How::Do("PUT", Some(&body));
                api.call(how, "player/play", &[]).await?;
                self.has_queue = false;
            }
            "move" => {
                let to = command.with["device"].as_str().unwrap_or_default();
                if !is_device(to) {
                    return Err(Not::Said("This device isn't there.".into()));
                }
                let body = json!({ "device_ids": [to] });
                let to = How::Do("PUT", Some(&body));
                api.call(to, "player", &[]).await?;
                self.has_devices = false;
            }
            "look" => {
                if let Some(left) = self.api.rest.left(self.api.client) {
                    let say = api::said(left);
                    let lists = [
                        ("no-queue", self.has_queue),
                        ("no-devices", self.has_devices),
                    ];
                    for (name, _) in lists.iter().filter(|(_, is_there)| !is_there) {
                        self.lacks(name, &say);
                    }
                    return Err(Not::Said(say));
                }
                // It is read right after this.
                self.looked = Some(Instant::now());
                (self.has_queue, self.has_devices) = (false, false);
                (self.queues, self.lists) = (Tries::default(), Tries::default());
                let old = ["no-queue", "no-devices"];
                let old = old.map(|name| Reading::empty(format!("spotify.{name}")));
                self.ctx.publish(old.into());
            }
            _ => return Err(Not::Said("Spotify can't do this.".into())),
        }
        Ok(())
    }

    /// The page that is to be read now, and where. It lets go of those that nobody looks at any more.
    fn page(&mut self) -> Option<(Page, String)> {
        let now = Instant::now();
        let asked = lists::asked(&self.ctx.named(LISTS), &self.ctx.named(SONGS));
        for page in &asked {
            if let Some(held) = self.shelf.pages.get_mut(page) {
                held.seen = now;
            }
        }
        let is_old = |held: &Held| held.seen.elapsed() > FORGET;
        let old = self.shelf.pages.extract_if(|_, held| is_old(held));
        for (page, _) in old.collect::<Vec<_>>() {
            self.source.told().remove(&page);
            self.ctx.publish(page.empty());
        }
        for page in asked {
            let held = self.shelf.pages.get(&page);
            if held.is_some_and(|held| held.next > now) {
                continue;
            }
            self.source.told().insert(page.clone());
            match self.place_of(&page) {
                Ok(path) => return Some((page, path)),
                Err(say) => self.page_lacks(&page, say, LACKS),
            }
        }
        None
    }

    /// Where a page is asked for, or why it isn't.
    fn place_of(&self, page: &Page) -> Result<String, &'static str> {
        match &page.of {
            Of::Lists => {
                let rights = self.ctx.rights(self.api.id).unwrap_or_default();
                let may = rights.split(' ').any(|right| right == ALLOWED);
                // Without it there could be only some of them, and nobody would know.
                if self.ctx.signed_in(self.api.id).is_some() && !may {
                    return Err(NOT_ALLOWED);
                }
                Ok("playlists".into())
            }
            Of::Liked => {
                self.ctx.publish(vec![page.title("Liked Songs")]);
                Ok("tracks".into())
            }
            of => {
                let known = self.shelf.known(of).ok_or(CHANGED)?;
                // What it is called is known also when Spotify doesn't show what is in it.
                self.ctx.publish(vec![page.title(&known.title)]);
                Ok(format!("{PLAYLISTS}{}/items", known.id))
            }
        }
    }

    /// Why there is nothing new on it. What was there stays.
    fn page_lacks(&mut self, page: &Page, say: &str, wait: Duration) {
        self.ctx.publish(vec![page.says(say)]);
        self.hold(page, wait, None);
    }

    fn hold(&mut self, page: &Page, wait: Duration, songs: Option<Vec<(usize, String)>>) {
        let now = Instant::now();
        let old = self.shelf.pages.remove(page).map(|held| held.songs);
        let held = Held {
            next: now + wait,
            seen: now,
            songs: songs.or(old).unwrap_or_default(),
        };
        self.shelf.pages.insert(page.clone(), held);
    }

    fn show_page(&mut self, page: &Page, said: Said) {
        let said = match said {
            Ok(said) => said.unwrap_or_default(),
            Err(why) => {
                let left = self.api.rest.left(self.api.client);
                return self.page_lacks(page, &say(why), left.unwrap_or(RESTS));
            }
        };
        let (all, songs) = if page.of == Of::Lists {
            let (all, known) = lists::lists(page, &said);
            let known = known.into_iter();
            let known = known.map(|one| (one.id.to_ascii_lowercase(), one));
            self.shelf.known.extend(known);
            (all, None)
        } else {
            let (all, songs) = lists::songs(page, &said);
            (all, Some(songs))
        };
        self.ctx.publish(all);
        self.hold(page, STAYS, songs);
    }

    /// What Spotify finds for these words. A break holds this as everything else, and is said by whoever asked.
    async fn find(&mut self, api: Api<'_>, typed: &str) -> Result<Value, Not> {
        let words = search::words(typed);
        let words = words.ok_or_else(|| Not::Said("Type something to search for.".into()))?;
        if let Some(found) = self.lately.get(&words) {
            return Ok(found);
        }
        let limit = "10";
        let with = [("q", &*words), ("type", search::TYPES), ("limit", limit)];
        let said = api.call(How::Get, "/search", &with).await?;
        let found = search::found(&said.unwrap_or_default());
        self.lately.keep(&words, &found);
        Ok(found)
    }

    /// Plays a playlist or Liked Songs, from the song that was touched.
    async fn start(&mut self, api: Api<'_>, command: &Command) -> Result<(), Not> {
        let changed = || Not::Said(CHANGED.into());
        let page = command.with["from"].as_str().and_then(Page::of_songs);
        let page = page.ok_or_else(changed)?;
        let song = match command.with["song"].as_str() {
            Some(place) => Some(self.shelf.song(&page, place).ok_or_else(changed)?),
            None => None,
        };
        let body = if page.of == Of::Liked {
            let offset = song.map_or(0, |(at, _)| at).to_string();
            let at = [("limit", &*STARTS.to_string()), ("offset", &*offset)];
            let said = api.call(How::Get, "tracks", &at).await?;
            let uris = lists::from_here(&said.unwrap_or_default(), song.map(|(_, uri)| uri));
            if uris.is_empty() {
                return Err(Not::Said("There is nothing in Liked Songs yet.".into()));
            }
            json!({ "uris": uris })
        } else {
            let id = &self.shelf.known(&page.of).ok_or_else(changed)?.id;
            let mut body = json!({ "context_uri": format!("spotify:playlist:{id}") });
            if let Some((at, uri)) = song {
                // By its address Spotify begins with the first of two that are the same.
                body["offset"] = if self.shelf.is_twice(&page, uri) {
                    json!({ "position": at })
                } else {
                    json!({ "uri": uri })
                };
            }
            body
        };
        let how = How::Do("PUT", Some(&body));
        api.call(how, "player/play", &[]).await?;
        self.has_queue = false;
        Ok(())
    }

    /// Spotify took it, so it is so before the next read says it.
    fn is_now(&mut self, change: impl FnOnce(&mut Now)) {
        let position = self.position();
        if let Some(now) = &mut self.now {
            change(now);
            self.anchor = position.map(|position| (Instant::now(), position));
            self.ctx.publish(Now::readings(self.now.as_ref()));
        }
    }

    async fn like(&mut self, api: Api<'_>, command: &Command) -> Result<(), Not> {
        let is_episode = self.now.as_ref().is_some_and(|now| now.is_episode);
        let uri = self.now.as_ref().and_then(|now| now.uri.clone());
        let uri = uri.ok_or_else(|| Not::Said("This can't be added to Liked Songs.".into()))?;
        let song = command.with["song"].as_str();
        let on = changes(&uri, self.liked, song, command.on()).map_err(Not::Said)?;
        let Some(on) = on else { return Ok(()) };
        let how = How::Do(if on { "PUT" } else { "DELETE" }, None);
        api.call(how, "library", &[("uris", &uri)]).await?;
        self.liked = Some(on);
        let pages = self.shelf.pages.iter_mut();
        for (_, held) in pages.filter(|(page, _)| page.of == Of::Liked) {
            held.next = Instant::now() + AFTER;
        }
        self.ctx.publish(vec![Reading::new("spotify.liked", on)]);
        // As Spotify's app calls it. Its guidelines still say "New Episodes", which nobody finds there.
        self.tell(match (on, is_episode) {
            (true, false) => "Added to Liked Songs",
            (false, false) => "Removed from Liked Songs",
            (true, true) => "Added to Your Episodes",
            (false, true) => "Removed from Your Episodes",
        });
        Ok(())
    }
}

/// The same press as Windows has it, for the four that it knows, and what whoever pressed saw: a button for pause is there while it plays.
/// Never the one that turns it round, which begins music here while it plays on a phone.
fn through_windows(
    name: &str,
    on: Option<bool>,
    playing: Option<bool>,
) -> Option<(Act, Option<bool>)> {
    Some(match name {
        "play" => {
            let on = on.or(playing.map(|playing| !playing))?;
            (if on { Act::Play } else { Act::Pause }, Some(!on))
        }
        // Not known counts as playing: a PC that is paused then isn't where the music is.
        "next" => (Act::Next, playing.or(Some(true))),
        "back" => (Act::Back, playing.or(Some(true))),
        _ => return None,
    })
}

fn now_ms() -> i64 {
    jiff::Timestamp::now().as_millisecond()
}

#[test]
fn a_sign_in_that_ends_says_so_two_weeks_ahead() {
    let since = Some(1_000);
    let at = |days: i64| ends(since, 1_000 + days * DAY);
    assert_eq!((at(0), at(165), ends(None, 0)), (None, None, None));
    assert!(at(166).is_some_and(|say| say.contains("in 14 days")));
    assert!(at(179).is_some_and(|say| say.contains("tomorrow")));
    assert!(at(400).is_some_and(|say| say.contains("today")));
}

#[test]
fn the_end_of_what_plays_is_waited_for_once() {
    let now = |title: &str| Now {
        title: Some(title.into()),
        playing: true,
        length: Some(100.0),
        ..Now::default()
    };
    let (one, other) = (now("one"), now("other"));
    let mut ended = None;
    let mut wait = |now: &Now, at: f64| until_next(Some(now), Some(at), &mut ended).as_secs();
    assert_eq!((wait(&one, 10.0), wait(&one, 95.0)), (10, 6));
    // It says that the same one plays, and is at its end, again and again.
    assert_eq!((wait(&one, 100.0), wait(&one, 130.0)), (10, 10));
    assert_eq!(wait(&other, 100.0), 1);
}

#[tokio::test(start_paused = true)]
async fn what_does_not_come_is_asked_for_later_each_time() {
    let mut tries = Tries::default();
    for seconds in [20, 40, 80, 160, 300, 300] {
        assert!(tries.may());
        tries.went(false);
        tokio::time::sleep(Duration::from_secs(seconds - 1)).await;
        assert!(!tries.may(), "{seconds}");
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
    tries.went(true);
    assert!(tries.may());
}

#[test]
fn a_press_through_windows_never_turns_it_round() {
    let play = |on, playing| through_windows("play", on, playing);
    assert_eq!(
        play(Some(false), Some(true)),
        Some((Act::Pause, Some(true)))
    );
    assert_eq!(play(Some(true), None), Some((Act::Play, Some(false))));
    assert_eq!(play(None, Some(true)), Some((Act::Pause, Some(true))));
    assert_eq!(play(None, None), None);
    assert_eq!(through_windows("like", None, None), None);
    let next = through_windows("next", None, None);
    assert_eq!(next, Some((Act::Next, Some(true))));
}

#[test]
fn a_song_is_liked_only_when_it_is_the_one_that_was_touched() {
    let (one, other) = (Some("one"), Some("other"));
    // The next one plays, and is liked too.
    assert!(changes("one", Some(true), other, Some(false)).is_err());
    assert_eq!(
        changes("one", Some(true), one, Some(false)),
        Ok(Some(false))
    );
    assert_eq!(changes("one", Some(false), one, Some(false)), Ok(None));
    assert_eq!(changes("one", Some(true), None, None), Ok(Some(false)));
    assert!(changes("one", None, one, Some(true)).is_err());
}
