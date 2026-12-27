//! Newer versions of what came from Themely. What wants nothing more than the one that is here goes in by itself, one after the other. What
//! wants more, or can't be had without the user, waits and says so. What isn't from Themely, or was changed by the user, is left alone.
use super::account::Token;
use super::get::By;
use super::{Not, Seen, Shop, get, is_good, lock};
use crate::http::answer::Wrong;
use crate::packages::{
    self, Named, Packages, Signed, Updated, Word, compare, installed_now, own_version, whose_word,
};
use crate::stop::Stop;
use crate::store::{Store, disk};
use crate::{clock, log};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sidegrid_formats::installed::{self, Record, Use};
use sidegrid_formats::signed::{Listed, Timestamp, Version, Wrong as Unsound};
use sidegrid_sources::asking::Pace;
use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering as Order};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const FILE: &str = "cache/market/updates.json";
/// So many of those that went in are told.
const MOST_DONE: usize = 20;
/// After the start, so that nothing at the start of the PC waits for it.
pub const FIRST: Duration = Duration::from_secs(120);
pub const EVERY: Duration = super::LONG;
/// The next look after one that couldn't see everything, such as before there was a network.
pub const AGAIN: Duration = Duration::from_secs(30 * 60);

/// How long until the first look, and between two. A test can't wait for them: a debug build takes both from the environment, in
/// milliseconds.
pub fn waits() -> (Duration, Duration) {
    let given = cfg!(debug_assertions).then(|| std::env::var("SIDEGRID_MARKET_EVERY_MS").ok());
    let given = given.flatten().and_then(|ms| ms.parse().ok());
    given
        .map(Duration::from_millis)
        .map_or((FIRST, EVERY), |wait| (wait, wait))
}

/// In milliseconds. So long the same file isn't got again after something was wrong in it, and after so long the user is told of one that
/// doesn't go in.
const DAY: u64 = 24 * 60 * 60 * 1000;

const ASKS: &str = "It asks for something first, so it waits for your yes.";
const CHANGED: &str = "Its files were changed here, so it isn't updated by itself.";

/// Why a newer version isn't in.
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Held {
    /// It wants more, or there is something else to say yes to.
    Asks,
    /// It costs something, and nobody is signed in.
    Account,
    /// It costs something, and isn't bought with this account, or was paid back. Nobody is reminded of that.
    Unbought,
    /// The user changed the one that is here.
    Changed,
    /// Something seems to be wrong in the package itself, so the same file goes no better at the next look. It can have been this PC all the
    /// same, or a package that it needs, so that isn't forever.
    Broken,
    Failed,
}

/// What came of a newer version. It counts for as long as the same one is here, and the same one is the newest.
#[derive(Clone, Serialize, Deserialize)]
struct Tried {
    /// What is here, by the number of its folder.
    here: String,
    /// The newer one, by its file.
    file: String,
    held: Held,
    say: String,
    /// When that was, in milliseconds since 1970.
    at: u64,
    /// Since when nothing newer goes in for the one that is here.
    since: u64,
    /// The Sidegrid that tried it.
    by: String,
}

impl Tried {
    fn is_failure(&self) -> bool {
        matches!(self.held, Held::Broken | Held::Failed)
    }

    /// Whether it is left alone at a look at this time.
    fn is_over(&self, now: u64, is_pressed: bool) -> bool {
        match self.held {
            Held::Asks => true,
            Held::Broken => {
                let is_new = now.checked_sub(self.at).is_some_and(|since| since < DAY);
                !is_pressed && is_new && self.by == own_version()
            }
            _ => false,
        }
    }

    /// Whether it has failed for so long that the user is told.
    fn is_long(&self, now: u64) -> bool {
        self.is_failure() && now.saturating_sub(self.since) >= DAY
    }

    /// It is the next one after this: another file that fails too makes the wait no shorter.
    fn after(mut self, last: Option<&Self>) -> Self {
        let is_same = |last: &&Self| last.here == self.here && last.is_failure();
        if let Some(last) = last.filter(is_same).filter(|_| self.is_failure()) {
            self.since = last.since.min(self.since);
        }
        self
    }
}

