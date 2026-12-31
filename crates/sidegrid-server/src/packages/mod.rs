//! The packages: looking at one, installing it once the user said yes, and taking it away.
//!
//! What the user chose is unpacked beside where it goes and checked there. It lies there while the user thinks, and that folder is what
//! is moved into place, when it is still what was checked. Nothing in it is run.
mod give;
mod here;
mod list;
mod loose;
mod needed;
mod offer;
pub mod sent;
mod swap;
#[cfg(test)]
mod tests;
mod version;
mod vouched;
mod wrap;

pub use give::{Chosen, Ready, Search, Wanted, Which, cleaned};
pub use list::{for_backup, read as installed_now};
pub use offer::{is_new_enough, own_version, runs_code};
pub use swap::notes_in;
pub use version::compare;
pub use vouched::{Signed, Word, keep as keep_word, whose as whose_word};
pub use wrap::{Cover, short};

use crate::connections::{self, Saved};
use crate::displays::keys;
use crate::log;
use crate::plugins::Plugins;
use crate::store::{Refused, Store, disk};
use give::Given;
use here::Here;
pub use list::sentences;
use list::{BROKEN, from_backup};
use offer::{Ask, Came, Offer, Part};
use serde_json::{Value, json};
use sidegrid_formats::installed::{self, List, Record};
use sidegrid_formats::names::is_package;
use sidegrid_formats::signed::{Off, State};
use sidegrid_formats::{Finding, Known, Unpacked, check_with, clear_unpacked, unpack_in};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::Duration;
use swap::{Change, PACKAGES, PATIENCE, change};
use tokio::sync::Notify;

/// So many wait for a yes. One more, and the first one goes.
const MOST_OFFERS: usize = 4;
const CHANGED: &str = "Package disabled because its files changed. Check Marketplace.";
const MISSING: &str = "Package missing. Install it from the original file.";
const UNKNOWN: &str =
    "It wasn't installed here, so it isn't used. Install it from its file, or remove it.";
/// In the status, about the list.
const NOTE: &str = "packages";
/// The studio says this one in its Marketplace.
const UNREAD: &str = "packages-unread";
const CONNECTED: &str = "packages-connected";

