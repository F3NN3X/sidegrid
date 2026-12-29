//! What plays in the user's Spotify, wherever it plays, and the buttons for it. Read over its Web API with an app of the user's own.
//!
//! One read is for everybody, and there is none while nothing shows it. While Spotify wants a break, the four plain buttons go through
//! Windows, if Spotify plays on this PC. Everything is kept in memory only, and goes with the connection.
use crate::accounts::spotify::{CLIENT, DAY, LASTS, SAID};
use crate::accounts::{Not, while_same};
use crate::connection::Connection;
use crate::host::{Context, Run, Source};
use crate::media::Act;
use crate::media::beside::Beside;
use crate::reading::{Asked, Command, Reading, State, Stop, Went, finite};
use crate::ticker::every;
use serde_json::{Value, json};
use std::sync::Arc;
use std::time::Duration;
use tokio::time::{Instant, sleep_until};

mod api;
mod now;
mod open;

use api::{Api, Break, How, NOWHERE, cover};
use now::{Now, Repeat, devices, is_device, queue};

/// How often it is read while it plays, and while it doesn't.
const PLAYS: Duration = Duration::from_secs(10);
const RESTS: Duration = Duration::from_secs(30);
/// Spotify knows of a press a little later.
const AFTER: Duration = Duration::from_secs(1);
/// The longest wait after answers that were none.
const LONGEST: Duration = Duration::from_secs(300);
/// What was read is forgotten when nothing shows it for so long, or when it can't be read any more.
const FORGET: Duration = Duration::from_secs(60);
/// What comes next is read for so long after somebody looked at it.
const LOOKED: Duration = Duration::from_secs(150);
/// How long the card says what a press did.
const TOLD: Duration = Duration::from_secs(4);
/// An episode is moved in by so many seconds.
const SKIP: f64 = 15.0;

const ADD: &str = "Add Spotify in Data sources first.";
const SIGN_IN: &str = "Sign in to Spotify under Data sources first.";

pub struct Spotify {
    beside: Arc<Beside>,
    rest: Break,
}

impl Spotify {
    pub fn new(beside: Arc<Beside>) -> Self {
        Self {
            beside,
            rest: Break::default(),
        }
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
                nothing(ctx);
                let work = async {
                    match &saved {
                        Some(saved) => Card::of(self, ctx, saved).go().await,
                        None => refuse(ctx).await,
                    }
                };
                while_same(ctx, &["spotify"], std::slice::from_ref(&saved), work).await;
            }
            nothing(ctx);
            Ok::<(), Stop>(())
        })
    }
}

