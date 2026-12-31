//! Themely, the shop for packages. This server asks it, and no page does. What it says is believed when it is signed: its keys, its catalog,
//! and its word for each package. What it only shows, such as texts and prices, decides nothing.
//!
//! What was heard last is kept, so the shop can be looked at without a network. It is asked for again when somebody looks at it, or when it is
//! needed and older than six hours. `tools/themely/README.md` has all of it as it goes over the wire.
mod account;
mod ask;
mod get;
mod kept;
mod off;
mod pictures;
mod publish;
mod shelf;
mod trying;
mod updates;

pub use ask::page;
pub use publish::{Thing, ToLook};

use crate::connections::Saved;
use crate::packages::{self, Named, Packages, sentences};
use crate::store::Store;
use crate::{clock, lock, log};
use account::Account;
use ask::How;
use kept::{Kept, Seen};
use publish::Sender;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sidegrid_formats::signed::{
    self, About, Catalog, Keys, Listed, Market, Pulled, Reviewed, State, Timestamp, Version, What,
    Wrong,
};
use sidegrid_sources::asking::{Pace, is_no_host};
use std::collections::BTreeSet;
use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::{Notify, Semaphore};
pub use trying::Tried;
use trying::Trying;
use updates::Updates;
pub use updates::{AGAIN, waits};

const KEYS: (What, &str, &str) = (What::Keys, "/api/v1/keys", "x-key-list-sequence");
const CATALOG: (What, &str, &str) = (What::Catalog, "/api/v2/catalog", "x-catalog-sequence");
const SHELF: &str = "/api/v2/shelf.json";
const LARGEST_KEYS: usize = 256 * 1024;
const LARGEST: usize = 16 * 1024 * 1024;
/// So long nobody asks again: Themely's own answers are kept that long on the way.
const JUST: Duration = Duration::from_secs(60);
const LONG: Duration = Duration::from_secs(6 * 3600);
/// The word in `SIDEGRID_SOURCES` for it.
pub const NAME: &str = "themely";

