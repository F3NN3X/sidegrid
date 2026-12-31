//! What a source is given to work with, and what it gives back. The server fills in [`Host`]; the crate knows nothing of it.
use crate::accounts::NoToken;
use crate::connection::{Connection, Secret};
use crate::declared::Declared;
use crate::reading::{Asked, Command, Described, Kind, Notice, Reading, State, Stop};
use crate::ticker::every;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::{mpsc, watch};

/// The server's side. None of these may wait: a source must never be held up by another.
pub trait Host: Send + Sync + 'static {
    /// Readings of values the source declares. A reading that is repeated still counts: it says the value is current.
    fn publish(&self, source: &str, readings: Vec<Reading>);
    /// Everything the source published last is as current as it was: its ages start over, and nothing goes out.
    fn fresh(&self, source: &str);
    /// What the source's made-up names are. Called again only when they change.
    fn describe(&self, source: &str, values: Vec<Described>);
    fn state(&self, source: &str, state: State);
    /// A setting of the app by its path, such as `network.data.address`.
    fn setting(&self, path: &str) -> Option<Value>;
    fn log(&self, source: &str, line: &str);
    /// Whether a page listens to a name under `pattern` now. What is costly and only seen, such as meters, is read only while it is.
    fn wanted(&self, _source: &str, _pattern: &str) -> bool {
        true
    }
    /// Whether a page that shows something names this very value now. What a rule, a remote or a wider name such as `audio.*` asks for
    /// doesn't count. For what is only read while somebody looks at it, such as a microphone.
    fn seen(&self, _source: &str, _name: &str) -> bool {
        false
    }
    /// The names below `under`, with a dot after it, that a page which shows something or a rule asks for itself. For what is made up from
    /// what somebody chose, such as a channel, and is read only for those.
    fn named(&self, _source: &str, _under: &str) -> Vec<String> {
        Vec::new()
    }
    /// Hands over a picture (never more than [`PICTURE_LARGEST`], and `media_type` is what its first bytes say). The address that
    /// comes back is what is published as the value; the server keeps the last picture of each name.
    fn picture(
        &self,
        _source: &str,
        _name: &str,
        _bytes: Vec<u8>,
        _media_type: &str,
    ) -> Option<String> {
        None
    }
    /// The same for a picture that is a file already, which is read when a page asks for it, and in the size it is drawn in.
    fn picture_file(&self, _source: &str, _name: &str, _file: PictureFile) -> Option<String> {
        None
    }
    /// Lets go of the pictures of the names below `under`, but for those of `kept`.
    fn leave_pictures(&self, _source: &str, _under: &str, _kept: &HashSet<String>) {}
    /// A notification of Windows that is new. What it says is never logged.
    fn notice(&self, _source: &str, _notice: Notice) {}
    /// A notification that was handed over has gone.
    fn notice_gone(&self, _source: &str, _id: &str) {}
    /// The connections saved for this source (`for` is its id), secrets opened. None until somebody makes one.
    fn connections(&self, _source: &str) -> Vec<Connection> {
        Vec::new()
    }
    /// How one of them is doing, by its id.
    fn connection(&self, _source: &str, _id: &str, _state: State) {}
    /// A token of a connection of `source` that is good now. `refused` is one that the service didn't take: then it is another one.
    /// Asked each time one is needed, so nobody goes on with an old one. The refresh token is never given out.
    fn token<'a>(
        &'a self,
        _source: &'a str,
        _id: &'a str,
        _refused: Option<&'a Secret>,
    ) -> Token<'a> {
        Box::pin(async { Err(NoToken::SignedOut) })
    }
    /// When the user signed in to a connection of `source`, in milliseconds since 1970. None: nobody is signed in, or it isn't known.
    fn signed_in(&self, _source: &str, _id: &str) -> Option<i64> {
        None
    }
    /// What the user allowed at that sign-in, in the service's own words. None: it isn't known.
    fn rights(&self, _source: &str, _id: &str) -> Option<String> {
        None
    }
    /// What the source kept the last time, on the disk. An error: it can't be read right now. The disk is waited for, so this and
    /// [`Host::keep`] are never called from a task.
    fn kept(&self, _source: &str) -> Result<Option<Value>, Unread> {
        Ok(None)
    }
    /// Keeps this in the place of what was. Whether it is on the disk now.
    fn keep(&self, _source: &str, _what: &Value) -> bool {
        true
    }
    /// The folder that the coding agents' own folders are in, once the user has switched them on. [`Host::changed`] says when.
    fn agents(&self) -> Option<PathBuf> {
        None
    }
    /// The Codex that the user lets us start, to ask it for its limits.
    fn codex(&self) -> Option<PathBuf> {
        None
    }
    /// Why there are no limits now, though Codex is asked for them. None: nothing is wrong.
    fn codex_says(&self, _say: Option<&str>) {}
    /// A number that goes up whenever a connection or a setting changes, so that a source that waits can look again. The default
    /// never says so.
    fn changed(&self) -> watch::Receiver<u64> {
        watch::channel(0).1
    }
    /// Says so whenever a page asks for something else. The default never does.
    fn looks(&self) -> watch::Receiver<()> {
        watch::channel(()).1
    }
}

