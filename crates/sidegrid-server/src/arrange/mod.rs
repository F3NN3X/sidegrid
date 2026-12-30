//! Puts the monitors of this PC where they were when somebody remembered that: which are on, where each is, how large, how fast and how it
//! stands. Windows has it only for a try at first. The app asks on every monitor whether to keep it, and without a yes all is as it was: a
//! monitor can be dark for whoever should answer. That also holds when Sidegrid ends in the middle of it: what was there before is on the disk
//! as long as nobody has answered (`mark`), and a second process looks after it (`guard`).
use mark::By;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use tokio::sync::{OwnedMutexGuard, oneshot, watch};
use tokio::time::timeout;

pub mod guard;
pub mod kept;
mod made;
pub mod mark;
mod windows;

/// Two frequencies are the same when they are no further apart: Windows can round its own way.
const NEAR: f64 = 0.1;
/// How often the old arrangement is tried before Windows is asked for its own last one.
const TRIES: u32 = 3;
const SOON: Duration = Duration::from_millis(500);
/// What couldn't go back is tried again after this, as long as it takes: the session can be locked.
const AGAIN: Duration = Duration::from_secs(2);
/// How long the end of Sidegrid waits for a try that is just going on. After that it is up to the second process.
const LAST: Duration = Duration::from_secs(5);
/// An app that waits for a question asks again at once. One that hasn't for so long is gone.
const LISTENS: Duration = Duration::from_secs(5);

/// A monitor that is on, and all it takes to have it so again. Nothing in here is another thing after a restart, such as the number of its
/// graphics card.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct One {
    /// Windows' own path of it.
    pub path: String,
    pub title: String,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    /// Those with the same number show the same picture.
    pub picture: u32,
    /// These as Windows counts them.
    pub format: i32,
    pub rotation: i32,
    pub scaling: i32,
    pub lines: i32,
    /// A second has so many frames: the first through the second.
    pub refresh: (u32, u32),
    pub signal: Option<Signal>,
}

/// What goes through the cable.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Signal {
    pub rate: u64,
    pub across: (u32, u32),
    pub down: (u32, u32),
    pub active: (u32, u32),
    pub total: (u32, u32),
    pub standard: u32,
    pub lines: i32,
}

impl One {
    fn frequency(&self) -> f64 {
        f64::from(self.refresh.0) / f64::from(self.refresh.1.max(1))
    }

    /// The size on the desktop: one that is turned is higher than it is wide.
    pub fn stands(&self) -> (u32, u32) {
        let is_turned = matches!(self.rotation, 2 | 4) && self.width > self.height;
        match is_turned {
            true => (self.height, self.width),
            false => (self.width, self.height),
        }
    }

    pub fn called(&self) -> &str {
        match self.title.as_str() {
            "" => "A monitor without a name",
            title => title,
        }
    }

    fn is_as(&self, other: &Self) -> bool {
        let of = |one: &Self| (one.x, one.y, one.width, one.height, one.rotation);
        self.path.eq_ignore_ascii_case(&other.path)
            && of(self) == of(other)
            && (self.frequency() - other.frequency()).abs() <= NEAR
    }
}

/// Whether both are the same arrangement, in any order.
pub fn is_same(one: &[One], other: &[One]) -> bool {
    one.len() == other.len()
        && one
            .iter()
            .all(|own| other.iter().any(|other| own.is_as(other)))
}

/// What Windows says of the monitors.
#[derive(Debug, Clone, Default)]
pub struct Found {
    pub on: Vec<One>,
    /// The paths of all that are plugged in, also of those that are off in Windows.
    pub there: Vec<String>,
    /// Somebody is at this PC over Remote Desktop, and its own monitors are away.
    pub is_remote: bool,
}

impl Found {
    /// Those of these that aren't plugged in now.
    pub fn away<'a>(&self, all: &'a [One]) -> Vec<&'a One> {
        let is_there = |one: &&One| {
            let mut there = self.there.iter();
            there.any(|path| path.eq_ignore_ascii_case(&one.path))
        };
        all.iter().filter(|one| !is_there(one)).collect()
    }
}