/// Why there is nothing from Themely.
#[derive(Debug)]
pub enum Not {
    /// It can't be asked now: why, in a few words.
    Away(String),
    /// It was asked too often, and says so.
    Often,
    /// It wanted to be left alone for a while, and that isn't over.
    Wait,
    /// It is bought, and was downloaded as often as one purchase allows. Waiting doesn't help.
    Limit(String),
    /// What came isn't believed.
    Wrong(Wrong),
    /// The catalog is past its date.
    Old,
    Missing,
    /// This costs something, and nobody is signed in.
    SignIn(String),
    /// The same, and Themely doesn't take the sign-in any more.
    SignInAgain(String),
    /// This costs something, and isn't bought.
    Buy(String),
    /// The same, because it was paid back.
    Back(String),
    /// Themely took it back: why.
    Pulled(String),
    /// It is a file with a plugin that Themely didn't sign, or whether it did can't be asked now.
    Unsigned {
        is_known: bool,
    },
    /// Nobody is signed in to send packages, or not any more.
    NoSender,
    /// What was looked at can't be sent any more: why. It has to be looked at again.
    NoLook(&'static str),
    /// There is one by this name on Themely, and only the author knows whether this is its next version.
    IsNext(String),
    Say(String),
    /// What was got can't be installed.
    Package(packages::Not),
    Failed,
}

impl Not {
    /// Whether all else that Themely is asked now would go the same way.
    fn is_of_all(&self) -> bool {
        match self {
            Self::Often | Self::Wait => true,
            Self::Away(why) => is_no_host(why),
            _ => false,
        }
    }
}

impl From<packages::Not> for Not {
    fn from(why: packages::Not) -> Self {
        Self::Package(why)
    }
}

impl fmt::Display for Not {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        const FOLDER: &str =
            "If you are making it yourself, type its folder in the Marketplace instead.";
        match self {
            Self::Away(_) => f.write_str("Themely can't be reached now. Try again later."),
            Self::Often | Self::Wait => f.write_str("Themely rate limit reached. Try again later."),
            Self::Limit(title) => write!(
                f,
                "You have downloaded {title} as often as Themely allows for one purchase, and waiting doesn't change that. What is installed stays and works. Ask Themely when you need it again."
            ),
            Self::Wrong(why) => write!(f, "{why} Nothing was installed or changed."),
            Self::Old => {
                f.write_str("Catalogue expired. Select Check now in Marketplace before installing.")
            }
            Self::Missing => f.write_str("Package unavailable on Themely. Choose another."),
            Self::SignIn(title) => write!(
                f,
                "{title} costs something. Sign in to Themely first, so Sidegrid knows that it's yours."
            ),
            Self::SignInAgain(title) => write!(
                f,
                "{title} costs something, and your sign-in to Themely ran out or was taken back there. Sign in again."
            ),
            Self::Buy(title) => write!(f, "{title} isn't bought with this account on Themely."),
            Self::Back(title) => write!(
                f,
                "{title} was refunded. Installed copies still work, but you can't install or update it."
            ),
            Self::Pulled(why) => {
                let why = why.trim_end_matches('.');
                write!(
                    f,
                    "Themely withdrew this version. Choose another. Details: {why}."
                )
            }
            Self::Unsigned { is_known: true } => write!(
                f,
                "Unsigned plugin. The package file can't be installed. {FOLDER}"
            ),
            Self::Unsigned { is_known: false } => write!(
                f,
                "Can't verify the plugin signature with Themely. Try again later. {FOLDER}"
            ),
            Self::NoSender => f.write_str("Sign in to Themely to send packages first."),
            Self::NoLook(say) => f.write_str(say),
            Self::Say(say) | Self::IsNext(say) => f.write_str(say),
            Self::Package(_) | Self::Failed => f.write_str("Something went wrong."),
        }
    }
}

fn away(why: &str) -> Not {
    Not::Away(why.into())
}

pub struct Shop {
    store: Arc<Store>,
    /// Whether Themely may be asked at all. A test that doesn't have one of its own never asks the real one.
    is_on: bool,
    account: Arc<Account>,
    sender: Arc<Sender>,
    seen: Arc<Mutex<Option<Arc<Seen>>>>,
    /// Held while somebody asks. In it is what is kept as it came, once that was read.
    asking: tokio::sync::Mutex<Option<(Kept, Market)>>,
    fetching: Semaphore,
    updates: Arc<Updates>,
    trying: Trying,
    /// Something is installed or off that wasn't before, and nobody who asked for it tells the displays.
    changed: Notify,
    /// The package that Themely was asked last to sign again, by its id.
    last_again: Mutex<Option<String>>,
    /// Not all of those could be asked for at the last look, so the next one comes sooner.
    is_left: AtomicBool,
    left: Notify,
}

/// The version that this is the file of, when something may be installed from the catalog now.
fn known<'a>(seen: &'a Seen, sum: &str) -> Option<(&'a Listed, &'a Version)> {
    let is_current = seen.catalog.is_current(Timestamp::now());
    let all = seen.catalog.packages.iter().filter(|_| is_current);
    let mut all = all.flat_map(|own| own.versions.iter().map(move |version| (own, version)));
    all.find(|(_, version)| version.sha256 == sum)
}

fn pulled<'a>(seen: Option<&'a Arc<Seen>>, id: &str, version: &str) -> Option<&'a Pulled> {
    seen?.catalog.package(id)?.pulled(version)
}