#[derive(Clone, Serialize, Deserialize)]
struct Done {
    id: String,
    title: String,
    before: String,
    version: String,
    at: u64,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Noted {
    tried: BTreeMap<String, Tried>,
    /// Those that went in by themselves, the last one first.
    done: Vec<Done>,
}

pub struct Updates {
    store: Arc<Store>,
    /// None: it wasn't read yet.
    noted: Mutex<Option<Noted>>,
    is_looking: Arc<AtomicBool>,
    /// Why the last look didn't go.
    said: Mutex<Option<String>>,
}

/// While this is there, a look goes on.
pub struct Looking(Arc<AtomicBool>);

impl Drop for Looking {
    fn drop(&mut self) {
        self.0.store(false, Order::Release);
    }
}

/// One that is installed, with whose word there is for it.
struct Here {
    id: String,
    own: Record,
    word: Word,
    is_off: bool,
    /// Its files were found to be others.
    is_changed: bool,
}

/// All that are used, or would be. Those that somebody was simply given come from nobody, and have no newer version.
fn all_here(root: &Path) -> Vec<Here> {
    let list = installed_now(root).unwrap_or_default().packages.into_iter();
    let here = list.filter(|(id, own)| {
        own.was_here() && !id.starts_with("shared.") && root.join("packages").join(id).is_dir()
    });
    let one = |(id, own): (String, Record)| Here {
        word: whose_word(root, &id, &own),
        is_off: installed::off(root, &id).is_some(),
        is_changed: installed::is_known_changed(root, &id),
        id,
        own,
    };
    here.map(one).collect()
}

/// What there is for one of them.
enum Newest<'a> {
    /// Themely doesn't have it any more.
    Gone,
    Here,
    Newer(&'a Listed, &'a Version),
    /// There is a newer one, and it needs a newer Sidegrid than this.
    Later(&'a Version),
}

fn newest<'a>(seen: &'a Seen, id: &str, own: &Record) -> Newest<'a> {
    let Some(listed) = seen.catalog.package(id) else {
        return Newest::Gone;
    };
    let is_newer =
        |version: &&Version| compare(&version.version, &own.version) == Ordering::Greater;
    if let Some(version) = get::newest(listed).ok().filter(is_newer) {
        return Newest::Newer(listed, version);
    }
    listed
        .latest()
        .filter(is_newer)
        .map_or(Newest::Here, Newest::Later)
}

/// What the user is told of why it isn't in. This is the one place that says what a package that costs something needs.
fn held(why: Not) -> (Held, String) {
    use packages::Not as In;
    let held = match &why {
        Not::SignIn(_) | Not::SignInAgain(_) => {
            return (Held::Account, "Sign in to update.".into());
        }
        Not::Buy(_) | Not::Back(_) => Held::Unbought,
        // The same file goes no better at the next look.
        Not::Wrong(Unsound::Folder)
        | Not::Limit(_)
        | Not::Package(
            In::Package(..) | In::Loose(..) | In::Export(..) | In::Unsigned { .. } | In::Say(_),
        ) => Held::Broken,
        _ => Held::Failed,
    };
    (held, Wrong::from(why).into_say())
}

impl Updates {
    pub fn new(store: Arc<Store>) -> Self {
        Self {
            store,
            noted: Mutex::default(),
            is_looking: Arc::default(),
            said: Mutex::default(),
        }
    }

    fn noted(&self) -> Noted {
        let mut noted = lock(&self.noted);
        let read = || {
            let read = |root: &Path| disk::read(root, &root.join(FILE)).ok().flatten();
            let bytes = self.store.within(read);
            bytes.and_then(|bytes| serde_json::from_slice(&bytes).ok())
        };
        let own = noted.get_or_insert_with(|| read().unwrap_or_default());
        own.clone()
    }

    fn note(&self, change: impl FnOnce(&mut Noted)) {
        let mut new = self.noted();
        change(&mut new);
        let bytes = serde_json::to_vec(&new).unwrap_or_default();
        *lock(&self.noted) = Some(new);
        let write = |root: &Path| disk::write(root, &root.join(FILE), &bytes);
        if let Err(why) = self.store.within(write) {
            log::say(&format!("what was updated can't be kept: {why}"));
        }
    }

    /// Whether they go in by themselves.
    fn is_by_itself(&self) -> bool {
        let settings = self.store.settings(Duration::ZERO).0;
        let own = settings.updates.and_then(|updates| updates.packages);
        own.unwrap_or(true)
    }