/// Windows, or what stands in for it.
pub trait Screens: Send + Sync {
    /// Looks, and changes nothing.
    fn find(&self) -> Result<Found, String>;
    /// Asks whether this can be, and changes nothing.
    fn test(&self, all: &[One]) -> Result<(), String>;
    /// Has these on, like this, and no others. `saves`: Windows remembers it. Else it is only until the next change or restart.
    fn show(&self, all: &[One], saves: bool) -> Result<(), String>;
    /// The arrangement that Windows itself saved last for the monitors that are there.
    fn last(&self) -> Result<(), String>;
}

/// In the place of Windows, where nothing of it may be touched.
struct Nothing;

const ONLY_A_TRY: &str =
    "This copy of Sidegrid is only for trying out, so it leaves Windows alone.";

impl Screens for Nothing {
    fn find(&self) -> Result<Found, String> {
        Err(ONLY_A_TRY.into())
    }

    fn test(&self, _: &[One]) -> Result<(), String> {
        Err(ONLY_A_TRY.into())
    }

    fn show(&self, _: &[One], _: bool) -> Result<(), String> {
        Err(ONLY_A_TRY.into())
    }

    fn last(&self) -> Result<(), String> {
        Err(ONLY_A_TRY.into())
    }
}

/// Windows itself is only for the app of the user: never for a debug build, nor for one with a data folder of its own, as tests have. Those
/// can have monitors in a file.
fn chosen(is_debug: bool, has_folder: bool, made: Option<PathBuf>) -> Box<dyn Screens> {
    match (is_debug, made) {
        (true, Some(file)) => Box::new(made::Made(file)),
        (true, None) => Box::new(Nothing),
        (false, _) if has_folder => Box::new(Nothing),
        (false, _) => Box::new(windows::Windows),
    }
}

pub fn screens() -> Box<dyn Screens> {
    let set = |name: &str| std::env::var_os(name).map(PathBuf::from);
    chosen(
        cfg!(debug_assertions),
        set("SIDEGRID_DATA_DIR").is_some(),
        set("SIDEGRID_MADE_MONITORS"),
    )
}

/// Has it as it was before, or as near to it as Windows can. Waits for Windows.
fn go_back(screens: &dyn Screens, before: &[One]) -> Result<(), String> {
    let is_so = || screens.find().is_ok_and(|found| is_same(&found.on, before));
    if is_so() {
        return Ok(());
    }
    for again in 0..TRIES {
        if again > 0 {
            std::thread::sleep(SOON);
        }
        let shown = screens.show(before, false);
        if is_so() {
            return Ok(());
        }
        if shown.is_err() && again > 0 {
            break;
        }
    }
    // A monitor can have been unplugged meanwhile. Windows knows what it had last for those that are there.
    screens.last()
}

/// How long each has.
#[derive(Clone, Copy)]
struct Waits {
    /// For the app to ask for a question: it can be just starting.
    app: Duration,
    /// For the app to have the question on the monitors.
    shown: Duration,
    /// For the answer from then on.
    answer: Duration,
    /// From one time they are to go back to the next, when Windows doesn't let them.
    again: Duration,
}

const WAITS: Waits = Waits {
    app: Duration::from_secs(3),
    shown: Duration::from_secs(8),
    answer: Duration::from_secs(15),
    again: AGAIN,
};

#[derive(Default)]
struct Asked {
    /// Counts up with each question.
    id: u64,
    is_open: bool,
    /// Since when somebody can see it.
    shown: Option<Instant>,
    answer: Option<bool>,
    /// Sidegrid is to stop: nothing is begun any more, and what is asked has no answer.
    ends: bool,
    /// The monitors still have to go back.
    returns: bool,
    /// The mark is of a try of this run, and has been looked after since. One that was found can be old.
    is_own: bool,
    /// How many of the app's calls wait for the next one, and when the last of them ended.
    listens: usize,
    listened: Option<Instant>,
}

/// A question that is open, as the app is told of it.
pub struct Question {
    pub id: u64,
    /// The seconds that are left.
    pub left: u64,
}

