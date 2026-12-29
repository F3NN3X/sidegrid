//! A package that is tried in the studio before it is installed. It is got and checked as one that is to be installed, and then its folder
//! lies where that of any offer does, under a key of its own that no screen can name. So no display, no other PC and no list of what there is
//! ever has it. There is one at a time, and it goes when the user leaves, with another one, with a stop, and after a day.
use super::get::By;
use super::{Not, Seen, Shop, get, is_good, lock};
use crate::clock;
use crate::displays::keys;
use crate::packages::{Named, Packages, Signed};
use serde_json::{Value, json};
use sidegrid_formats::signed::{Listed, Version};
use sidegrid_formats::{Access, Known, Unpacked};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;
use tokio::sync::oneshot::{self, Receiver, Sender, error::TryRecvError};

/// It is gone after that, whatever the user does.
const LONGEST: Duration = Duration::from_secs(24 * 3600);

/// What one may do that can be tried, by the first word of its id. Nothing of it leaves this PC, and the studio sends no command.
/// Whatever else there is, now or later, is asked about first.
const HARMLESS: [&str; 5] = ["script", "use", "private", "screen", "typed"];
/// Of what is typed in its settings: these lead to a web page.
const PAGES: [&str; 2] = ["typed:page:", "typed:address:"];

const PLUGIN: &str = "plugin";
const DRAWN: [&str; 2] = ["themes", "widgets"];

fn is_harmless(may: &[Access]) -> bool {
    may.iter().all(|own| {
        let first = own.id.split(':').next().unwrap_or_default();
        HARMLESS.contains(&first) && !PAGES.iter().any(|page| own.id.starts_with(page))
    })
}

/// Whether this version can be tried, by what the catalog says and what it is said to cost. What comes is looked at again.
pub(super) fn can_be_tried(seen: &Seen, listed: &Listed, version: &Version) -> bool {
    let has = |kind: &str| listed.kinds.iter().any(|own| own == kind);
    let is_free = seen.shelf.get(&listed.id).is_some_and(|own| own.is_free());
    is_free
        && get::works(version)
        && !has(PLUGIN)
        && DRAWN.into_iter().any(has)
        && version.needs.packages.is_empty()
        && is_harmless(&version.may)
}

fn never(title: &str) -> Not {
    Not::Say(format!(
        "{title} can't be tried before it is installed. That goes with free themes, and with free widgets that need no other package and show no web page."
    ))
}

/// One that is tried. Its folder goes with the last who has it.
pub struct Tried {
    key: String,
    /// As `WireMarketTry`.
    pub told: Value,
    named: Named,
    package: Unpacked,
    known: Known,
    /// In milliseconds since 1970: this PC can have slept.
    since: u64,
}

impl Tried {
    /// The folder of one of its themes, by its whole name.
    pub fn theme(&self, package: &str, theme: &str) -> Option<PathBuf> {
        self.part(package, theme, "themes", self.known.themes.get(theme))
    }

    /// The same of a widget that draws with a script.
    pub fn scripted(&self, package: &str, widget: &str) -> Option<PathBuf> {
        let own = self.known.widgets.get(widget);
        let own = own.filter(|own| own.get("script").is_some());
        self.part(package, widget, "widgets", own)
    }

    /// Only what was found in it has a folder, so no name leads out of it.
    fn part(&self, package: &str, id: &str, kind: &str, found: Option<&Value>) -> Option<PathBuf> {
        found.filter(|_| package == self.named.id)?;
        Some(self.package.path().join(kind).join(id))
    }

    /// Another one when anything in it is.
    pub fn digest(&self) -> &str {
        self.package.digest()
    }

    /// Whether its files are still those that were checked. It reads all of them.
    pub fn is_unchanged(&self) -> bool {
        self.package.is_unchanged()
    }

    fn is_over(&self) -> bool {
        let since = clock::millis().checked_sub(self.since);
        since.is_none_or(|since| u128::from(since) >= LONGEST.as_millis())
    }
}

/// The one there is, from when somebody asks for it.
struct Now {
    id: String,
    /// When this goes, whoever still gets it hears of that.
    _stays: Sender<()>,
    tried: Option<Arc<Tried>>,
}

impl Now {
    fn has(&self, key: &str) -> bool {
        self.tried.as_ref().is_some_and(|own| own.key == key)
    }
}

#[derive(Default)]
pub struct Trying(Arc<Mutex<Option<Now>>>);