/// Waits until a page asks for something else. Never, where the host does not say.
pub(crate) async fn turned(looks: &mut watch::Receiver<()>) {
    if looks.changed().await.is_err() {
        std::future::pending::<()>().await;
    }
}

/// What a source kept can't be read right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unread;

/// Where a picture is that a source doesn't read itself.
#[derive(Debug, Clone, Copy)]
pub enum PictureFile<'a> {
    /// A file, and a number that is another one when it was written again.
    Path(&'a std::path::Path, u64),
    /// One of the user's library: `mine/<name>`.
    Library(&'a str),
}

/// The largest picture a source may hand over.
pub const PICTURE_LARGEST: usize = 4 * 1024 * 1024;
pub(crate) const PICTURE_TOO_LARGE: &str = "the picture is too large";

pub type Token<'a> = Pin<Box<dyn Future<Output = Result<Secret, NoToken>> + Send + 'a>>;

pub type Run<'a> = Pin<Box<dyn Future<Output = Result<(), Stop>> + Send + 'a>>;

/// Something that publishes values.
pub trait Source: Send + Sync + 'static {
    /// What it is called in the server's list and its log.
    fn id(&self) -> &'static str;
    /// The built-in source.json files that declare what it publishes.
    fn declares(&self) -> &'static [&'static str];
    /// Reads until it is asked to stop (`Ok`) or cannot go on (`Err`). It is started again after either.
    fn run<'a>(&'a self, context: &'a Context) -> Run<'a>;
    /// Does a command that needs nothing of what is read, also while the source doesn't run. False: it is one for the run. It may not
    /// wait.
    fn at_once(&self, _command: &Command) -> bool {
        false
    }
    /// Whether it says how each command went. Whoever sent one to another hears only that it was handed over.
    fn answers(&self) -> bool {
        false
    }
    /// Whether it does commands also after a reading that failed: they need nothing of what is read, and it says itself why one can't be
    /// done.
    fn does_unread(&self) -> bool {
        false
    }
    /// How long it gets to end by itself once it is asked to stop. Most have nothing to end.
    fn last(&self) -> Duration {
        Duration::ZERO
    }
}

/// A source's way to the server, for as long as it runs.
pub struct Context {
    source: &'static str,
    host: Arc<dyn Host>,
    declared: Declared,
    stop: watch::Receiver<bool>,
    commands: tokio::sync::Mutex<mpsc::Receiver<Asked>>,
    changes: tokio::sync::Mutex<watch::Receiver<u64>>,
    made: Mutex<HashMap<String, Kind>>,
    dropped: Mutex<HashSet<String>>,
}

impl Context {
    pub(crate) fn new(
        source: &dyn Source,
        host: Arc<dyn Host>,
        stop: watch::Receiver<bool>,
        commands: mpsc::Receiver<Asked>,
    ) -> Self {
        Self {
            source: source.id(),
            changes: tokio::sync::Mutex::new(host.changed()),
            host,
            declared: Declared::builtin(source.declares()),
            stop,
            commands: tokio::sync::Mutex::new(commands),
            made: Mutex::default(),
            dropped: Mutex::default(),
        }
    }

    /// Hands readings over. One whose name is not declared, or that is not what it is declared to be, is dropped and logged once.
    pub fn publish(&self, readings: Vec<Reading>) {
        let kept: Vec<Reading> = {
            let made = lock(&self.made);
            readings
                .into_iter()
                .filter(|r| {
                    match self
                        .declared
                        .check(&r.name, &r.value, made.get(&r.name).copied())
                    {
                        Ok(()) => true,
                        Err(why) => {
                            self.drop_once(&r.name, &why);
                            false
                        }
                    }
                })
                .collect()
        };
        if !kept.is_empty() {
            self.host.publish(self.source, kept);
        }
    }