/// Why they aren't arranged like that.
#[derive(Debug, PartialEq)]
pub struct No {
    /// For anybody, also on a display.
    pub say: String,
    /// The same with what a monitor is called, for whoever arranges them in Studio.
    pub named: Option<String>,
}

impl<T: Into<String>> From<T> for No {
    fn from(say: T) -> Self {
        Self {
            say: say.into(),
            named: None,
        }
    }
}

const RETURNS: &str = "Windows doesn't let the monitors go back yet, as while the PC is locked. Sidegrid tries it again until they are as they were.";
const CLOSING: &str = "Sidegrid is closing, so the monitors are as they were.";

/// What came of it.
#[derive(Debug, PartialEq)]
pub struct Change {
    pub before: Vec<One>,
    pub left: Vec<One>,
}

pub struct Arranging {
    root: PathBuf,
    screens: Arc<dyn Screens>,
    waits: Waits,
    /// None in the tests here, whose program is no server.
    guard: Option<fn() -> std::io::Result<guard::Guard>>,
    turn: Arc<tokio::sync::Mutex<()>>,
    asked: Mutex<Asked>,
    news: watch::Sender<()>,
    /// Held while the file with those that are remembered is changed.
    pub files: tokio::sync::Mutex<()>,
}

impl Arranging {
    pub fn new(root: PathBuf) -> Self {
        Self {
            root,
            screens: screens().into(),
            waits: WAITS,
            guard: Some(guard::Guard::start),
            turn: Arc::default(),
            asked: Mutex::default(),
            news: watch::Sender::new(()),
            files: tokio::sync::Mutex::default(),
        }
    }

    /// Has a try go back that was cut short. To be done at the start, before all else. It waits for Windows.
    pub fn follow_mark(&self) {
        mark::follow(&self.root, &*self.screens, By::Finder);
    }

    /// The same beside the others. Whether nothing is left to do.
    async fn follows(&self) -> bool {
        let by = if self.asked().is_own {
            By::Server
        } else {
            By::Finder
        };
        let root = self.root.clone();
        let done = self.with(move |screens| Ok(mark::follow(&root, screens, by)));
        let is_done = done.await.unwrap_or(false);
        if is_done {
            self.asked().is_own = false;
        }
        is_done
    }

    /// Goes on with what couldn't go back at the start.
    pub async fn go_on(self: Arc<Self>) {
        let _turn = Arc::clone(&self.turn).lock_owned().await;
        if !self.follows().await {
            self.settle(None).await;
        }
    }

    /// Tries until the monitors are as they were, or Sidegrid is to stop: then the second process goes on, when there is one. For a mark that
    /// was found none is started: it would take it for a new one. Whoever calls it has the turn.
    async fn settle(&self, guard: Option<guard::Guard>) {
        self.change(|asked| asked.returns = true);
        while !self.until(self.waits.again, |asked| asked.ends).await {
            if self.follows().await {
                if let Some(guard) = guard {
                    guard.over();
                }
                break;
            }
        }
        self.change(|asked| asked.returns = false);
    }

    /// Sidegrid is to stop. Whatever is tried goes back first, unless that takes too long: the mark stays then, for the second process.
    pub async fn finish(&self) {
        self.change(|asked| asked.ends = true);
        if let Ok(_turn) = timeout(LAST, self.turn.lock()).await {
            self.follows().await;
        }
    }

    fn asked(&self) -> MutexGuard<'_, Asked> {
        self.asked.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn change<T>(&self, change: impl FnOnce(&mut Asked) -> T) -> T {
        let done = change(&mut self.asked());
        self.news.send_replace(());
        done
    }

    /// Waits until this is so. False: not in that time.
    async fn until(&self, within: Duration, is_so: impl Fn(&Asked) -> bool) -> bool {
        let mut news = self.news.subscribe();
        let is_so = async {
            while !is_so(&self.asked()) {
                // It cannot fail: the sender is held here.
                let _ = news.changed().await;
            }
        };
        timeout(within, is_so).await.is_ok()
    }

