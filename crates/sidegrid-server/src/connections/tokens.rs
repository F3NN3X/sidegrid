//! The tokens a sign-in gave: sealed like every key, and refreshed here before they run out. A source gets the one that is good now and
//! never the refresh token.
//!
//! A refresh token may work only once. So one refresh runs at a time, it goes on when whoever asked for it is gone, and the new tokens
//! are on the disk before anybody gets one. When the disk doesn't take them they are kept in memory and written as soon as it does.
use super::change::Keys;
use super::kinds;
use super::sealed::{For, Sealed};
use super::typed::origin;
use super::{Saved, Stamp, lock};
use crate::clock::millis;
use crate::store::Refused;
use serde_json::{Value, json};
use sidegrid_sources::accounts::google::CLIENT;
use sidegrid_sources::accounts::{self, ACCESS, NoToken, NotRenewed, REFRESH, Tokens, goes_to};
use sidegrid_sources::{Connection, Secret, wake};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::runtime::Handle;
use tokio::sync::watch;
use tokio::task::JoinHandle;
use tokio::time::timeout_at;

/// The two, by the names they are sealed under.
pub const TOKENS: [&str; 2] = [ACCESS, REFRESH];
/// An access token is refreshed this many milliseconds before it runs out.
const EARLY: i64 = 5 * 60 * 1000;
/// One that was made less than this ago isn't made again: a service that doesn't take a new one takes no newer one either.
const NEW: Duration = Duration::from_secs(60);
const NOT_TAKEN: &str = "Sign-in temporarily unavailable. Retrying automatically.";

/// The wait after a refresh that didn't work. It doubles, and never gets longer than the last of these: after an hour without a network
/// the user isn't left waiting for another one.
const AGAIN: [Duration; 2] = [Duration::from_secs(30), Duration::from_secs(600)];
/// The longest that a stop waits for a token that is on its way. One that is lost there is a sign-in lost.
pub const LAST_TOKEN: Duration = Duration::from_secs(10);

/// What came of telling a service that a sign-in is over: whether it is, there too.
pub type Leaving = JoinHandle<bool>;

/// A refresh that didn't work: with which token, how often in a row, when it is tried again, and why.
struct Failed {
    refresh: Secret,
    times: u32,
    again: Instant,
    /// How often the PC had woken up by then: once more, and it is tried again at once.
    wakes: u64,
    /// The same of how often the connection was saved: what was wrong in it may be right now.
    saves: u64,
    say: String,
}

/// What to write for a connection: of which source, and its tokens. None: it has none any more.
type Late = (String, Option<Tokens>);

#[derive(Default)]
pub struct Signed {
    /// By the connection's id. None of these is ever held while something waits.
    now: Mutex<HashMap<String, Tokens>>,
    made: Mutex<HashMap<String, Instant>>,
    late: Mutex<HashMap<String, Late>>,
    turns: Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>,
    failed: Mutex<HashMap<String, Failed>>,
    /// How many tokens are on their way, and how many sign-ins are being ended. A stop waits for the first, and hardly for the others.
    busy: Arc<watch::Sender<usize>>,
    leaving: Arc<watch::Sender<usize>>,
    /// Where they run: not where the sources do, because those are let go of at once when the server stops.
    runs: Mutex<Option<Handle>>,
}

/// While this is there, a stop waits.
#[must_use]
pub struct Busy(Arc<watch::Sender<usize>>);

impl Busy {
    fn of(count: &Arc<watch::Sender<usize>>) -> Self {
        count.send_modify(|n| *n += 1);
        Self(Arc::clone(count))
    }
}

impl Drop for Busy {
    fn drop(&mut self) {
        self.0.send_modify(|n| *n -= 1);
    }
}

/// The user's own app that a connection is signed in with, if it has one. Taken from who asked for the tokens: it can be removed by the time
/// they come, or have another one.
pub(super) fn client_of(own: &Connection) -> &str {
    let client = own.fields.get(CLIENT).and_then(Value::as_str);
    client.unwrap_or_default()
}