/// Takes away the one that `is` it. Its folder goes where that holds up nobody.
fn end(now: &Mutex<Option<Now>>, is: impl FnOnce(&Now) -> bool) {
    let gone = lock(now).take_if(|now| is(now));
    if gone.is_some() {
        drop(tokio::task::spawn_blocking(move || drop(gone)));
    }
}

async fn end_in_time(now: Weak<Mutex<Option<Now>>>, key: String, gone: Receiver<()>) {
    tokio::select! {
        _ = gone => {}
        () = tokio::time::sleep(LONGEST) => {
            if let Some(now) = now.upgrade() {
                end(&now, |now| now.has(&key));
            }
        }
    }
}

/// As `WireMarketTry`, under a new key.
fn told_as(
    known: &Known,
    (title, version): (&str, &str),
    publisher: &str,
) -> Option<(String, Value)> {
    let key = keys::new()?;
    let id = &known.id;
    let part = |(own, doc): (&String, &Value)| json!({ "name": format!("{id}/{own}"), "doc": doc });
    let told = json!({
        "key": key, "id": id, "title": title, "version": version, "publisher": publisher,
        "themes": known.themes.iter().map(part).collect::<Vec<_>>(),
        "widgets": known.widgets.iter().map(part).collect::<Vec<_>>(),
    });
    Some((key, told))
}

/// Unpacks and checks it, and says what of it can be tried.
fn looked_at(packages: &Packages, signed: &Signed) -> Result<Tried, Not> {
    let (package, new) = packages.unpacked(signed)?;
    let known = Known::read(package.path(), &signed.id);
    let is_empty = known.themes.is_empty() && known.widgets.is_empty();
    if is_empty || !is_harmless(&new.agreed) || !new.with.is_empty() {
        return Err(never(&new.title));
    }
    let about = (new.title.as_str(), signed.version.as_str());
    let told = told_as(&known, about, &signed.publisher);
    let (key, told) = told.ok_or(Not::Failed)?;
    let named = Named {
        id: signed.id.clone(),
        version: signed.version.clone(),
        file: new.file,
        word: Some(signed.word.clone()),
    };
    Ok(Tried {
        key,
        told,
        named,
        package,
        known,
        since: clock::millis(),
    })
}

impl Shop {
    /// Gets the newest version of this package to be tried, and gives what is in it, as `WireMarketTry`. The one that was tried until now
    /// goes at once.
    pub async fn try_out(&self, packages: &Arc<Packages>, id: &str) -> Result<Value, Not> {
        let (stays, mut gone) = oneshot::channel();
        let now = Now {
            id: id.to_string(),
            _stays: stays,
            tried: None,
        };
        let before = lock(&self.trying.0).replace(now);
        drop(tokio::task::spawn_blocking(move || drop(before)));
        let tried = tokio::select! {
            tried = self.got_to_try(packages, id) => tried,
            _ = &mut gone => return Err(ended()),
        };
        let mut now = lock(&self.trying.0);
        // Under the lock, so the one that is there is still the one that this was got for.
        if gone.try_recv() != Err(TryRecvError::Empty) {
            drop(now);
            drop(tokio::task::spawn_blocking(move || drop(tried)));
            return Err(ended());
        }
        let tried = match tried {
            Ok(tried) => tried,
            Err(why) => {
                *now = None;
                return Err(why);
            }
        };
        let (told, key) = (tried.told.clone(), tried.key.clone());
        if let Some(now) = now.as_mut() {
            now.tried = Some(Arc::new(tried));
        }
        drop(now);
        tokio::spawn(end_in_time(Arc::downgrade(&self.trying.0), key, gone));
        Ok(told)
    }

    /// Has what the user is about to send drawn from the very file that would go, as one that is tried is. The one that was tried until now
    /// goes.
    pub(super) fn show(
        &self,
        id: &str,
        (title, version): (&str, &str),
        package: Unpacked,
    ) -> Result<Value, Not> {
        let known = Known::read(package.path(), id);
        let publisher = id.split('.').next().unwrap_or_default();
        let told = told_as(&known, (title, version), publisher);
        let (key, mut told) = told.ok_or(Not::Failed)?;
        if !known.screens.is_empty() {
            let part = |(own, doc): (&String, &Value)| json!({ "name": format!("{id}/{own}"), "doc": doc });
            told["screens"] = known.screens.iter().map(part).collect();
        }
        let tried = Tried {
            key: key.clone(),
            told: told.clone(),
            named: Named {
                id: id.into(),
                version: version.into(),
                file: String::new(),
                word: None,
            },
            package,
            known,
            since: clock::millis(),
        };
        let (stays, gone) = oneshot::channel();
        let now = Now {
            id: id.into(),
            _stays: stays,
            tried: Some(Arc::new(tried)),
        };
        let before = lock(&self.trying.0).replace(now);
        drop(tokio::task::spawn_blocking(move || drop(before)));
        tokio::spawn(end_in_time(Arc::downgrade(&self.trying.0), key, gone));
        Ok(told)
    }