/// Whether Themely still says yes to all of these: no version was pulled, and no key was taken back that signed one.
fn is_good(seen: Option<&Arc<Seen>>, all: &[Named]) -> Result<(), Not> {
    for own in all {
        let Some(word) = &own.word else {
            match pulled(seen, &own.id, &own.version) {
                Some(pulled) => return Err(Not::Pulled(pulled.reason.clone())),
                None => continue,
            }
        };
        // It was believed when this was got, so something else is known since.
        let Some(seen) = seen else {
            let say = "What Themely said of this doesn't hold any more, and it can't be asked now. Choose it again later.";
            return Err(Not::Say(say.into()));
        };
        let about = About {
            id: &own.id,
            version: &own.version,
            file: &own.file,
        };
        let word = word.to_string();
        if let Some(off) = signed::off(&about, word.as_bytes(), &seen.keys, Some(&seen.catalog)) {
            return Err(match off.state {
                State::Pulled => Not::Pulled(off.why),
                State::Unvouched => Not::Say(format!(
                    "Package verification failed. Nothing installed. {} Select the package again.",
                    off.why
                )),
            });
        }
    }
    Ok(())
}

impl Shop {
    pub fn open(store: Arc<Store>, saved: Arc<Saved>, is_on: bool) -> Self {
        Self {
            account: Account::open(Arc::clone(&store), saved),
            sender: Arc::new(Sender::new(Arc::clone(&store))),
            updates: Arc::new(Updates::new(Arc::clone(&store))),
            trying: Trying::default(),
            changed: Notify::new(),
            last_again: Mutex::default(),
            is_left: AtomicBool::default(),
            left: Notify::new(),
            store,
            is_on,
            seen: Arc::default(),
            asking: tokio::sync::Mutex::default(),
            fetching: Semaphore::new(pictures::AT_ONCE),
        }
    }

    /// What is believed of what was heard last.
    async fn kept(&self) -> Option<Arc<Seen>> {
        let seen = lock(&self.seen).clone();
        if seen.is_some() {
            return seen;
        }
        self.begun(&mut *self.asking.lock().await).await;
        lock(&self.seen).clone()
    }