fn wait_after(times: u32) -> Duration {
    let [first, longest] = AGAIN;
    first.saturating_mul(1 << times.min(8)).min(longest)
}

fn now() -> i64 {
    millis().try_into().unwrap_or(i64::MAX)
}

fn is_for<'a>(belongs: &'a str, connection: &'a str, origin: &'a str) -> For<'a> {
    For {
        belongs,
        connection,
        origin,
    }
}

/// Where this token of a source goes.
fn place(belongs: &str, name: &str) -> Option<String> {
    goes_to(belongs, name).and_then(origin)
}

/// The tokens of a connection, when both open.
fn open(sealed: &Sealed, belongs: &str, id: &str) -> Option<Tokens> {
    let one = |name: &str| {
        let origin = place(belongs, name)?;
        sealed.open(is_for(belongs, id, &origin), name)
    };
    let access: Value = serde_json::from_str(one(ACCESS)?.expose()).ok()?;
    Some(Tokens {
        access: Secret::new(access["token"].as_str()?),
        refresh: one(REFRESH)?,
        until: access["until"].as_i64()?,
        since: access["since"].as_i64(),
        rights: access["rights"].as_str().map(str::to_string),
    })
}

/// Seals both, each for where it goes.
pub fn seal(sealed: &mut Sealed, belongs: &str, id: &str, tokens: &Tokens) -> Result<(), Refused> {
    let access = json!({ "token": tokens.access.expose(), "until": tokens.until, "since": tokens.since,
        "rights": tokens.rights });
    let access = Secret::new(access.to_string());
    for (name, secret) in [(ACCESS, &access), (REFRESH, &tokens.refresh)] {
        let no_place = || Refused::Failed("This has no sign-in.".into());
        let origin = place(belongs, name).ok_or_else(no_place)?;
        sealed.put(is_for(belongs, id, &origin), name, secret)?;
    }
    Ok(())
}

impl Signed {
    /// Reads them again. Those that are not written yet are newer than what is in the file.
    pub fn read(&self, all: &[Value], sealed: &Sealed) {
        let late = lock(&self.late);
        let text = |c: &Value, name: &str| c[name].as_str().unwrap_or_default().to_string();
        let mut now = HashMap::new();
        for own in all {
            let (id, belongs) = (text(own, "id"), text(own, "for"));
            if !kinds::own(&belongs).is_some_and(|kind| kind.has_tokens()) {
                continue;
            }
            let tokens = match late.get(&id) {
                Some((of, tokens)) if *of == belongs => tokens.clone(),
                _ => open(sealed, &belongs, &id),
            };
            now.extend(tokens.map(|tokens| (id, tokens)));
        }
        *lock(&self.now) = now;
    }

    pub fn of(&self, id: &str) -> Option<Tokens> {
        lock(&self.now).get(id).cloned()
    }

    pub fn is_in(&self, id: &str) -> bool {
        lock(&self.now).contains_key(id)
    }

    /// Puts those that are not written yet in what is to be written.
    pub fn put_late(&self, sealed: &mut Sealed) -> Result<(), Refused> {
        for (id, (belongs, tokens)) in lock(&self.late).iter() {
            match tokens {
                Some(tokens) => seal(sealed, belongs, id, tokens)?,
                None => sealed.drop(id, &TOKENS),
            }
        }
        Ok(())
    }

    /// All of them are on the disk.
    pub fn written(&self) {
        lock(&self.late).clear();
    }

    /// While something asks for a token.
    pub fn busy(&self) -> Busy {
        Busy::of(&self.busy)
    }

    /// Why the last refresh with this token didn't work, while it is too early for another one.
    fn too_early(&self, own: &Connection, refresh: &Secret) -> Option<String> {
        let failed = lock(&self.failed);
        let failed = failed.get(&own.id).filter(|f| f.refresh == *refresh)?;
        let is_same = (failed.wakes, failed.saves) == (wake::count(), own.saves);
        (is_same && failed.again > Instant::now()).then(|| failed.say.clone())
    }