    async fn got_to_try(&self, packages: &Arc<Packages>, id: &str) -> Result<Tried, Not> {
        let seen = self.current().await?;
        let (listed, version) = get::wanted(&seen, id)?;
        if !can_be_tried(&seen, listed, version) {
            return Err(never(&listed.title));
        }
        let got = self.got(packages, (&seen, By::Trying), (listed, version), None);
        let signed = got.await?.pop().ok_or(Not::Failed)?;
        let packages = Arc::clone(packages);
        let looked = tokio::task::spawn_blocking(move || looked_at(&packages, &signed));
        looked.await.map_err(|_| Not::Failed)?
    }

    /// The user is done with this one, or doesn't wait for it any more.
    pub fn end_trying(&self, id: &str) {
        end(&self.trying.0, |now| now.id == id);
    }

    /// The one under this key isn't tried any more, whoever tries it.
    pub fn end_tried(&self, key: &str) {
        end(&self.trying.0, |now| now.has(key));
    }

    /// The one that is tried under this key, as long as Themely says yes to it.
    pub async fn tried(&self, key: &str) -> Option<Arc<Tried>> {
        let there = || lock(&self.trying.0).as_ref()?.tried.clone();
        let tried = there().filter(|own| own.key == key)?;
        let named = std::slice::from_ref(&tried.named);
        if tried.is_over() || is_good(self.kept().await.as_ref(), named).is_err() {
            self.end_tried(key);
            return None;
        }
        Some(tried)
    }
}

fn ended() -> Not {
    Not::Say("Preview ended.".into())
}

/// With the time of the test: a day goes by at once.
#[tokio::test(start_paused = true)]
async fn after_a_day_it_is_gone() {
    use sidegrid_formats::{Kind, Setup, create, packed, unpack_in};
    let folder = std::env::temp_dir().join(format!("sidegrid-tried-day-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("made");
    let made = create(Kind::Theme, "acme.day", &folder).expect("a package");
    let bytes = packed(&made, &Setup::reading()).expect("packed");
    let package = unpack_in(&bytes, &folder).expect("unpacked");
    let at = package.path().to_path_buf();
    let mut tried = Tried {
        key: "one".into(),
        told: Value::Null,
        named: Named {
            id: "acme.day".into(),
            version: "0.1.0".into(),
            file: String::new(),
            word: None,
        },
        known: Known::read(&at, "acme.day"),
        package,
        since: clock::millis(),
    };
    // The PC slept, and the timer with it: the clock counts too.
    assert!(!tried.is_over());
    tried.since -= LONGEST.as_millis() as u64;
    assert!(tried.is_over());

    let (stays, gone) = oneshot::channel();
    let trying = Trying(Arc::new(Mutex::new(Some(Now {
        id: "acme.day".into(),
        _stays: stays,
        tried: Some(Arc::new(tried)),
    }))));
    let ends = tokio::spawn(end_in_time(Arc::downgrade(&trying.0), "one".into(), gone));
    tokio::time::sleep(LONGEST - Duration::from_secs(1)).await;
    assert!(lock(&trying.0).is_some() && at.is_dir());
    tokio::time::sleep(Duration::from_secs(2)).await;
    ends.await.expect("it ended");
    assert!(lock(&trying.0).is_none());
    // Its folder goes on a thread of its own, which has no such time.
    let is_gone = || !at.exists();
    assert!((0..500).any(|_| is_gone() || {
        std::thread::sleep(Duration::from_millis(10));
        false
    }));
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn only_what_reaches_nothing_is_tried() {
    let may = |id: &str| {
        let id = id.to_string();
        let (title, detail) = Default::default();
        is_harmless(&[Access { id, title, detail }])
    };
    for yes in ["script", "use:timer.start", "private:a.b", "typed:value:a"] {
        assert!(may(yes), "{yes}");
    }
    for no in [
        "code",
        "web:example.com",
        "web:any",
        "typed:page:address",
        "typed:address:town",
        "host:example.com",
        "package:acme.box",
        "something-new",
    ] {
        assert!(!may(no), "{no}");
    }
}