    fn drop_once(&self, name: &str, why: &str) {
        if lock(&self.dropped).insert(name.to_string()) {
            // The declared name, not the one that came: made-up names can hold the name of a device.
            let label = self
                .declared
                .pattern(name)
                .unwrap_or("a value that is not declared");
            self.log(&format!("{label} is dropped: {why}"));
        }
    }

    /// The same, once for each `what` as long as the source runs: what goes on would fill the log.
    pub fn log_once(&self, what: &str, line: &str) {
        if lock(&self.dropped).insert(what.to_string()) {
            self.log(line);
        }
    }

    /// Says what the made-up names are, before readings of them are published.
    pub fn describe(&self, values: Vec<Described>) {
        let mut made = lock(&self.made);
        made.clear();
        made.extend(values.iter().map(|v| (v.name.clone(), v.kind)));
        drop(made);
        self.host.describe(self.source, values);
    }

    /// Says that what was published last is still so.
    pub fn fresh(&self) {
        self.host.fresh(self.source);
    }

    pub fn state(&self, state: State) {
        self.host.state(self.source, state);
    }

    pub fn setting(&self, path: &str) -> Option<Value> {
        self.host.setting(path)
    }

    pub fn log(&self, line: &str) {
        self.host.log(self.source, line);
    }

    pub fn notice(&self, notice: Notice) {
        self.host.notice(self.source, notice);
    }

    pub fn notice_gone(&self, id: &str) {
        self.host.notice_gone(self.source, id);
    }

    /// Whether a page listens to a name under `pattern`, such as `audio.devices`.
    pub fn wanted(&self, pattern: &str) -> bool {
        self.host.wanted(self.source, pattern)
    }

    /// The names below `under` that somebody asks for.
    pub fn named(&self, under: &str) -> Vec<String> {
        self.host.named(self.source, under)
    }

    /// Whether a page that shows something names this very value.
    pub fn seen(&self, name: &str) -> bool {
        self.host.seen(self.source, name)
    }

    /// Hands a picture over and gets the address to publish. Not a png, jpeg, webp or gif by its first bytes, or too large: None.
    pub fn picture(&self, name: &str, bytes: Vec<u8>) -> Option<String> {
        let taken = self.try_picture(name, bytes);
        taken.unwrap_or_else(|why| {
            self.log(&format!("{name}: {why}"));
            None
        })
    }