    fn note_failure(&self, own: &Connection, refresh: &Secret, say: &str) {
        let mut failed = lock(&self.failed);
        let before = failed.get(&own.id).filter(|f| f.refresh == *refresh);
        let times = before.map_or(0, |f| f.times.saturating_add(1));
        let new = Failed {
            refresh: refresh.clone(),
            times,
            again: Instant::now() + wait_after(times),
            wakes: wake::count(),
            saves: own.saves,
            say: say.to_string(),
        };
        failed.insert(own.id.clone(), new);
    }

    fn turn(&self, id: &str) -> Arc<tokio::sync::Mutex<()>> {
        Arc::clone(lock(&self.turns).entry(id.to_string()).or_default())
    }

    /// The access token of a connection when it can be used. None: it needs a new one.
    fn good(&self, id: &str, refused: Option<&Secret>) -> Result<Option<Secret>, NoToken> {
        let tokens = self.of(id).ok_or(NoToken::SignedOut)?;
        let left = tokens.until.saturating_sub(now());
        let is_new = lock(&self.made)
            .get(id)
            .is_some_and(|at| at.elapsed() < NEW);
        if refused == Some(&tokens.access) {
            let later = NoToken::Later(NOT_TAKEN.into());
            return if is_new { Err(later) } else { Ok(None) };
        }
        let is_good = left > EARLY || (is_new && left > 0);
        Ok(is_good.then_some(tokens.access))
    }
}

impl Saved {
    /// From here on what a stop waits for runs in this runtime.
    pub fn runs_in(&self, handle: Handle) {
        *lock(&self.signed.runs) = Some(handle);
    }

    fn handle(&self) -> Handle {
        let own = lock(&self.signed.runs).clone();
        own.unwrap_or_else(Handle::current)
    }

    /// Waits for the tokens that are on their way, since the stop `began`: what a service gave is written by then. What tells a service
    /// that a sign-in is over gets no longer than `last`.
    pub async fn settled(&self, began: Instant, last: Duration) {
        for (count, longest) in [
            (&self.signed.busy, LAST_TOKEN),
            (&self.signed.leaving, last),
        ] {
            let mut count = count.subscribe();
            let _ = timeout_at((began + longest).into(), count.wait_for(|n| *n == 0)).await;
        }
    }

    /// When the user signed in to this connection.
    pub fn signed_in(&self, id: &str) -> Option<i64> {
        self.signed.of(id)?.since
    }

    /// What they allowed then.
    pub fn rights(&self, id: &str) -> Option<String> {
        self.signed.of(id)?.rights
    }

    /// Whether a token is on its way.
    pub fn is_busy(&self) -> bool {
        *self.signed.busy.borrow() > 0
    }

    /// A token of a connection that is good now, and another one than `refused`.
    pub async fn token(
        self: Arc<Self>,
        source: &str,
        id: &str,
        refused: Option<&Secret>,
    ) -> Result<Secret, NoToken> {
        if !self.of(source).iter().any(|c| c.id == id) {
            return Err(NoToken::SignedOut);
        }
        if let Some(good) = self.signed.good(id, refused)? {
            return Ok(good);
        }
        let handle = self.handle();
        let (source, id, refused) = (source.to_string(), id.to_string(), refused.cloned());
        let refresh = async move { self.refresh(&source, &id, refused.as_ref()).await };
        let done = handle.spawn(refresh).await;
        done.unwrap_or_else(|_| Err(NoToken::Later(NOT_TAKEN.into())))
    }