    /// Those that a look has to go on with: there is a newer one, and nobody has to do anything first, as far as is known. `is_pressed`:
    /// somebody wants it tried again.
    fn wanted(&self, seen: &Seen, is_pressed: bool) -> Vec<String> {
        let (all, noted, now) = (self.store.within(all_here), self.noted(), clock::millis());
        let is_wanted = |here: &&Here| {
            let Newest::Newer(_, version) = newest(seen, &here.id, &here.own) else {
                return false;
            };
            let tried = tried(&noted, here, version);
            let is_over = tried.is_some_and(|own| own.is_over(now, is_pressed));
            matches!(here.word, Word::Theirs(_)) && !is_over
        };
        all.iter()
            .filter(is_wanted)
            .map(|here| here.id.clone())
            .collect()
    }

    /// This one as it is now, when it may still be updated by itself, and whether its files are what was installed.
    fn one(&self, id: &str) -> Option<(Here, Result<bool, Use>)> {
        let mut all = self.store.within(all_here).into_iter();
        let own = all.find(|here| here.id == id)?;
        let is_theirs = matches!(own.word, Word::Theirs(_));
        let own = (is_theirs && self.is_by_itself()).then_some(own)?;
        let is_untouched = self.store.within(|root| installed::is_untouched(root, id));
        Some((own, is_untouched))
    }

    /// How each of them stands, as `WireMarketUpdates`. `is_in`: somebody is signed in.
    fn told(&self, seen: Option<&Seen>, is_looking: bool, is_in: bool) -> Value {
        let (all, noted) = (self.store.within(all_here), self.noted());
        let (is_by_itself, say) = (self.is_by_itself(), lock(&self.said).clone());
        // One that is off or was changed isn't as it should be, whatever its version is.
        let mut is_whole = say.is_none()
            && seen.is_some_and(|seen| {
                seen.catalog.is_current(Timestamp::now()) && seen.is_within(EVERY + AGAIN)
            })
            && !all.iter().any(|here| here.is_off || here.is_changed);
        let (mut waits, mut packages, now) = (0, Vec::new(), clock::millis());
        for here in &all {
            let Some((state, version, say)) = standing(seen, here, &noted, is_in) else {
                is_whole = false;
                continue;
            };
            is_whole &= matches!(state, "newest" | "own" | "gone");
            // An update that stays out can be one that matters.
            let is_long = |own: &Tried| state == "failed" && own.is_long(now);
            let is_waiting = matches!(state, "asks" | "account")
                || version.is_some_and(|version| tried(&noted, here, version).is_some_and(is_long));
            waits += u32::from(is_waiting || (state == "newer" && !is_by_itself));
            let mut told = json!({ "id": here.id, "state": state });
            if let Some(version) = version {
                told["version"] = version.version.as_str().into();
            }
            if !say.is_empty() {
                told["say"] = say.into();
            }
            packages.push(told);
        }
        let mut told = json!({
            "looking": is_looking, "current": is_whole, "waits": waits,
            "stopped": all.iter().filter(|here| here.is_off).count(),
            "packages": packages, "done": noted.done,
        });
        if let Some(seen) = seen {
            told["asked"] = seen.asked.into();
        }
        if let Some(say) = say {
            told["say"] = say.into();
        }
        told
    }
}

fn tried<'a>(noted: &'a Noted, here: &Here, version: &Version) -> Option<&'a Tried> {
    let own = noted.tried.get(&here.id);
    own.filter(|own| own.here == here.own.folder && own.file == version.sha256)
}

type Standing<'a> = (&'static str, Option<&'a Version>, String);

/// None: nobody can say, because nothing was ever heard.
fn standing<'a>(
    seen: Option<&'a Seen>,
    here: &Here,
    noted: &Noted,
    is_in: bool,
) -> Option<Standing<'a>> {
    match here.word {
        Word::Nobodys => {
            let say = "Themely hasn't signed it as it is here, so it doesn't update by itself.";
            return Some(("own", None, say.into()));
        }
        Word::Unread | Word::Damaged => {
            let say = "What Themely said of it can't be read, so it doesn't update by itself.";
            return Some(("failed", None, say.into()));
        }
        Word::Theirs(_) => {}
    }
    Some(match newest(seen?, &here.id, &here.own) {
        Newest::Here => ("newest", None, String::new()),
        Newest::Gone => {
            let say = "Themely doesn't have it any more, so nothing newer comes.";
            ("gone", None, say.into())
        }
        Newest::Later(version) => {
            let needs = version.needs.sidegrid.as_deref().unwrap_or_default();
            let say = format!(
                "Version {} needs Sidegrid {needs} or newer. This is {}.",
                version.version,
                own_version()
            );
            ("later", Some(version), say)
        }
        Newest::Newer(_, version) => match tried(noted, here, version) {
            None => ("newer", Some(version), String::new()),
            // Somebody has signed in since, and the next look tries it.
            Some(own) if own.held == Held::Account && is_in => {
                ("newer", Some(version), String::new())
            }
            Some(own) => {
                let state = match own.held {
                    Held::Asks => "asks",
                    Held::Account => "account",
                    Held::Changed => "changed",
                    Held::Unbought => "unbought",
                    Held::Broken | Held::Failed => "failed",
                };
                (state, Some(version), own.say.clone())
            }
        },
    })
}