    /// Asks Windows something beside the others.
    async fn with<T: Send + 'static>(
        &self,
        work: impl FnOnce(&dyn Screens) -> Result<T, String> + Send + 'static,
    ) -> Result<T, String> {
        let screens = Arc::clone(&self.screens);
        let done = tokio::task::spawn_blocking(move || work(&*screens)).await;
        done.unwrap_or_else(|_| Err("Windows didn't say how the monitors are.".into()))
    }

    pub async fn find(&self) -> Result<Found, String> {
        self.with(|screens| screens.find()).await
    }

    /// The next question, for the app, which asks again and again. `known` is the one it shows: it hears when that is over. It waits for no
    /// longer than `within`.
    pub async fn question(&self, known: u64, within: Duration) -> Option<Question> {
        struct Listens<'a>(&'a Arranging);
        impl Drop for Listens<'_> {
            fn drop(&mut self) {
                let mut asked = self.0.asked();
                asked.listens -= 1;
                asked.listened = Some(Instant::now());
            }
        }
        self.change(|asked| asked.listens += 1);
        let _listens = Listens(self);
        self.until(within, |asked| {
            asked.is_open != (asked.id == known && known > 0)
        })
        .await;
        let asked = self.asked();
        let since = asked.shown.map_or(Duration::ZERO, |at| at.elapsed());
        asked.is_open.then(|| Question {
            id: asked.id,
            left: self.waits.answer.saturating_sub(since).as_secs(),
        })
    }

    /// The app has the question on the monitors.
    pub fn is_shown(&self, id: u64) {
        self.change(|asked| {
            if asked.is_open && asked.id == id && asked.shown.is_none() {
                asked.shown = Some(Instant::now());
            }
        });
    }

    /// Somebody answered. One that is over has no answer any more.
    pub fn answer(&self, id: u64, keeps: bool) {
        self.change(|asked| {
            if asked.is_open && asked.id == id && asked.answer.is_none() {
                asked.answer = Some(keeps);
            }
        });
    }

    /// Arranges them like this, when somebody says that it is to stay. Else all is as it was, and why. `ends` comes when Sidegrid is to stop.
    pub async fn arrange(
        self: &Arc<Self>,
        next: Vec<One>,
        ends: impl Future<Output = ()>,
    ) -> Result<Change, No> {
        let Ok(turn) = Arc::clone(&self.turn).try_lock_owned() else {
            let busy = "The monitors are just being arranged. Answer that first.";
            return Err(if self.asked().returns { RETURNS } else { busy }.into());
        };
        if self.asked().ends {
            return Err(CLOSING.into());
        }
        // What is there now is no "before" as long as an older one still has to go back.
        if !self.follows().await {
            let own = Arc::clone(self);
            tokio::spawn(async move {
                let _turn = turn;
                own.settle(None).await;
            });
            return Err(RETURNS.into());
        }
        let found = self.find().await?;
        if found.is_remote {
            return Err(
                "Somebody uses this PC over Remote Desktop, so its monitors stay as they are."
                    .into(),
            );
        }
        if is_same(&found.on, &next) {
            return Ok(Change {
                before: found.on.clone(),
                left: found.on,
            });
        }
        if let [first, more @ ..] = found.away(&next).as_slice() {
            let more = match more.len() {
                0 => String::new(),
                more => format!(" and {more} more"),
            };
            let are = if more.is_empty() { "isn't" } else { "aren't" };
            let is = if more.is_empty() { "is" } else { "are" };
            let named = format!(
                "{}{more} {are} connected or {is} off. Nothing was changed.",
                first.called()
            );
            let say = "A monitor isn't connected or is off. Nothing was changed.";
            return Err(No {
                say: say.into(),
                named: Some(named),
            });
        }
        let has_app = |asked: &Asked| {
            asked.listens > 0 || asked.listened.is_some_and(|at| at.elapsed() < LISTENS)
        };
        if !self.until(self.waits.app, has_app).await {
            return Err("The Sidegrid app has to run on this PC to ask whether the monitors are right. Nothing was changed.".into());
        }
        let test = next.clone();
        self.with(move |screens| screens.test(&test)).await?;
        // From here on it is finished whatever comes: whoever asked can have gone.
        let own = Arc::clone(self);
        let before = found.on;
        let (says, mut hears) = oneshot::channel();
        tokio::spawn(async move { own.tries(turn, (before, next), says).await });
        let done = tokio::select! {
            done = &mut hears => done,
            () = ends => {
                self.change(|asked| asked.ends = true);
                hears.await
            }
        };
        let done = done.unwrap_or_else(|_| Err("The monitors couldn't be arranged.".into()));
        done.map_err(No::from)
    }

    /// Has the turn until all is as it is to be, and says before that how it went when that takes long.
    async fn tries(
        &self,
        turn: OwnedMutexGuard<()>,
        (before, next): (Vec<One>, Vec<One>),
        says: oneshot::Sender<Result<Change, String>>,
    ) {
        self.asked().is_own = true;
        let guard = match self.watched(&before, &next) {
            Ok(guard) => guard,
            Err(why) => {
                self.asked().is_own = false;
                return drop(says.send(Err(why)));
            }
        };
        let went = self.tried(&before, next).await;
        if went.is_err() {
            let was = before.clone();
            if self
                .with(move |screens| go_back(screens, &was))
                .await
                .is_err()
            {
                let _ = says.send(Err(RETURNS.into()));
                return self.settle(guard).await;
            }
        }
        mark::remove(&self.root);
        self.asked().is_own = false;
        if let Some(guard) = guard {
            guard.over();
        }
        drop(turn);
        let _ = says.send(went.map(|left| Change { before, left }));
    }

    /// Notes what there is before anything is changed, and has the second process look after it.
    fn watched(&self, before: &[One], next: &[One]) -> Result<Option<guard::Guard>, String> {
        let noted = mark::write(&self.root, before, next);
        noted.map_err(|_| "Can't write to the data folder. Nothing was changed.")?;
        let guard = self.guard.map(|start| start()).transpose();
        guard.map_err(|_| {
            mark::remove(&self.root);
            "Windows doesn't let Sidegrid look after the old arrangement. Nothing was changed."
                .into()
        })
    }

    /// Shows it, asks, and has Windows remember it. How it is then, or why it can't stay.
    async fn tried(&self, before: &[One], next: Vec<One>) -> Result<Vec<One>, String> {
        if self.asked().ends {
            return Err(CLOSING.into());
        }
        let try_it = next.clone();
        self.with(move |screens| screens.show(&try_it, false))
            .await?;
        self.change(|asked| {
            asked.id += 1;
            asked.is_open = true;
            (asked.shown, asked.answer) = (None, None);
        });
        let keeps = self.hears().await;
        self.change(|asked| asked.is_open = false);
        keeps?;
        let now = self
            .with(move |screens| {
                screens.show(&next, true)?;
                // Windows has saved it by now, so it stays even when it can't be read.
                Ok(screens.find().map_or(next, |found| found.on))
            })
            .await?;
        if is_same(&now, before) {
            return Err("Windows didn't take the arrangement.".into());
        }
        Ok(now)
    }

    /// Whether somebody wants it to stay, and why it can't.
    async fn hears(&self) -> Result<(), String> {
        let is_over = |asked: &Asked| asked.answer.is_some() || asked.ends;
        let is_seen = |asked: &Asked| asked.shown.is_some() || is_over(asked);
        if !self.until(self.waits.shown, is_seen).await {
            return Err("The question whether to keep it couldn't be shown, so the monitors are as they were.".into());
        }
        self.until(self.waits.answer, is_over).await;
        let (answer, ends) = {
            let asked = self.asked();
            (asked.answer, asked.ends)
        };
        match answer {
            None if ends => Err(CLOSING.into()),
            Some(true) => Ok(()),
            Some(false) => Err("The monitors are as they were.".into()),
            None => Err("Nobody chose Keep, so the monitors are as they were.".into()),
        }
    }
}

#[cfg(test)]
mod tests;