    /// Reads what is kept, the first time.
    async fn begun<'a>(
        &self,
        asking: &'a mut Option<(Kept, Market)>,
    ) -> Option<&'a mut (Kept, Market)> {
        if asking.is_none() {
            let store = Arc::clone(&self.store);
            let read = move || store.within(|root| (Kept::read(root), kept::numbers(root)));
            let read = tokio::task::spawn_blocking(read).await.ok()?;
            *lock(&self.seen) = read.0.believed(&read.1).ok().map(Arc::new);
            *asking = Some(read);
        }
        asking.as_mut()
    }

    /// What is believed now. It is asked for again when it was heard longer ago than `age`, and when that didn't go: why.
    async fn look(&self, age: Duration, pace: Pace) -> (Option<Arc<Seen>>, Option<Not>) {
        let is_new = |seen: &Arc<Seen>| seen.is_within(age);
        if let Some(seen) = self.kept().await.filter(is_new) {
            return (Some(seen), None);
        }
        let mut asking = self.asking.lock().await;
        // Somebody else may have asked meanwhile.
        let seen = lock(&self.seen).clone();
        if seen.as_ref().is_some_and(is_new) {
            return (seen, None);
        }
        let why = if !self.is_on {
            Some(self.is_off())
        } else if let Some((kept, numbers)) = self.begun(&mut asking).await {
            self.ask(kept, numbers, pace).await.err()
        } else {
            Some(Not::Failed)
        };
        if let Some(why) = &why {
            log::say(&format!("Themely's catalog isn't new: {why:?}"));
        }
        (lock(&self.seen).clone(), why)
    }

    /// The keys, then the catalog, then what is shown.
    async fn ask(&self, kept: &mut Kept, numbers: &mut Market, pace: Pace) -> Result<(), Not> {
        let how = How {
            pace,
            largest: LARGEST_KEYS,
            known: None,
            token: None,
            is_file: false,
        };
        let keys = Arc::new(ask_keys(kept, numbers, how).await?);
        let how = How {
            largest: LARGEST,
            ..how
        };
        let done = ask_catalog(kept, numbers, &keys, how).await;
        // Whatever came of that, the keys count from now on: what one signed that was taken back isn't believed any more.
        let seen = kept.believed(numbers).ok().map(Arc::new);
        (*lock(&self.seen)).clone_from(&seen);
        // It is no reason to believe the rest any less, or to have it wait.
        let is_left = self.signed_again(&keys, seen.as_ref(), how).await;
        self.is_left.store(is_left, Ordering::Release);
        if is_left {
            self.left.notify_one();
        }
        let (store, kept, numbers) = (Arc::clone(&self.store), kept.clone(), numbers.clone());
        let write = move || {
            let catalog = seen.as_ref().map(|seen| &seen.catalog);
            let noted = off::note(&store, &numbers, &keys, catalog);
            store.within(|root| kept.write(root));
            if let Some(seen) = seen {
                let shown = seen.shelf.values().flat_map(|own| own.pictures());
                let shown: BTreeSet<_> = shown.map(str::to_string).collect();
                pictures::tidy(&store, &shown);
            }
            noted
        };
        let noted = tokio::task::spawn_blocking(write).await;
        let noted = noted.map_err(|_| Not::Failed)?;
        if noted.map_err(packages::Not::from)? {
            self.changed.notify_one();
        }
        done
    }

    /// The shop as the studio shows it, as `WireMarket`. `is_now`: somebody pressed for it.
    pub async fn told(&self, is_now: bool) -> Value {
        let (seen, why) = match is_now {
            true => self.look(Duration::ZERO, Pace::Person).await,
            false => self.look(JUST, Pace::Waits).await,
        };
        told_of(seen, why)
    }

    /// The same as it was heard last. Nobody is asked, so there is no wait.
    pub async fn told_as_kept(&self) -> Value {
        told_of(self.kept().await, None)
    }

    fn is_off(&self) -> Not {
        away("it isn't to be asked")
    }

    /// The user's account there, as `WireMarketAccount`. `is_now`: Themely is asked what it bought.
    pub async fn account(&self, is_now: bool) -> Result<Value, Not> {
        if is_now && self.is_on {
            self.account.look(Pace::Person).await;
        }
        self.account.told().await
    }

    /// Begins a sign-in. What the user has to do for it is in what is told.
    pub async fn sign_in(&self) -> Result<Value, Not> {
        if !self.is_on {
            return Err(self.is_off());
        }
        self.account.sign_in().await?;
        self.account.told().await
    }

    pub async fn sign_out(&self) -> Result<Value, Not> {
        self.account.sign_out().await?;
        self.account.told().await
    }

    /// Gets the newest version of this package with what it needs, and gives what the user is asked, as `WireOffer`.
    pub async fn offer(&self, packages: &Arc<Packages>, id: &str) -> Result<Value, Not> {
        let seen = self.current().await?;
        let wanted = get::wanted(&seen, id)?;
        self.offer_of(packages, &seen, wanted, None).await
    }

    /// What Themely says now, when something may be got from it.
    async fn current(&self) -> Result<Arc<Seen>, Not> {
        let (seen, why) = self.look(JUST, Pace::Person).await;
        if let Some(why) = why {
            return Err(why);
        }
        let seen = seen.ok_or(Not::Failed)?;
        match seen.catalog.is_current(Timestamp::now()) {
            true => Ok(seen),
            false => Err(Not::Old),
        }
    }

    /// Looks at a file that somebody has. One that Themely signed is known by its sum, and is offered as if it came from there.
    pub async fn offer_file(
        &self,
        packages: &Arc<Packages>,
        file: impl AsRef<[u8]> + Send + Sync + 'static,
    ) -> Result<Value, Not> {
        let file = Arc::new(file);
        let own = Arc::clone(&file);
        let sum = move || {
            let bytes = (*own).as_ref();
            // A screen or a theme by itself was never on Themely.
            let is_package = bytes.starts_with(b"PK");
            is_package.then(|| crate::store::disk::hex(&Sha256::digest(bytes)))
        };
        let sum = tokio::task::spawn_blocking(sum).await;
        let sum = sum.map_err(|_| Not::Failed)?;
        let mut seen = None;
        if let Some(sum) = &sum {
            seen = self.look(LONG, Pace::Waits).await.0;
            if let Some(found) = self.offer_known(packages, seen.as_ref(), sum, &file).await {
                return found;
            }
        }
        let (own, bytes) = (Arc::clone(packages), Arc::clone(&file));
        let looked = tokio::task::spawn_blocking(move || own.offer((*bytes).as_ref())).await;
        match looked.map_err(|_| Not::Failed)? {
            Err(packages::Not::Unsigned { id, version }) => {
                // It can be newer than what is kept here.
                let (seen, why) = self.look(JUST, Pace::Person).await;
                let sum = sum.unwrap_or_default();
                if let Some(found) = self.offer_known(packages, seen.as_ref(), &sum, &file).await {
                    return found;
                }
                if let Some(pulled) = pulled(seen.as_ref(), &id, &version) {
                    return Err(Not::Pulled(pulled.reason.clone()));
                }
                let is_current = |seen: &Arc<Seen>| seen.catalog.is_current(Timestamp::now());
                let is_known = why.is_none() && seen.as_ref().is_some_and(is_current);
                Err(Not::Unsigned { is_known })
            }
            Ok(told) => {
                let text = |key: &str| told[key].as_str().unwrap_or_default();
                let Some(pulled) = pulled(seen.as_ref(), text("id"), text("version")) else {
                    return Ok(told);
                };
                let (own, name) = (Arc::clone(packages), text("offer").to_string());
                let _ = tokio::task::spawn_blocking(move || own.forget(&name)).await;
                Err(Not::Pulled(pulled.reason.clone()))
            }
            Err(why) => Err(why.into()),
        }
    }

    /// Waits until something of the packages is another one than the displays and the plugins know.
    pub async fn has_changed(&self) {
        self.changed.notified().await;
    }

    /// Waits until the next look has to come sooner than usual.
    pub async fn has_more_to_ask(&self) {
        self.left.notified().await;
    }

    /// Whether nothing of this offer was taken back while the user thought about it, by what was heard last. When something was, it is gone.
    pub async fn is_still_good(&self, packages: &Arc<Packages>, name: &str) -> Result<(), Not> {
        let named = packages.named(name);
        // From a folder of this PC: Themely has nothing to say of that, and may be long in answering another question.
        if named.is_empty() {
            return Ok(());
        }
        let Err(why) = is_good(self.kept().await.as_ref(), &named) else {
            return Ok(());
        };
        let (own, name) = (Arc::clone(packages), name.to_string());
        let _ = tokio::task::spawn_blocking(move || own.forget(&name)).await;
        Err(why)
    }

    /// None: Themely doesn't know this file, or can't be asked for its word now.
    async fn offer_known(
        &self,
        packages: &Arc<Packages>,
        seen: Option<&Arc<Seen>>,
        sum: &str,
        file: &Arc<impl AsRef<[u8]>>,
    ) -> Option<Result<Value, Not>> {
        let seen = seen?;
        let found = known(seen, sum)?;
        let bytes = (**file).as_ref().to_vec();
        match self.offer_of(packages, seen, found, Some(bytes)).await {
            Err(Not::Away(_) | Not::Often | Not::Wait) => None,
            done => Some(done),
        }
    }
}