    async fn refresh(
        self: Arc<Self>,
        source: &str,
        id: &str,
        refused: Option<&Secret>,
    ) -> Result<Secret, NoToken> {
        let _busy = self.signed.busy();
        let turn = self.signed.turn(id);
        let _turn = turn.lock().await;
        // Whoever had the turn before may have made one.
        if let Some(good) = self.signed.good(id, refused)? {
            return Ok(good);
        }
        let own = self.of(source).into_iter().find(|c| c.id == id);
        let own: Connection = own.ok_or(NoToken::SignedOut)?;
        let old = self.signed.of(id).ok_or(NoToken::SignedOut)?;
        let asked = match self.signed.too_early(&own, &old.refresh) {
            Some(say) => Err(NotRenewed::Later(say)),
            None => {
                let asked = accounts::renew(source, &own, &old.refresh).await;
                if let Err(NotRenewed::Later(say)) = &asked {
                    self.signed.note_failure(&own, &old.refresh, say);
                }
                asked
            }
        };
        let new = match asked {
            // It is still the same sign-in.
            Ok(new) => Some(Tokens {
                since: old.since,
                rights: new.rights.clone().or(old.rights),
                ..new
            }),
            Err(NotRenewed::Refused) => None,
            // The old one is good for a while yet.
            Err(NotRenewed::Later(_)) if refused != Some(&old.access) && old.until > now() => {
                return Ok(old.access);
            }
            Err(NotRenewed::Later(say)) => return Err(NoToken::Later(say)),
        };
        let kept = {
            let (saved, new) = (Arc::clone(&self), new.clone());
            let (source, id) = (source.to_string(), id.to_string());
            let keep = move || saved.keep_tokens(&source, &id, &old.refresh, new);
            tokio::task::spawn_blocking(keep).await.unwrap_or(false)
        };
        match new {
            Some(new) if kept => Ok(new.access),
            // Somebody signed in again or took it away in the meantime.
            Some(new) => {
                self.revoke(source, client_of(&own), new);
                Err(NoToken::SignedOut)
            }
            None => Err(NoToken::SignedOut),
        }
    }

    /// Puts new tokens, or none, in the place of those with the refresh token `used`. False when those are not the connection's any more.
    fn keep_tokens(&self, source: &str, id: &str, used: &Secret, new: Option<Tokens>) -> bool {
        let mut read = lock(&self.files);
        {
            let mut now = lock(&self.signed.now);
            if now.get(id).is_none_or(|old| old.refresh != *used) {
                return false;
            }
            match &new {
                Some(new) => _ = now.insert(id.to_string(), new.clone()),
                None => _ = now.remove(id),
            }
        }
        if new.is_some() {
            lock(&self.signed.made).insert(id.to_string(), Instant::now());
        } else {
            crate::log::say(&format!("{source}: signed out by the service"));
        }
        lock(&self.signed.late).insert(id.to_string(), (source.to_string(), new));
        self.write_late(&mut read);
        // When they can't be read now they are in a moment.
        let _ = self.read(&mut read);
        true
    }

    /// Writes the tokens that are not on the disk yet. For who holds `files`.
    pub(super) fn write_late(&self, read: &mut Option<Stamp>) {
        if lock(&self.signed.late).is_empty() {
            return;
        }
        let written = self.keys().is_ok_and(|Keys { new, .. }| {
            *read = None;
            new.write(&self.store).is_ok()
        });
        if written {
            self.signed.written();
        }
    }

    /// Tells the service that a sign-in is over. It goes on when nobody waits for what comes back. None: there is nothing to tell.
    /// `client`: the user's own app that they were given to, if it was one.
    pub fn revoke(&self, source: &str, client: &str, tokens: Tokens) -> Option<Leaving> {
        // Google takes back everything the user allowed, so also a newer sign-in.
        let is_all = source == "youtube";
        let known = Arc::clone(&lock(&self.known));
        let mut own = known.iter().filter(|c| c.belongs == source);
        if is_all && own.any(|c| self.signed.is_in(&c.id)) {
            return None;
        }
        let busy = Busy::of(&self.signed.leaving);
        let (source, client) = (source.to_string(), client.to_string());
        Some(self.handle().spawn(async move {
            let _busy = busy;
            accounts::revoke(&source, &client, &tokens).await
        }))
    }
}

#[test]
fn a_refresh_is_tried_again_after_ten_minutes_at_the_latest() {
    let waits = [0, 1, 4, 5, 200].map(|times| wait_after(times).as_secs());
    assert_eq!(waits, [30, 60, 480, 600, 600]);
}