/// Why nothing was installed or removed.
#[derive(Debug)]
pub enum Not {
    Files(Refused),
    /// Another program holds what it is about: said by name.
    Held(String),
    /// There is no such package, or what was chosen is not kept any more.
    Missing,
    /// The user has to say yes first.
    Ask,
    /// What is wrong in it, and how much more there is.
    Package(Vec<Finding>, usize),
    /// The same of a screen, a theme or a widget that was opened without what lies beside it: which of them.
    Loose(&'static str, Vec<Finding>, usize),
    /// The same of something of the user's own that they give away.
    Export(Vec<Finding>, usize),
    /// Themely doesn't take it: why.
    Refused(Vec<Finding>, usize),
    /// It is a file with a plugin, and nobody signed that.
    Unsigned {
        id: String,
        version: String,
    },
    Say(String),
}

impl From<Refused> for Not {
    fn from(why: Refused) -> Self {
        Self::Files(why)
    }
}

/// A package that goes in and that somebody else has a word on, as Themely would name it.
pub struct Named {
    pub id: String,
    pub version: String,
    /// The SHA-256 of its file.
    pub file: String,
    /// What Themely said of it. None: nobody signed it.
    pub word: Option<Value>,
}

/// What came of a newer version that nobody was asked about.
#[derive(Debug, PartialEq, Eq)]
pub enum Updated {
    /// It is in, with what it needs.
    Yes,
    /// The user has to say yes first, and nothing was changed.
    Asks,
    /// What it would replace was changed by the user, so it stays.
    Changed,
    /// Nothing may go in by itself any more.
    Off,
}

/// `what`: "installed" or "removed".
fn held(title: &str, what: &str, why: Refused) -> Not {
    match why {
        Refused::Busy => Not::Held(format!(
            "{title} couldn't be {what}: another program holds its files. Try again later."
        )),
        why => Not::Files(why),
    }
}

/// Which of the packages it needs it isn't used with, and what helps. It doesn't work with that one, or nobody checked it.
fn unfit(list: &List, id: &str, own: &Record) -> Option<String> {
    let here = own
        .with
        .keys()
        .filter_map(|other| Some((other, list.packages.get(other)?)));
    let mut unfit = here.filter(|(other, record)| record.was_here() && !list.is_agreed(id, other));
    let (_, other) = unfit.next()?;
    let (title, version) = (&other.title, &other.version);
    Some(format!(
        "It isn't used with {title} {version}, so what it uses of that stays empty. Install {title} again, an earlier {title}, or a newer {}.",
        own.title
    ))
}

/// The state of one that is off, and why in a sentence.
fn said_off(off: &Off) -> (Value, Value) {
    let (state, say) = match off.state {
        State::Pulled => (
            "pulled",
            format!(
                "Disabled because Themely withdrew this release. {}",
                off.why
            ),
        ),
        State::Unvouched => (
            "unvouched",
            format!(
                "Package disabled. Themely no longer verifies it. {}",
                off.why
            ),
        ),
    };
    (state.into(), say.into())
}

/// It was made with Export or around a file, and has no publisher.
fn is_shared(id: &str) -> bool {
    id.split('.').next() == Some(wrap::SHARED)
}

/// The files below this folder, with what is before each.
fn files_in(folder: &Path) -> Vec<String> {
    let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
    let one = |entry: std::fs::DirEntry| {
        let name = entry.file_name().to_string_lossy().into_owned();
        match entry.path().is_dir() {
            true => files_in(&entry.path())
                .into_iter()
                .map(|file| format!("{name}/{file}"))
                .collect(),
            false => vec![name],
        }
    };
    entries.flat_map(one).collect()
}

/// A line for each thing in a package, as `WireMay`.
fn inside_of(known: &Known, has_plugin: bool) -> Vec<Value> {
    let kinds = [
        ("widget", &known.widgets),
        ("theme", &known.themes),
        ("screen", &known.screens),
    ];
    let named = kinds.into_iter().flat_map(|(kind, all)| {
        let one = move |(id, doc): (&String, &Value)| {
            format!("The {kind} “{}”", doc["title"].as_str().unwrap_or(id))
        };
        all.iter().map(one)
    });
    let plugin = has_plugin.then(|| "A data source, with its script".to_string());
    let all = plugin.into_iter().chain(named);
    all.map(|say| json!({ "say": say })).collect()
}

/// The packages that one needs, and whether each can be used now.
fn needed_now(root: &Path, list: &List, needs: &Value) -> Value {
    let one = |(id, version): (&String, &Value)| {
        let oldest = offer::oldest(version).unwrap_or("0.0.0");
        let own = list.packages.get(id).filter(|own| own.was_here());
        let state = match own {
            None => "missing",
            Some(own) if !offer::is_new_enough(&own.version, oldest) => "older",
            Some(_) => match installed::state(root, id) {
                installed::Use::Yes => "ok",
                installed::Use::Missing => "missing",
                _ => "changed",
            },
        };
        let title = own.map_or(id, |own| &own.title);
        json!({ "id": id, "title": title, "version": oldest, "state": state })
    };
    let needs = needs.as_object().into_iter().flatten();
    needs.map(one).collect()
}

/// What is in one, and what its file says of it.
#[derive(Clone)]
struct About {
    inside: Value,
    needs: Value,
    license: Value,
    credits: Value,
}

pub struct Packages {
    store: Arc<Store>,
    offers: Mutex<Vec<Offer>>,
    /// What was put together last for the user to save, until it is fetched.
    given: Mutex<Option<(String, Given)>>,
    /// What each was found to have in it and to need, with the version that was looked at.
    about: Mutex<BTreeMap<String, (String, About)>>,
    /// What runs of them, once the server is so far.
    pub plugins: OnceLock<Arc<Plugins>>,
    /// What the user connected.
    pub saved: OnceLock<Arc<Saved>>,
    /// Held while what was connected to a removed one is taken away.
    disconnects: Mutex<()>,
    /// What is installed is other than before.
    other: Notify,
}

fn of_connections(why: connections::Not) -> Refused {
    match why {
        connections::Not::Files(why) => why,
        _ => Refused::Failed("its connections can't be taken away".into()),
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Packages {
    /// Goes on with what a stop cut off, before anyone reads a package, and then clears up beside whoever does.
    pub fn open(store: Arc<Store>) -> Arc<Self> {
        let packages = Arc::new(Self {
            store,
            offers: Mutex::default(),
            given: Mutex::default(),
            about: Mutex::default(),
            plugins: OnceLock::new(),
            saved: OnceLock::new(),
            disconnects: Mutex::default(),
            other: Notify::new(),
        });
        let store = &packages.store;
        installed::look_again(store.root(), None);
        if let Err(why) = store.alone(|_| list::start_over(store)) {
            log::say(&format!("the list of packages can't be read: {why:?}"));
        }
        swap::go_on(store, PATIENCE);
        let own = Arc::clone(&packages);
        std::thread::spawn(move || {
            clear_unpacked(&own.store.root().join(PACKAGES));
            swap::clear(&own.store);
            own.look();
        });
        packages
    }

    /// Goes on with one that another program held.
    pub fn go_on(&self) {
        self.disconnect();
        let packages = swap::go_on(&self.store, Duration::ZERO);
        if !packages.is_empty() {
            swap::clear(&self.store);
            packages.iter().for_each(|id| self.look_again(id));
            self.other.notify_one();
            self.look_soon();
        }
    }

    /// Waits until a package was installed or removed.
    pub async fn has_changed(&self) {
        self.other.notified().await;
    }

    /// Has the plugins look which of them can be used.
    pub fn look_soon(&self) {
        if let Some(plugins) = self.plugins.get() {
            plugins.look_soon();
        }
    }

    /// Changes a package while nothing of it runs.
    fn change(&self, new: &Change, package: Option<&Unpacked>) -> Result<(), Refused> {
        if let Some(plugins) = self.plugins.get() {
            plugins.pause(&new.id, !new.data);
        }
        let done = self.change_with_connections(new, package);
        installed::look_again(self.store.root(), Some(&new.id));
        if let Some(plugins) = self.plugins.get() {
            plugins.go_on(&new.id);
        }
        done
    }

    /// When what a package kept goes, so does what is connected to it, with the keys. When the package goes too, they go after it: a stop
    /// leaves a mark that says so. When another one takes its place they go first, so nobody else's package can ever have them, and they
    /// are put back when the package can't be changed after all.
    fn change_with_connections(
        &self,
        new: &Change,
        package: Option<&Unpacked>,
    ) -> Result<(), Refused> {
        // What the user said about the one before is done before there is another of its name.
        self.take_connected(Some(&new.id))?;
        let Some(saved) = self.saved.get().filter(|_| new.data) else {
            return change(&self.store, new, package);
        };
        if new.new.is_none() {
            saved.can_take().map_err(of_connections)?;
            change(&self.store, new, package)?;
            self.disconnect();
            return Ok(());
        }
        let taken = saved.take_of(&new.id).map_err(of_connections)?;
        let done = change(&self.store, new, package);
        if done.is_ok() {
            saved.let_go_of(&taken);
        } else if saved.put_back(&taken).is_err() {
            log::say(&format!("the connections of {} can't be put back", new.id));
        }
        done
    }

    /// Takes away what is connected to packages that are gone. What can't go now goes later, and the user is told.
    pub fn disconnect(&self) {
        let done = self.take_connected(None);
        if let Err(why) = &done {
            log::say(&format!("connections of a removed package stay: {why:?}"));
        }
        let say = "The connections of a removed package couldn't be deleted yet. Sidegrid tries again by itself.";
        self.store.note(CONNECTED, done.is_err().then_some(say));
    }

    /// `only`: of this package alone, so none waits for another.
    fn take_connected(&self, only: Option<&str>) -> Result<(), Refused> {
        let Some(saved) = self.saved.get() else {
            return Ok(());
        };
        // One at a time: nobody takes those of a package that came since.
        let _one = lock(&self.disconnects);
        let all = self.store.within(swap::connected)?;
        for id in all
            .into_iter()
            .filter(|id| only.is_none_or(|own| own == id))
        {
            let taken = saved.take_of(&id).map_err(of_connections)?;
            saved.let_go_of(&taken);
            self.store
                .alone(|root| swap::has_none_connected(root, &id))?;
        }
        Ok(())
    }

    /// Its folder was moved, so whether it is what was installed is found out again.
    fn look_again(&self, id: &str) {
        installed::look_again(self.store.root(), Some(id));
        installed::state(self.store.root(), id);
    }

    /// Whether each one is still what was installed. One that isn't stops nobody else's.
    fn look(&self) {
        let root = self.store.root();
        let list = self.store.within(list::read).unwrap_or_default();
        for id in list.packages.keys() {
            if installed::state(root, id) == installed::Use::Changed {
                log::say(&format!("the files of {id} are not what was installed"));
            }
        }
    }

    /// Looks at the folder of a package, as if it were its file.
    pub fn offer_folder(&self, folder: &str) -> Result<Value, Not> {
        self.look_at(&offer::folder(folder)?, Came::Folder)
    }

    /// Looks at what came from Themely: the one that was chosen is the last, and before it comes what it needs.
    pub fn offer_signed(&self, all: &[Signed]) -> Result<Value, Not> {
        let (offer, told) = self.signed(all)?;
        self.keep(offer);
        Ok(told)
    }

    /// Puts in what came from Themely without a question, when there is nothing to ask: all of it wants no more than what is here. The
    /// question that the user looks at now stays as it is. `may`: asked last of all.
    pub fn update(&self, all: &[Signed], may: impl Fn() -> bool) -> Result<Updated, Not> {
        let (offer, _) = self.signed(all)?;
        if offer.ask != Ask::No {
            return Ok(Updated::Asks);
        }
        for part in &offer.parts {
            match installed::is_untouched(self.store.root(), &part.change.id) {
                Ok(true) => {}
                Ok(false) => return Ok(Updated::Changed),
                Err(installed::Use::Later) => {
                    return Err(held(&part.title(), "installed", Refused::Busy));
                }
                Err(_) => return Ok(Updated::Asks),
            }
        }
        if !may() {
            return Ok(Updated::Off);
        }
        self.put_in(offer).map_err(|(_, why)| why)?;
        Ok(Updated::Yes)
    }

    /// Looks at one that came from Themely as if it was to go in, for who only tries it. Its folder goes with who has it.
    pub fn unpacked(&self, own: &Signed) -> Result<(Unpacked, Record), Not> {
        let (mut offer, _) = self.signed(std::slice::from_ref(own))?;
        let part = offer.parts.pop().ok_or(Not::Missing)?;
        Ok((part.package, part.change.new.ok_or(Not::Missing)?))
    }

    fn signed(&self, all: &[Signed]) -> Result<(Offer, Value), Not> {
        let mut here = Here::now(&self.store)?;
        here.together = all.iter().map(|own| own.id.clone()).collect();
        let mut looked = Vec::new();
        for own in all {
            let one = offer::look(&self.store, &here, &own.bytes, Came::Themely(own))?;
            here.with(&one.0.change, one.0.package.path());
            looked.push(one);
        }
        offer::all(looked)
    }

    /// Whether something of this name is here, however it is. One whose folder is gone isn't.
    pub fn is_here(&self, id: &str) -> Result<bool, Not> {
        let list = self.store.within(list::read)?;
        let is_listed = list.packages.contains_key(id);
        Ok(is_listed && installed::state(self.store.root(), id) != installed::Use::Missing)
    }

    /// What is installed under this name, when it can be used and is no older than this.
    pub fn has(&self, id: &str, oldest: &str) -> Result<bool, Not> {
        let list = self.store.within(list::read)?;
        let own = list.packages.get(id);
        let is_new = own.is_some_and(|own| is_new_enough(&own.version, oldest));
        Ok(is_new && installed::state(self.store.root(), id) == installed::Use::Yes)
    }

    /// Looks at a package, and keeps it until the user says yes. Gives what the user is asked, as `WireOffer`.
    pub fn offer(&self, bytes: &[u8]) -> Result<Value, Not> {
        let (bytes, left) = loose::package(&self.store, bytes)?;
        let mut told = self.look_at(&bytes, Came::File)?;
        if !left.is_empty() {
            told["left"] = left.into();
        }
        Ok(told)
    }

    /// Puts together what the user gives away, and tells them what is in it and what isn't, as `WireExport`. Nothing is saved yet.
    pub fn give(&self, wanted: &Wanted, pc: &str) -> Result<Value, Not> {
        let mut given = give::give(&self.store, wanted, pc)?;
        let name = keys::new().ok_or_else(|| Refused::Failed("no random numbers".into()))?;
        given.told["export"] = name.as_str().into();
        let told = given.told.clone();
        *lock(&self.given) = Some((name, given));
        Ok(told)
    }

    /// The same for Themely, as the package that `cover` says it is.
    pub fn ready(&self, wanted: &Wanted, cover: Cover, pc: &str) -> Result<Ready, Not> {
        give::ready(&self.store, wanted, Some(cover), pc)
    }

    /// What one says of itself that nobody signed, and that has a name for others: only such a one can be sent to Themely.
    pub fn to_send(&self, id: &str) -> Result<Value, Not> {
        let list = self.store.within(list::read)?;
        let own = list.packages.get(id).ok_or(Not::Missing)?;
        self.store.within(|root| {
            let is_nobodys = matches!(vouched::whose(root, id, own), Word::Nobodys);
            match is_nobodys && own.was_here() && !is_shared(id) {
                true => Ok(offer::manifest(&root.join(PACKAGES).join(id))),
                false => Err(Not::Missing),
            }
        })
    }

    /// Looks for what is the user's own.
    pub fn search(&self, pc: &str) -> Result<Search, Not> {
        Search::open(&self.store, pc)
    }

    /// The file of a package that nobody has yet, unpacked, to draw what is in it.
    pub fn opened(&self, bytes: &[u8]) -> Result<Unpacked, Not> {
        let folder = self.store.root().join(PACKAGES);
        std::fs::create_dir_all(&folder).map_err(|e| Not::Files(disk::refused(&e)))?;
        let done = unpack_in(bytes, &folder);
        done.map_err(|_| Refused::Failed("it can't be unpacked".into()).into())
    }

    /// One that was installed from a folder, as it is now, for Themely. Nothing is taken out of it.
    pub fn ready_installed(&self, id: &str, pc: &str) -> Result<Ready, Not> {
        let manifest = self.to_send(id)?;
        let root = self.store.root();
        let list = self.store.within(list::read)?;
        if installed::state(root, id) != installed::Use::Yes {
            let say =
                "Its files aren't what was installed. Install it from its folder again first.";
            return Err(Not::Say(say.into()));
        }
        let folder = root.join(PACKAGES).join(id);
        let needs = manifest["needs"]["packages"]
            .as_object()
            .into_iter()
            .flatten();
        let given: Vec<_> = needs
            .filter(|(other, _)| list.packages.contains_key(*other))
            .map(|(other, _)| Known::read(&root.join(PACKAGES).join(other), other))
            .collect();
        let report = check_with(&folder, &[], &given, &offer::setup());
        let bytes = offer::packed_folder(&folder)?;
        // What is told of it is what is sent, whatever becomes of its folder.
        let package = self.opened(&bytes)?;
        let mut files = files_in(package.path());
        files.sort();
        Ok(Ready {
            waits: false,
            id: id.to_string(),
            bytes,
            inside: inside_of(&Known::read(&folder, id), folder.join("plugin").is_dir()),
            left: Vec::new(),
            own: self.search(pc)?.files(package.path(), &files)?,
            files,
            manifest,
            names: sent::Names::default(),
            report,
            choices: Vec::new(),
            texts: Vec::new(),
        })
    }

    /// What to call it, and its bytes. It is given once.
    pub fn given(&self, name: &str) -> Result<(String, Vec<u8>), Not> {
        let mut given = lock(&self.given);
        let own = given.take_if(|(own, _)| own == name).ok_or(Not::Missing)?.1;
        Ok((own.file, own.bytes))
    }

    /// Looks at a package that was changed after it was installed, as it is now, so the user can say yes to that.
    pub fn offer_changed(&self, id: &str) -> Result<Value, Not> {
        let root = self.store.root();
        if !is_package(id) || installed::state(root, id) != installed::Use::Changed {
            return Err(Not::Missing);
        }
        let folder = root.join(PACKAGES).join(id);
        if disk::has_link(root, &folder) {
            return Err(Refused::Link.into());
        }
        self.look_at(&offer::packed_folder(&folder)?, Came::Changed(id))
    }

    fn look_at(&self, bytes: &[u8], from: Came<'_>) -> Result<Value, Not> {
        let here = Here::now(&self.store)?;
        self.keep_all(vec![offer::look(&self.store, &here, bytes, from)?])
    }

    fn keep_all(&self, looked: Vec<(Part, Ask, Value)>) -> Result<Value, Not> {
        let (offer, told) = offer::all(looked)?;
        self.keep(offer);
        Ok(told)
    }

    fn keep(&self, offer: Offer) {
        let mut offers = lock(&self.offers);
        offers.push(offer);
        let first = (offers.len() > MOST_OFFERS).then(|| offers.remove(0));
        drop(offers);
        // Its folder goes with it, and nobody waits for that.
        drop(first);
    }

    fn take(&self, name: &str) -> Result<Offer, Not> {
        let mut offers = lock(&self.offers);
        let at = offers.iter().position(|o| o.name == name);
        at.map(|at| offers.remove(at)).ok_or(Not::Missing)
    }

    /// All that goes in with this offer, without what is from a folder on this PC.
    pub fn named(&self, name: &str) -> Vec<Named> {
        let offers = lock(&self.offers);
        let own = offers.iter().filter(|offer| offer.name == name);
        let parts = own.flat_map(|offer| &offer.parts);
        let named = |part: &Part| {
            let new = part.change.new.as_ref()?;
            Some(Named {
                id: part.change.id.clone(),
                version: new.version.clone(),
                file: new.file.clone(),
                word: part.change.word.clone(),
            })
        };
        parts
            .filter(|part| !part.is_own)
            .filter_map(named)
            .collect()
    }

    /// Installs what was offered. `yes`: the user was asked, and said so. `delete`: whether what an earlier package of its name kept goes,
    /// when the user chose that.
    pub fn install(&self, name: &str, yes: bool, delete: Option<bool>) -> Result<(), Not> {
        let mut offer = self.take(name)?;
        if offer.ask != Ask::No && !yes {
            self.keep(offer);
            return Err(Not::Ask);
        }
        let last = offer.parts.len().saturating_sub(1);
        for (at, part) in offer.parts.iter_mut().enumerate() {
            // Without anything told there is nothing to choose, and what is there is its own. The choice is for the one they chose.
            let delete = delete.filter(|_| at == last);
            part.change.data = part.data.is_some_and(|usual| delete.unwrap_or(usual));
        }
        self.put_in(offer).map_err(|(offer, why)| {
            if let Some(offer) = offer {
                self.keep(*offer);
            }
            why
        })
    }

    /// Puts all of it in place, one after the other. When it can't: why, and what is left of it when it can be tried again.
    fn put_in(&self, mut offer: Offer) -> Result<(), (Option<Box<Offer>>, Not)> {
        // All the way on the disk before anything is moved for it.
        let flushed = |part: &Part| disk::flush(part.package.path()).map_err(|e| (part.title(), e));
        if let Err((title, why)) = offer.parts.iter().try_for_each(flushed) {
            let why = held(&title, "installed", self.store.why(&why));
            return Err((Some(offer.into()), why));
        }
        if !offer.parts.iter().all(|part| part.package.is_unchanged()) {
            let say = "The package changed after it was checked. Select it again.";
            return Err((None, Not::Say(say.into())));
        }
        while let Some(part) = offer.parts.first() {
            if let Err(why) = self.change(&part.change, Some(&part.package)) {
                let title = part.title();
                self.look_again(&part.change.id);
                // What was busy or full can be free in a moment. Another version there is another question.
                let can_go_on = part.package.path().is_dir() && !matches!(why, Refused::Stale(_));
                swap::clear(&self.store);
                let why = held(&title, "installed", why);
                return Err((can_go_on.then(|| offer.into()), why));
            }
            self.done(&part.change);
            offer.parts.remove(0);
        }
        Ok(())
    }

    fn done(&self, change: &Change) {
        let id = &change.id;
        log::say(&match &change.new {
            Some(new) => format!("the package {id} {} is installed", new.version),
            None => format!("the package {id} is removed"),
        });
        self.look_again(id);
        self.store.note(NOTE, None);
        swap::clear(&self.store);
        self.other.notify_one();
    }

    /// The user said no.
    pub fn forget(&self, name: &str) -> Result<(), Not> {
        self.take(name).map(drop)
    }

    /// Takes a package away. What its plugin kept stays for when it comes back, unless `data`: then both go, or neither.
    pub fn remove(&self, id: &str, data: bool) -> Result<(), Not> {
        let list = self.store.within(list::read)?;
        let before = list.packages.get(id).cloned();
        if before.is_none() && !self.unlisted(&list).iter().any(|other| other == id) {
            return Err(Not::Missing);
        }
        let title = before.as_ref().map_or(id, |own| &own.title).to_string();
        let gone = Change {
            id: id.to_string(),
            before,
            new: None,
            data,
            kept: None,
            is_trusted: false,
            others: Default::default(),
            word: None,
        };
        let done = self.change(&gone, None);
        done.map_err(|why| held(&title, "removed", why))?;
        self.done(&gone);
        Ok(())
    }

    /// Puts a list aside that can't be read, and starts with an empty one. The packages stay where they are.
    pub fn start_over(&self) -> Result<(), Not> {
        self.store.alone(|_| list::start_over(&self.store))?;
        self.other.notify_one();
        self.look_soon();
        Ok(())
    }

    /// A backup was put back that had these packages. The list keeps those that aren't here, so the user sees what is missing. What is
    /// here stays as it is, whatever the backup says.
    pub fn expect(&self, packages: &[Value], sent: &Value) {
        if let Err(why) = sent::from_backup(&self.store, sent) {
            log::say(&format!(
                "what the backup says was sent to Themely isn't kept: {why:?}"
            ));
        }
        let added = self.store.alone(|root| {
            let old = list::read(root)?;
            let mut list = old.clone();
            for (id, record, word) in from_backup(packages) {
                let is_here = !disk::is_missing(&root.join(PACKAGES).join(&id));
                if is_here || list.packages.contains_key(&id) {
                    continue;
                }
                // Without it the package is only one that nobody signed.
                if word.is_some() && vouched::keep(root, &id, word).is_err() {
                    log::say(&format!("what Themely said of {id} isn't kept"));
                }
                list.packages.insert(id, record);
            }
            if list == old {
                return Ok(());
            }
            list::write(root, &list)
        });
        if let Err(why) = added {
            log::say(&format!(
                "the packages of the backup aren't listed: {why:?}"
            ));
        }
    }

    /// The folders of packages that nobody installed here, and links in the place of one.
    fn unlisted(&self, list: &List) -> Vec<String> {
        let folder = self.store.root().join(PACKAGES);
        let names = disk::names(self.store.root(), &folder).unwrap_or_default();
        let is_one = |id: &String| {
            let own = folder.join(id);
            is_package(id)
                && !list.packages.contains_key(id)
                && (disk::is_link_itself(&own) || own.is_dir())
        };
        names.into_iter().filter(is_one).collect()
    }

    /// What is in it and what its file says of it, read once for each version of it.
    fn about(&self, folder: &Path, id: &str, own: &Record) -> About {
        let mut about = lock(&self.about);
        if let Some((_, read)) = about.get(id).filter(|(of, _)| *of == own.folder) {
            return read.clone();
        }
        let mut manifest = offer::manifest(folder);
        let read = About {
            inside: list::inside(&Known::read(folder, id), folder.join("plugin").is_dir()),
            needs: manifest["needs"]["packages"].take(),
            license: manifest["license"].take(),
            credits: manifest["credits"].take(),
        };
        about.insert(id.to_string(), (own.folder.clone(), read.clone()));
        read
    }

    /// All of them for the studio, as `WirePackages`.
    pub fn told(&self) -> Result<Value, Not> {
        let list = match self.store.within(list::found) {
            Err(Refused::Unusable(_)) => {
                self.store.note(UNREAD, Some(BROKEN));
                return Ok(json!({ "packages": [], "broken": BROKEN }));
            }
            found => found?,
        };
        self.store.note(UNREAD, None);
        if list.is_some() {
            // It can be read, whatever was said of the one before it.
            self.store.note(NOTE, None);
        }
        let list = list.unwrap_or_default();
        let told = self.store.within(|root| {
            let keeps = |id: &str| offer::keeps(root, id).unwrap_or(false);
            let one = |(id, own): (&String, &Record)| {
                let mut told = json!({
                    "id": id, "title": own.title, "version": own.version, "author": own.author, "state": "ok",
                    "kept": keeps(id),
                    "may": sentences(&own.agreed),
                });
                let folder = root.join(PACKAGES).join(id);
                let is_here = own.was_here() && folder.is_dir() && !disk::is_link_itself(&folder);
                told["shared"] = is_shared(id).into();
                told["needs"] = json!([]);
                if is_here && !is_shared(id) && matches!(vouched::whose(root, id, own), Word::Nobodys) {
                    told["sends"] = true.into();
                }
                if is_here {
                    let about = self.about(&folder, id, own);
                    told["needs"] = needed_now(root, &list, &about.needs);
                    told["inside"] = about.inside;
                    if about.license.is_string() {
                        told["license"] = about.license;
                    }
                    if about.credits.as_array().is_some_and(|all| !all.is_empty()) {
                        told["credits"] = about.credits;
                    }
                }
                if !own.was_here() || !folder.is_dir() || disk::is_link_itself(&folder) {
                    (told["state"], told["say"]) = ("missing".into(), MISSING.into());
                } else if let Some(off) = installed::off(root, id) {
                    (told["state"], told["say"]) = said_off(&off);
                } else if installed::is_known_changed(root, id) {
                    (told["state"], told["say"]) = ("changed".into(), CHANGED.into());
                } else if let Some(other) = unfit(&list, id, own) {
                    told["say"] = other.into();
                }
                told
            };
            let other = |id: &String| {
                json!({
                    "id": id, "title": id, "version": "", "author": "", "state": "unknown", "say": UNKNOWN,
                    "kept": keeps(id), "may": [], "shared": is_shared(id), "needs": [],
                })
            };
            let mut all: Vec<Value> = list.packages.iter().map(one).collect();
            all.extend(self.unlisted(&list).iter().map(other));
            json!({ "packages": all })
        });
        Ok(told)
    }
}