/// The keys. What the kept ones are known by is only sent while they are still believed: they are used when Themely says that they are
/// still right.
async fn ask_keys(kept: &mut Kept, numbers: &mut Market, how: How<'_>) -> Result<Keys, Not> {
    let highest = numbers.keys;
    let read = |bytes: &[u8], minisig: &str| Keys::read(bytes, minisig, highest);
    let own = &kept.keys;
    let believed = read(own.body.as_bytes(), &own.minisig).ok();
    let known = own.etag.clone().filter(|_| believed.is_some());
    let how_new = How {
        known: known.as_deref(),
        ..how
    };
    let keys = match ask::signed(KEYS, how_new, read).await? {
        Some((keys, own)) => {
            kept.keys = own;
            keys
        }
        None => believed.ok_or(Not::Failed)?,
    };
    numbers.keys = keys.sequence;
    Ok(keys)
}

/// The catalog, and what is shown of it. What is kept stays when it can't be had, or isn't believed.
async fn ask_catalog(
    kept: &mut Kept,
    numbers: &mut Market,
    keys: &Keys,
    how: How<'_>,
) -> Result<(), Not> {
    let highest = &numbers.catalog;
    let read = |bytes: &[u8], minisig: &str| Catalog::read(bytes, minisig, keys, highest);
    let own = &kept.catalog;
    let is_good = read(own.body.as_bytes(), &own.minisig).is_ok();
    let known = own.etag.clone().filter(|_| is_good);
    let how_new = How {
        known: known.as_deref(),
        ..how
    };
    if let Some((catalog, own)) = ask::signed(CATALOG, how_new, read).await? {
        numbers.saw(&catalog);
        kept.catalog = own;
    }
    kept.asked = clock::millis();
    // Without it there are no pictures and prices, and all the rest is as it was.
    // A kept one that can't be read is asked for whole, or "still right" would keep it.
    let is_read = shelf::read(kept.shelf.as_bytes()).is_some();
    let known = kept.shelf_etag.clone().filter(|_| is_read);
    let how_new = How {
        known: known.as_deref(),
        ..how
    };
    if let Ok(said) = ask::get(SHELF, how_new).await
        && said.status == 200
    {
        let etag = said.header("etag").map(str::to_string);
        if let Ok(shelf) = String::from_utf8(said.body)
            && shelf::read(shelf.as_bytes()).is_some()
        {
            kept.shelf = shelf;
            kept.shelf_etag = etag;
        }
    }
    Ok(())
}