impl Shop {
    /// For who begins a look. None: one goes on already.
    pub fn begins_to_look(&self) -> Option<Looking> {
        let is_looking = &self.updates.is_looking;
        let is_first = !is_looking.swap(true, Order::AcqRel);
        is_first.then(|| Looking(Arc::clone(is_looking)))
    }

    /// How the packages stand, as `WireMarketUpdates`. Themely isn't asked for this.
    pub async fn updates(&self) -> Result<Value, Not> {
        // First of all: a look that ends while the rest is read isn't over yet for who asks, or what it found would be missing.
        let is_looking = self.updates.is_looking.load(Order::Acquire);
        let (own, seen) = (Arc::clone(&self.updates), self.kept().await);
        let is_in = matches!(self.account.token().await, Ok(Token::In(_)));
        let told =
            tokio::task::spawn_blocking(move || own.told(seen.as_deref(), is_looking, is_in));
        told.await.map_err(|_| Not::Failed)
    }

    /// Whether a package of Themely's is installed: only then is it asked by itself, for a newer version and for what was taken back.
    pub async fn has_theirs(&self) -> bool {
        let store = Arc::clone(&self.updates.store);
        // With a list that can't be read just now there may be one.
        let look = move || {
            store.within(|root| {
                installed_now(root).is_err()
                    || all_here(root)
                        .iter()
                        .any(|own| !matches!(own.word, Word::Nobodys))
            })
        };
        tokio::task::spawn_blocking(look).await.unwrap_or(true)
    }

    /// Looks for newer versions, and puts in those that nobody has to be asked about, one after the other. False: Themely couldn't be
    /// asked for all of it, or isn't believed, so it is to be tried again before long.
    pub async fn update(
        &self,
        packages: &Arc<Packages>,
        pace: Pace,
        stop: &Stop,
        _: Looking,
    ) -> bool {
        let age = match pace {
            Pace::Person => Duration::ZERO,
            _ => super::JUST.min(waits().1),
        };
        let (seen, why) = self.look(age, pace).await;
        let is_old = |seen: &Arc<Seen>| !seen.catalog.is_current(Timestamp::now());
        let why = why.or_else(|| seen.as_ref().is_some_and(is_old).then_some(Not::Old));
        let is_fine = why.is_none();
        *lock(&self.updates.said) = why.map(|why| Wrong::from(why).into_say());
        let Some(seen) = seen.filter(|_| is_fine) else {
            return false;
        };
        let (own, all) = (Arc::clone(&self.updates), Arc::clone(&seen));
        let is_pressed = pace == Pace::Person;
        let wanted = tokio::task::spawn_blocking(move || own.wanted(&all, is_pressed)).await;
        let wanted = wanted.unwrap_or_default();
        let is_free = |id: &String| seen.shelf.get(id).is_some_and(|own| own.is_free());
        if !wanted.iter().all(is_free) {
            // What was bought since the last time goes in too.
            self.account.look(pace).await;
        }
        for id in wanted {
            if stop.begun() {
                break;
            }
            if !self.update_one(packages, id).await {
                return false;
            }
        }
        !self.is_left.load(Order::Acquire)
    }