/// Nothing is known, and nothing that was read is kept.
fn nothing(ctx: &Context) {
    let mut all = Now::readings(None);
    all.retain(|one| one.name != "spotify.on");
    let more = [
        "on", "cover", "position", "liked", "queue", "devices", "says", "told",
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
    /// The cover that is shown, by its address.
    cover: Option<String>,
    liked: Option<bool>,
    /// When somebody looked at what comes next.
    looked: Option<Instant>,
    has_queue: bool,
    has_devices: bool,
}

impl<'a> Card<'a> {
    fn of(source: &'a Spotify, ctx: &'a Context, saved: &'a Connection) -> Self {
        let api = Api {
            context: ctx,
            id: &saved.id,
            client: saved.text(CLIENT).unwrap_or_default(),
            rest: &source.rest,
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
            liked: None,
            looked: None,
            has_queue: false,
            has_devices: false,
        }
    }

    async fn go(mut self) {
        let ctx = self.ctx;
        let mut beside = self.source.beside.seen();
        let mut changes = ctx.changes();
        let mut beat = every(Duration::from_secs(1));
        let mut seen = Instant::now();
        // Once at the start, also when nothing shows it: whoever has just signed in wants to see that it works.
        let mut is_first = true;
        loop {
            let is_shown = ctx.wanted("spotify.*");
            if is_shown {
                seen = Instant::now();
            }
            let is_due = is_first || is_shown;
            tokio::select! {
                biased;
                Some(asked) = ctx.asked() => self.press(asked).await,
                Ok(()) = beside.changed() => {
                    self.next = self.next.min(Instant::now() + Duration::from_millis(300));
                }
                // Somebody can have signed in again.
                Ok(()) = changes.changed(), if self.fails > 0 => {
                    is_first = true;
                    self.next = Instant::now();
                }
                () = sleep_until(self.next), if is_due => {
                    is_first = false;
                    self.look().await;
                }
                _ = beat.tick() => {
                    ctx.fresh();
                    if seen.elapsed() > FORGET && self.read.is_some() {
                        self.forget();
                        self.next = Instant::now();
                    }
                    self.beat();
                }
            }
        }
    }

    /// Nothing that was read stays.
    fn forget(&mut self) {
        (self.now, self.anchor, self.read) = (None, None, None);
        (self.cover, self.liked) = (None, None);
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
            self.forget();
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

    /// Reads what plays, and what goes with it when that is another one.
    async fn look(&mut self) {
        let types = [("additional_types", "track,episode")];
        match self.api.call(How::Get, "player", &types).await {
            Ok(answer) => {
                self.fails = 0;
                self.read = Some(Instant::now());
                let note = ends(self.ctx.signed_in(self.api.id), now_ms());
                self.ctx.connection(self.api.id, State::Ok { note });
                self.ctx.publish(vec![Reading::empty("spotify.says")]);
                self.show(Now::read(answer.as_ref())).await;
                self.next = Instant::now() + self.wait();
            }
            Err(why) => self.failed(why),
        }
    }

    fn failed(&mut self, why: Not) {
        self.fails = self.fails.saturating_add(1);
        let wait = PLAYS.saturating_mul(1 << self.fails.min(6)).min(LONGEST);
        let left = self.api.rest.left(self.api.client);
        self.next = Instant::now() + left.unwrap_or(wait);
        let say = match why {
            // The server says it at the connection. Signing in again wakes this up.
            Not::SignedOut => {
                self.forget();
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

    /// Until the next read: at the end of what plays, or as usual.
    fn wait(&self) -> Duration {
        let Some(now) = self.now.as_ref().filter(|now| now.playing) else {
            return RESTS;
        };
        let left = now.length.zip(self.position());
        let left = left.map(|(length, position)| Duration::from_secs_f64(length - position));
        left.map_or(PLAYS, |left| (left + AFTER).min(PLAYS))
    }

    async fn show(&mut self, new: Option<Now>) {
        let was = self.now.take();
        let is_other = was.as_ref().map(Now::key) != new.as_ref().map(Now::key);
        let position = new.as_ref().and_then(|now| now.position);
        self.anchor = position.map(|position| (Instant::now(), position));
        self.now = new;
        self.ctx.publish(Now::readings(self.now.as_ref()));
        self.show_position();
        if is_other {
            self.liked = None;
            self.has_queue = false;
            self.ctx.publish(vec![
                Reading::empty("spotify.liked"),
                Reading::empty("spotify.queue"),
            ]);
        }
        self.show_cover().await;
        let Some(now) = &self.now else {
            // Where it could play is what somebody wants to know then.
            if !self.has_devices {
                self.has_devices = self.list().await.is_ok();
            }
            return;
        };
        if self.liked.is_none()
            && let Some(uri) = &now.uri
        {
            let with = [("uris", uri.as_str())];
            let said = self.api.call(How::Get, "library/contains", &with).await;
            self.liked = said.ok().flatten().and_then(|said| said[0].as_bool());
            let liked = self.liked.map_or(Value::Null, Value::from);
            self.ctx.publish(vec![Reading::new("spotify.liked", liked)]);
        }
        let is_looked = self.looked.is_some_and(|at| at.elapsed() < LOOKED);
        if !self.has_queue && is_looked {
            self.show_queue().await;
        }
    }

    async fn show_queue(&mut self) {
        let Ok(said) = self.api.call(How::Get, "player/queue", &[]).await else {
            return;
        };
        self.has_queue = true;
        let goes_round = |now: &Now| now.shuffle || now.repeat != Repeat::Off;
        let goes_round = self.now.as_ref().is_some_and(goes_round);
        let list = said.map_or(json!([]), |said| queue(&said, goes_round));
        self.ctx.publish(vec![Reading::new("spotify.queue", list)]);
    }

    /// The cover just as it came. Without it there is none: another one's isn't left there.
    async fn show_cover(&mut self) {
        let address = self.now.as_ref().and_then(|now| now.cover.clone());
        if address == self.cover {
            return;
        }
        let bytes = match &address {
            Some(address) => cover(address).await,
            None => None,
        };
        let own = bytes.and_then(|bytes| self.ctx.picture("spotify.cover", bytes));
        // One that didn't come is asked for with the next read.
        self.cover = address.filter(|_| own.is_some());
        let own = own.map_or(Value::Null, Value::from);
        self.ctx.publish(vec![Reading::new("spotify.cover", own)]);
    }

    async fn list(&self) -> Result<(), Not> {
        let said = self.api.call(How::Get, "player/devices", &[]).await?;
        let list = said.map_or(json!([]), |said| devices(&said));
        self.ctx
            .publish(vec![Reading::new("spotify.devices", list)]);
        Ok(())
    }

    async fn press(&mut self, asked: Asked) {
        // Whoever pressed heard that it wasn't done, so it isn't any more.
        if asked.is_gone() {
            return;
        }
        let went = self.does(&asked.command).await;
        asked.answer(went);
    }

    async fn does(&mut self, command: &Command) -> Went {
        let name = command.name.strip_prefix("spotify.").unwrap_or_default();
        if name == "open" {
            let uri = self.now.as_ref().and_then(|now| now.uri.as_deref());
            open::open(uri);
            return Ok(());
        }
        if self.api.rest.left(self.api.client).is_some()
            && let Some(act) = through_windows(name, command.on())
        {
            let is_other = matches!(act, Act::Next | Act::Back);
            if !self.source.beside.ask(act) {
                return Err(self.at_rest());
            }
            if is_other {
                self.forget();
                self.show_trouble(None);
            }
            return Ok(());
        }
        let done = self.ask(name, command).await;
        if !matches!(name, "look" | "like") {
            self.next = Instant::now() + AFTER;
        }
        done.map_err(|why| match why {
            Not::SignedOut => SIGN_IN.into(),
            Not::Gone | Not::Quota => NOWHERE.into(),
            Not::Waiting | Not::Token => "Spotify can't be reached. Try again.".into(),
            Not::Said(say) => {
                // A press can be the first to hear of a break.
                if let Some(left) = self.api.rest.left(self.api.client) {
                    self.fails = self.fails.max(1);
                    self.next = Instant::now() + left;
                    self.show_trouble(Some(&say));
                }
                say
            }
        })
    }

    fn at_rest(&self) -> String {
        let left = self.api.rest.left(self.api.client).unwrap_or_default();
        format!(
            "{} Until then the buttons work only for Spotify on this PC.",
            api::said(left)
        )
    }

    async fn ask(&mut self, name: &str, command: &Command) -> Result<(), Not> {
        let put = How::Do("PUT", None);
        let post = How::Do("POST", None);
        let playing = self.now.as_ref().is_some_and(|now| now.playing);
        match name {
            "play" => {
                let on = command.on().unwrap_or(!playing);
                let path = if on { "player/play" } else { "player/pause" };
                self.api.call(put, path, &[]).await?;
                self.is_now(|now| now.playing = on);
            }
            "next" => _ = self.api.call(post, "player/next", &[]).await?,
            "back" => _ = self.api.call(post, "player/previous", &[]).await?,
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
                self.api.call(put, "player/seek", &with).await?;
                self.anchor = Some((Instant::now(), to));
                self.show_position();
            }
            "shuffle" => {
                let was = self.now.as_ref().is_some_and(|now| now.shuffle);
                let on = command.on().unwrap_or(!was);
                let with = [("state", if on { "true" } else { "false" })];
                self.api.call(put, "player/shuffle", &with).await?;
                self.has_queue = false;
                self.is_now(|now| now.shuffle = on);
            }
            "repeat" => {
                let was = self.now.as_ref().map(|now| now.repeat).unwrap_or_default();
                let new = was.next();
                let with = [("state", new.sent())];
                self.api.call(put, "player/repeat", &with).await?;
                self.has_queue = false;
                self.is_now(|now| now.repeat = new);
            }
            "like" => self.like(command.on()).await?,
            "move" => {
                let to = command.with["device"].as_str().unwrap_or_default();
                if !is_device(to) {
                    return Err(Not::Said("This device isn't there.".into()));
                }
                let body = json!({ "device_ids": [to] });
                let to = How::Do("PUT", Some(&body));
                self.api.call(to, "player", &[]).await?;
                self.has_devices = false;
                self.list().await?;
            }
            "look" => {
                self.looked = Some(Instant::now());
                self.list().await?;
                self.show_queue().await;
            }
            _ => return Err(Not::Said("Spotify can't do this.".into())),
        }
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

    async fn like(&mut self, on: Option<bool>) -> Result<(), Not> {
        let uri = self.now.as_ref().and_then(|now| now.uri.clone());
        let uri = uri.ok_or_else(|| Not::Said("This can't be added to Liked Songs.".into()))?;
        let on = on.unwrap_or(self.liked != Some(true));
        let how = How::Do(if on { "PUT" } else { "DELETE" }, None);
        self.api.call(how, "library", &[("uris", &uri)]).await?;
        self.liked = Some(on);
        self.ctx.publish(vec![Reading::new("spotify.liked", on)]);
        self.tell(if on {
            "Added to Liked Songs"
        } else {
            "Removed from Liked Songs"
        });
        Ok(())
    }
}

/// The same press as Windows has it, for the four that it knows.
fn through_windows(name: &str, on: Option<bool>) -> Option<Act> {
    Some(match (name, on) {
        ("play", None) => Act::PlayPause,
        ("play", Some(true)) => Act::Play,
        ("play", Some(false)) => Act::Pause,
        ("next", _) => Act::Next,
        ("back", _) => Act::Back,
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