/// As `WireMarket`. `why`: it couldn't be asked for again.
fn told_of(seen: Option<Arc<Seen>>, why: Option<Not>) -> Value {
    let is_old = |seen: &Arc<Seen>| !seen.catalog.is_current(Timestamp::now());
    let mut told = json!({
        "packages": seen.as_ref().map(all).unwrap_or_default(),
        "old": seen.as_ref().is_some_and(is_old),
    });
    if let Some(seen) = &seen {
        told["asked"] = seen.asked.into();
    }
    if let Some(why) = why {
        told["say"] = why.to_string().into();
    }
    told
}

/// Every package that has a version, as `WireMarketPackage`.
fn all(seen: &Arc<Seen>) -> Vec<Value> {
    let title = |id: &str| seen.catalog.package(id).map(|own| own.title.clone());
    let one = |own: &Listed| {
        let version = get::newest(own).ok().or_else(|| own.latest())?;
        let needs = version.needs.packages.iter().map(|(id, oldest)| {
            json!({ "id": id, "title": title(id).unwrap_or_else(|| id.clone()), "version": oldest })
        });
        let mut told = json!({
            "id": own.id, "title": own.title, "publisher": own.author.login, "verified": own.author.verified,
            "kinds": own.kinds, "version": version.version, "size": version.size, "moves": version.moves,
            "may": sentences(&version.may), "needs": needs.collect::<Vec<_>>(),
            "reviewed": match version.review_level { Reviewed::Automated => "program", Reviewed::Reviewed => "person" },
        });
        if !get::works(version) {
            told["sidegrid"] = version.needs.sidegrid.clone().into();
        }
        if trying::can_be_tried(seen, own, version) {
            told["tries"] = true.into();
        }
        if let Some(shown) = seen.shelf.get(&own.id) {
            told["shown"] = shown.told();
        }
        Some(told)
    };
    seen.catalog.packages.iter().filter_map(one).collect()
}