    /// The same, and why it isn't taken is for who asks: one that comes again and again would fill the log.
    pub fn try_picture(&self, name: &str, bytes: Vec<u8>) -> Result<Option<String>, &'static str> {
        if bytes.len() > PICTURE_LARGEST {
            return Err(PICTURE_TOO_LARGE);
        }
        let media_type = media_type(&bytes).ok_or("the picture is not a png, jpeg, webp or gif")?;
        Ok(self.host.picture(self.source, name, bytes, media_type))
    }

    /// Hands over where a picture is, and gets the address to publish. It is read once a page draws it.
    pub fn picture_file(&self, name: &str, file: PictureFile) -> Option<String> {
        self.host.picture_file(self.source, name, file)
    }

    /// Lets go of the pictures of the names below `under`, but for those of `kept`.
    pub fn leave_pictures(&self, under: &str, kept: &HashSet<String>) {
        self.host.leave_pictures(self.source, under, kept);
    }

    /// The connections saved for this source.
    pub fn connections(&self) -> Vec<Connection> {
        self.host.connections(self.source)
    }

    /// The connections saved for another source, for one that reads more of the same account.
    pub fn connections_of(&self, source: &str) -> Vec<Connection> {
        self.host.connections(source)
    }

    /// A token for a connection of `source` that is good now, and another one when the service didn't take `refused`.
    pub async fn token(
        &self,
        source: &str,
        id: &str,
        refused: Option<&Secret>,
    ) -> Result<Secret, NoToken> {
        self.host.token(source, id, refused).await
    }

    pub fn signed_in(&self, id: &str) -> Option<i64> {
        self.host.signed_in(self.source, id)
    }

    pub fn rights(&self, id: &str) -> Option<String> {
        self.host.rights(self.source, id)
    }

    /// What the source kept the last time. An error: it can't be read right now, and nothing may be kept over it.
    pub async fn kept(&self) -> Result<Option<Value>, Unread> {
        let (host, source) = (Arc::clone(&self.host), self.source);
        let kept = tokio::task::spawn_blocking(move || host.kept(source)).await;
        kept.unwrap_or(Err(Unread))
    }

    /// Keeps this on the disk, for the next start. False when it couldn't be written.
    pub async fn keep(&self, what: Value) -> bool {
        let (host, source) = (Arc::clone(&self.host), self.source);
        let kept = tokio::task::spawn_blocking(move || host.keep(source, &what)).await;
        kept.unwrap_or(false)
    }

    /// Says how one of them is doing: read, or not and why. What it says never has an address in it.
    pub fn connection(&self, id: &str, state: State) {
        self.host.connection(self.source, id, state);
    }

    /// The same of a connection that is saved for another source, and that this one reads.
    pub fn connection_of(&self, source: &str, id: &str, state: State) {
        self.host.connection(source, id, state);
    }

    /// The user's folder, when the coding agents are switched on.
    pub fn agents(&self) -> Option<PathBuf> {
        self.host.agents()
    }

    pub fn codex(&self) -> Option<PathBuf> {
        self.host.codex()
    }

    pub fn codex_says(&self, say: Option<&str>) {
        self.host.codex_says(say);
    }

    /// Waits until a connection or a setting has changed since the last time this came back. Never, where the host does not say.
    pub async fn changed(&self) {
        if self.changes.lock().await.changed().await.is_err() {
            std::future::pending::<()>().await;
        }
    }

    /// Waits until the first connection is another one than this.
    pub(crate) async fn another(&self, saved: Option<&Connection>) {
        loop {
            self.changed().await;
            if self.connections().first() != saved {
                return;
            }
        }
    }

    /// The same number for one who waits beside others: each has to have one of their own, or one takes the change from the other.
    pub(crate) fn changes(&self) -> watch::Receiver<u64> {
        self.host.changed()
    }

    /// For [`turned`]: whoever opens a page waits for what is only read while somebody looks.
    pub(crate) fn looks(&self) -> watch::Receiver<()> {
        self.host.looks()
    }

    /// The next thing somebody asked it to do; none when nobody can any more.
    pub async fn command(&self) -> Option<Command> {
        Some(self.asked().await?.command)
    }

    /// The same, for a source that says how it went ([`Source::answers`]).
    pub async fn asked(&self) -> Option<Asked> {
        self.commands.lock().await.recv().await
    }

    /// Waits, and says no to all that is asked meanwhile: done later, it would come out of nowhere.
    pub(crate) async fn refuse<T>(&self, say: &str, until: impl Future<Output = T>) -> T {
        let mut beat = every(Duration::from_secs(5));
        tokio::pin!(until);
        loop {
            tokio::select! {
                biased;
                Some(asked) = self.asked() => asked.answer(Err(say.into())),
                done = &mut until => return done,
                _ = beat.tick() => self.fresh(),
            }
        }
    }

    pub fn stopping(&self) -> bool {
        *self.stop.borrow()
    }

    /// Waits. False when it was asked to stop first, and the source should end.
    pub async fn pause(&self, time: Duration) -> bool {
        let mut stop = self.stop.clone();
        tokio::select! {
            () = tokio::time::sleep(time) => true,
            _ = stop.wait_for(|stopped| *stopped) => false,
        }
    }

    pub(crate) async fn stopped(&self) {
        let mut stop = self.stop.clone();
        let _ = stop.wait_for(|stopped| *stopped).await;
    }
}

/// What a picture is by its first bytes, never by what it is called.
pub fn media_type(bytes: &[u8]) -> Option<&'static str> {
    match bytes {
        [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, ..] => Some("image/png"),
        [0xFF, 0xD8, 0xFF, ..] => Some("image/jpeg"),
        [b'G', b'I', b'F', b'8', b'7' | b'9', b'a', ..] => Some("image/gif"),
        [
            b'R',
            b'I',
            b'F',
            b'F',
            _,
            _,
            _,
            _,
            b'W',
            b'E',
            b'B',
            b'P',
            ..,
        ] => Some("image/webp"),
        _ => None,
    }
}

/// A lock that a panicking source cannot make unusable for the others.
pub(crate) fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}