    /// False: Themely can't be asked for the others either.
    async fn update_one(&self, packages: &Arc<Packages>, id: String) -> bool {
        // Another one can have brought it along, and the user can have done anything meanwhile.
        let Some(seen) = self.kept().await else {
            return true;
        };
        let own = Arc::clone(&self.updates);
        let here = tokio::task::spawn_blocking(move || own.one(&id)).await;
        let Ok(Some((here, is_untouched))) = here else {
            return true;
        };
        let Newest::Newer(listed, version) = newest(&seen, &here.id, &here.own) else {
            return true;
        };
        // Before anything is downloaded for it.
        let came = match is_untouched {
            Ok(true) => self.bring(packages, &seen, (listed, version)).await,
            Ok(false) => Ok(Updated::Changed),
            Err(Use::Later) => {
                let say = "Another program holds its files. It is tried again at the next look.";
                Err(Not::Say(say.into()))
            }
            // It is gone.
            Err(_) => return true,
        };
        let goes_on = !matches!(&came, Err(why) if why.is_of_all());
        let is_in = matches!(came, Ok(Updated::Yes));
        let (title, before) = (here.own.title.clone(), here.own.version.clone());
        let held = match came {
            // The user switched it off meanwhile.
            Ok(Updated::Off) => return true,
            Ok(Updated::Yes) => None,
            Ok(Updated::Asks) => Some((Held::Asks, ASKS.into())),
            Ok(Updated::Changed) => Some((Held::Changed, CHANGED.into())),
            Err(why) => Some(held(why)),
        };
        if let Some((_, say)) = &held {
            let (id, version) = (&here.id, &version.version);
            log::say(&format!(
                "the package {id} isn't updated to {version}: {say}"
            ));
        }
        let now = clock::millis();
        let tried = held.map(|(held, say)| Tried {
            here: here.own.folder.clone(),
            file: version.sha256.clone(),
            held,
            say,
            at: now,
            since: now,
            by: own_version().into(),
        });
        let done = is_in.then(|| Done {
            id: here.id.clone(),
            title,
            before,
            version: version.version.clone(),
            at: now,
        });
        let (own, id) = (Arc::clone(&self.updates), here.id);
        let note = move || {
            own.note(|noted| {
                let last = noted.tried.remove(&id);
                let tried = tried.map(|tried| tried.after(last.as_ref()));
                noted.tried.extend(tried.map(|tried| (id, tried)));
                noted.done.splice(0..0, done);
                noted.done.truncate(MOST_DONE);
            });
        };
        let _ = tokio::task::spawn_blocking(note).await;
        self.judge().await;
        // Also when it didn't go to its end: one that it needs can be in.
        self.changed.notify_one();
        goes_on
    }

    /// Gets it with what it needs, and puts all of that in when there is nothing to ask.
    async fn bring(
        &self,
        packages: &Arc<Packages>,
        seen: &Seen,
        chosen: (&Listed, &Version),
    ) -> Result<Updated, Not> {
        let got = self.got(packages, (seen, By::Itself), chosen, None).await?;
        // It can have taken minutes.
        let named: Vec<_> = got.iter().map(named).collect();
        is_good(self.kept().await.as_ref(), &named)?;
        let (packages, own) = (Arc::clone(packages), Arc::clone(&self.updates));
        let update = move || packages.update(&got, || own.is_by_itself());
        let done = tokio::task::spawn_blocking(update).await;
        done.map_err(|_| Not::Failed)?.map_err(Not::Package)
    }
}

/// What came, as Themely names it. Its word was found to be about this very file.
fn named(own: &Signed) -> Named {
    let file = own.word["statement"]["sourceHash"].as_str();
    Named {
        id: own.id.clone(),
        version: own.version.clone(),
        file: file.unwrap_or_default().into(),
        word: Some(own.word.clone()),
    }
}

#[test]
fn what_failed_is_tried_again_the_next_day_and_told_then() {
    let tried = |held, file: &str, at| Tried {
        here: "a".into(),
        file: file.into(),
        held,
        say: String::new(),
        at,
        since: at,
        by: own_version().into(),
    };
    let own = tried(Held::Broken, "b", DAY);
    assert!(own.is_over(2 * DAY - 1, false));
    assert!(!own.is_over(2 * DAY - 1, true), "somebody pressed");
    assert!(!own.is_over(2 * DAY, false), "a day later");
    assert!(!own.is_over(DAY - 1, false), "the clock was put back");
    let other = Tried {
        by: "0.0.1".into(),
        ..own.clone()
    };
    assert!(!other.is_over(DAY, false), "by another Sidegrid");
    assert!(!tried(Held::Failed, "b", DAY).is_over(DAY, false));

    // It fails again, and so does the next file. Only one that failed is told of.
    let next = tried(Held::Failed, "c", 2 * DAY - 1).after(Some(&own));
    assert!(!next.is_long(2 * DAY - 1) && next.is_long(2 * DAY));
    let asks = tried(Held::Asks, "c", 3 * DAY).after(Some(&next));
    assert!(!asks.is_long(9 * DAY));
    let fresh = tried(Held::Failed, "d", 3 * DAY).after(Some(&asks));
    assert!(!fresh.is_long(3 * DAY));
}
