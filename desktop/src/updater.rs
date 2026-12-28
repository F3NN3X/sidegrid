//! Updates: looks for one, fetches it and has it installed. Only what is signed with our key counts, whoever gave it, and only a version
//! that is newer than this one. Nothing is installed before the user says so in a window of ours.
use crate::install::{self, End, Note};
use crate::releases::{self, Missed, Silence};
use crate::server::Keeper;
use crate::{closing, engine::Engine, installed, rescue, running, windows};
use serde::Serialize;
use sidegrid_server::{clock, log, store};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager, WebviewWindow};
use tauri_plugin_updater::Update;

/// The start of the PC has enough to do.
const FIRST: Duration = Duration::from_secs(20);
const EACH: Duration = Duration::from_secs(10 * 60);
const DAY: u64 = 24 * 60 * 60;
/// After a time when nobody answered.
const HOUR: u64 = 60 * 60;
/// How often a window hears how much has come.
const TELLS: Duration = Duration::from_millis(250);

#[derive(Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "kebab-case")]
enum Doing {
    #[default]
    Nothing,
    Looking,
    Fetching,
    /// Makes the backup.
    Saving,
    Leaving,
}

#[derive(Clone, Serialize)]
struct Wrong {
    /// What it was that didn't go.
    during: Doing,
    say: String,
    /// There can be no backup, and no server that could make one: the user can go on without.
    without: bool,
}

impl Wrong {
    fn new(during: Doing, say: impl Into<String>) -> Self {
        Self {
            during,
            say: say.into(),
            without: false,
        }
    }
}

/// The user said that this version is to be installed.
#[derive(Clone)]
struct Wanted {
    version: String,
    /// The window it was said in. Without it nobody waits for it any more.
    window: String,
    without_backup: bool,
}

#[derive(Default)]
struct Now {
    doing: Doing,
    /// When somebody answered last, and when it was tried last.
    looked: Option<u64>,
    tried: Option<u64>,
    /// Why nobody named a version when it was tried last.
    silence: Option<Silence>,
    /// Whose versions `named` are.
    channel: Option<&'static str>,
    /// What the two addresses named, in the order it is tried in: one that isn't right hides nothing.
    named: Vec<Update>,
    /// The one of them that is shown.
    found: Option<Update>,
    /// The installer of what was found, when it is here.
    file: Option<PathBuf>,
    /// What came and wasn't signed right, until the next start.
    refused: HashSet<String>,
    wanted: Option<Wanted>,
    percent: Option<u64>,
    wrong: Option<Wrong>,
    /// The version the user doesn't want to hear of now.
    later: Option<String>,
    note: Option<Note>,
}

/// The same file, called the same version, under the same signature.
fn mark(update: &Update) -> String {
    let (version, file) = (&update.version, &update.download_url);
    format!("{version} {file} {}", update.signature)
}

impl Now {
    /// What was refused comes last.
    fn has(&mut self, mut named: Vec<Update>) {
        named.sort_by_key(|update| self.refused.contains(&mark(update)));
        self.found = named.first().cloned();
        self.named = named;
        self.file = None;
    }

    /// Nothing is known of the versions of this kind.
    fn begins(&mut self, channel: &'static str) {
        self.has(Vec::new());
        (self.looked, self.silence, self.wanted) = (None, None, None);
        self.channel = Some(channel);
    }
}

#[derive(Default)]
pub struct Updates(Mutex<Now>);

impl Updates {
    fn now(&self) -> MutexGuard<'_, Now> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// How the last one went, for the windows to say.
    pub fn after(note: Option<Note>) -> Self {
        Self(Mutex::new(Now {
            note,
            ..Now::default()
        }))
    }
}

/// Changes something, and the windows hear that there is something else to show.
fn change<T>(app: &AppHandle, change: impl FnOnce(&mut Now) -> T) -> T {
    let done = change(&mut app.state::<Updates>().now());
    for window in windows::ours(app) {
        let _ = window.eval("dispatchEvent(new Event('sidegrid-update'))");
    }
    done
}

/// Begins with something when nothing else is going on.
fn begin(app: &AppHandle, doing: Doing) -> bool {
    change(app, |now| {
        let is_free = now.doing == Doing::Nothing;
        if is_free {
            (now.doing, now.wrong, now.percent) = (doing, None, None);
        }
        is_free
    })
}

fn is_beta(app: &AppHandle) -> bool {
    !app.package_info().version.pre.is_empty()
}

/// Whose versions the user wants. Without a choice those of the kind they have.
fn channel(app: &AppHandle) -> &'static str {
    let (settings, _) = store::settings(app.state::<Keeper>().root(), Duration::ZERO);
    let chosen = settings.updates.and_then(|updates| updates.channel);
    let beta = chosen.map_or_else(|| is_beta(app), |chosen| chosen.to_string() == "beta");
    if beta { "beta" } else { "stable" }
}

/// Whether it looks by itself, and whether it fetches by itself.
fn by_itself(app: &AppHandle) -> (bool, bool) {
    let (settings, _) = store::settings(app.state::<Keeper>().root(), Duration::ZERO);
    let updates = settings.updates;
    let looks = updates.as_ref().and_then(|updates| updates.check);
    let fetches = updates.as_ref().and_then(|updates| updates.download);
    (looks != Some(false), fetches == Some(true))
}

/// Asks whether there is a newer version. That nobody answered is only an error when the user asked.
async fn look(app: &AppHandle, by_user: bool) {
    if !begin(app, Doing::Looking) {
        return;
    }
    let channel = channel(app);
    let answer = releases::ask(app, channel).await;
    let root = app.state::<Keeper>().root().to_path_buf();
    change(app, |now| {
        now.doing = Doing::Nothing;
        now.tried = Some(clock::now());
        if now.channel != Some(channel) {
            now.begins(channel);
        }
        now.silence = answer.as_ref().err().copied();
        match answer {
            Ok(named) => {
                now.has(named);
                now.looked = now.tried;
                let found = now.found.as_ref();
                now.file = found.and_then(|update| file_here(&root, update));
            }
            Err(Silence::Nobody) if by_user => {
                let say = "Update list unavailable. Check again later.";
                now.wrong = Some(Wrong::new(Doing::Looking, say));
            }
            Err(_) => {}
        }
    });
    Box::pin(go_on(app)).await;
}

fn file_of(root: &Path, update: &Update) -> PathBuf {
    // It was read as a version, so it is a name too.
    install::folder(root).join(format!("{}.exe", update.version))
}

/// The installer, when it was fetched before.
fn file_here(root: &Path, update: &Update) -> Option<PathBuf> {
    let file = file_of(root, update);
    releases::open(&file, update).is_ok().then_some(file)
}

/// Fetches what was found. When it can't be had, what else was named is tried.
async fn fetch(app: &AppHandle, by_user: bool) {
    let named = {
        let updates = app.state::<Updates>();
        let now = updates.now();
        let is_open = |u: &&Update| by_user || !now.refused.contains(&mark(u));
        let named = now.named.iter().filter(is_open).cloned();
        named.collect::<Vec<_>>()
    };
    if named.is_empty() {
        return change(app, |now| now.wanted = None);
    }
    if !begin(app, Doing::Fetching) {
        return;
    }
    let mut missed = Vec::new();
    let mut here = None;
    for update in named {
        change(app, |now| {
            (now.found, now.percent) = (Some(update.clone()), None);
        });
        match get(app, &update).await {
            Ok(file) => {
                here = Some((update, file));
                break;
            }
            Err(Missed { why, is_false }) => {
                if is_false {
                    let updates = app.state::<Updates>();
                    updates.now().refused.insert(mark(&update));
                }
                missed.push((mark(&update), why));
            }
        }
    }
    change(app, |now| {
        now.doing = Doing::Nothing;
        if let Some((update, file)) = here {
            (now.found, now.file) = (Some(update), Some(file));
            return;
        }
        now.wanted = None;
        let named = std::mem::take(&mut now.named);
        now.has(named);
        if let Some(found) = &now.found {
            let own = mark(found);
            let why = missed.iter().find(|(of, _)| *of == own);
            let why = why.map_or("no source has it", |(_, why)| why.trim_end_matches('.'));
            let say = format!(
                "Couldn't download version {}. Retry. Details: {why}.",
                found.version
            );
            now.wrong = Some(Wrong::new(Doing::Fetching, say));
        }
    });
    Box::pin(go_on(app)).await;
}

async fn get(app: &AppHandle, update: &Update) -> Result<PathBuf, Missed> {
    let root = app.state::<Keeper>().root().to_path_buf();
    if let Some(file) = file_here(&root, update) {
        return Ok(file);
    }
    let mut told = Instant::now();
    let came = |had: u64, all: Option<u64>| {
        if told.elapsed() >= TELLS {
            told = Instant::now();
            let percent = all.map(|all| (had * 100 / all.max(1)).min(100));
            change(app, |now| now.percent = percent);
        }
    };
    let bytes = releases::fetch(update, came).await?;
    install::clean(&root, true);
    let file = file_of(&root, update);
    let written = fs::create_dir_all(install::folder(&root));
    let written = written.and_then(|()| releases::put(&file, &bytes));
    written.map(|()| file).map_err(|e| Missed {
        why: format!("it can't be kept: {e}"),
        is_false: false,
    })
}

/// What comes next whenever nothing is going on: the versions of the other kind when that was chosen, then what the user wants, and then
/// what is done by itself. What went wrong isn't tried again by itself.
async fn go_on(app: &AppHandle) {
    let channel = channel(app);
    let is_other = change(app, |now| {
        let is_other = now.channel.is_some_and(|had| had != channel);
        if is_other && now.doing == Doing::Nothing {
            now.begins(channel);
        }
        is_other
    });
    if is_other {
        return look(app, false).await;
    }
    let (is_wanted, is_here, is_wrong) = {
        let updates = app.state::<Updates>();
        let now = updates.now();
        (
            now.wanted.is_some(),
            now.file.is_some(),
            now.wrong.is_some(),
        )
    };
    if is_here {
        install_wanted(app).await;
    } else if is_wanted || (by_itself(app).1 && !is_wrong) {
        fetch(app, is_wanted).await;
    }
}

pub fn follow(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move { go_on(&app).await });
}

fn is_due(now: &Now, at: u64) -> bool {
    let since = |time: Option<u64>| time.map_or(u64::MAX, |time| at.saturating_sub(time));
    since(now.looked) >= DAY && since(now.tried) >= HOUR
}

/// Looks soon after the start, and then once a day.
pub fn keep(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(FIRST);
        let note = app.state::<Updates>().now().note.clone();
        let is_done = note.is_some_and(|note| note.end == Some(End::Finished));
        install::clean(app.state::<Keeper>().root(), is_done);
        if installed::folder(&app.package_info().name).is_none() {
            return;
        }
        loop {
            let is_due = is_due(&app.state::<Updates>().now(), clock::now());
            if by_itself(&app).0 && is_due {
                tauri::async_runtime::block_on(look(&app, false));
            }
            std::thread::sleep(EACH);
        }
    });
}

/// What the windows show.
#[derive(Serialize)]
pub struct Told {
    installed: bool,
    version: String,
    beta: bool,
    doing: Doing,
    /// When somebody answered last.
    looked: Option<String>,
    /// When it was tried last nobody answered, or nobody had a list of these versions.
    silence: Option<Silence>,
    /// Whose versions are looked for.
    channel: &'static str,
    found: Option<Found>,
    /// It is installed as soon as it is here.
    wanted: bool,
    percent: Option<u64>,
    wrong: Option<Wrong>,
    after: Option<After>,
}

#[derive(Serialize)]
struct Found {
    version: String,
    /// Whoever keeps the list wrote it: text, and nothing else.
    news: String,
    ready: bool,
    later: bool,
}

#[derive(Serialize)]
struct After {
    from: String,
    to: String,
    done: bool,
    /// Not all programs from before could be put back yet.
    open: bool,
    why: Option<String>,
}

#[tauri::command]
pub fn update_state(app: AppHandle) -> Told {
    let package = app.package_info();
    let version = package.version.to_string();
    let channel = channel(&app);
    let updates = app.state::<Updates>();
    let now = updates.now();
    let found = now.found.as_ref().map(|update| Found {
        version: update.version.clone(),
        news: update.body.clone().unwrap_or_default(),
        ready: now.file.is_some(),
        later: now.later.as_ref() == Some(&update.version),
    });
    let after = now.note.as_ref().map(|note| After {
        from: note.from.clone(),
        to: note.to.clone(),
        done: note.end == Some(End::Finished),
        open: note.end.is_none(),
        why: note.why.clone(),
    });
    Told {
        installed: installed::folder(&package.name).is_some(),
        beta: is_beta(&app),
        version,
        doing: now.doing,
        looked: now.looked.map(clock::iso),
        silence: now.silence,
        channel,
        found,
        wanted: now.wanted.is_some(),
        percent: now.percent,
        wrong: now.wrong.clone(),
        after,
    }
}

#[tauri::command]
pub async fn update_look(app: AppHandle) {
    if installed::folder(&app.package_info().name).is_some() {
        look(&app, true).await;
    }
}

/// Until the next start, or until there is a newer one.
#[tauri::command]
pub fn update_later(app: AppHandle) {
    change(&app, |now| {
        now.wanted = None;
        now.later = now.found.as_ref().map(|update| update.version.clone());
    });
}

/// How the last one went was said.
#[tauri::command]
pub fn update_seen(app: AppHandle) {
    let root = app.state::<Keeper>().root().to_path_buf();
    // One without an end is still needed, to put back the programs from before.
    if install::note(&root).is_some_and(|note| note.end.is_some()) {
        install::forget_note(&root);
    }
    change(&app, |now| now.note = None);
}

/// The user said so in a window of ours, of this version. It is fetched first when it isn't here. It takes as long as the backup does, and
/// then the app goes.
#[tauri::command]
pub async fn update_install(window: WebviewWindow, version: String, without_backup: bool) {
    let app = window.app_handle();
    let window = window.label().to_string();
    change(app, |now| {
        now.wrong = None;
        now.wanted = Some(Wanted {
            version,
            window,
            without_backup,
        });
    });
    // While something else is going on, that goes on with this.
    if app.state::<Updates>().now().doing == Doing::Nothing {
        go_on(app).await;
    }
}

/// Installs what is here, when it is what the user said.
async fn install_wanted(app: &AppHandle) {
    let ready = {
        let updates = app.state::<Updates>();
        let mut now = updates.now();
        if now.doing != Doing::Nothing {
            return;
        }
        let ready = now.found.clone().zip(now.file.clone());
        ready.zip(now.wanted.take())
    };
    let Some(((update, file), wanted)) = ready else {
        return;
    };
    // Another version came in its place, or nobody waits any more: it is only here then.
    let is_the_one = update.version == wanted.version;
    if !is_the_one || app.get_webview_window(&wanted.window).is_none() {
        return change(app, |_| ());
    }
    if !begin(app, Doing::Saving) {
        return;
    }
    let own = app.clone();
    let left = tauri::async_runtime::spawn_blocking(move || {
        let done = leave(&own, &update, &file, &wanted);
        done.inspect(|()| log::say(&format!("version {} is installed now", update.version)))
    });
    let went_wrong = |e: tauri::Error| Err(Wrong::new(Doing::Saving, e.to_string()));
    match left.await.unwrap_or_else(went_wrong) {
        Ok(()) => {
            change(app, |now| now.doing = Doing::Leaving);
            // Every window saves first.
            closing::quit(app);
        }
        Err(wrong) => {
            log::say(&format!("it isn't installed: {}", wrong.say));
            change(app, |now| {
                (now.doing, now.wrong) = (Doing::Nothing, Some(wrong));
            });
        }
    }
}

fn leave(app: &AppHandle, update: &Update, file: &Path, wanted: &Wanted) -> Result<(), Wrong> {
    let wrong = |say: String| Wrong::new(Doing::Saving, say);
    closing::all_saved(app, &wanted.window).map_err(wrong)?;
    releases::open(file, update).map_err(|why| {
        // It is fetched anew.
        let _ = fs::remove_file(file);
        change(app, |now| now.file = None);
        wrong(format!(
            "Verification failed. The installer was blocked. Download again. Details: {why}"
        ))
    })?;
    if !wanted.without_backup {
        back_up(app)?;
        // It can have taken minutes.
        closing::all_saved(app, &wanted.window).map_err(wrong)?;
    }
    let engine = app.state::<Engine>();
    let windows = windows::ours(app).into_iter();
    let windows = windows.map(|window| window.label().to_owned());
    let windows = windows.map(|label| match label.as_str() {
        // What helped until then has nothing to help with.
        rescue::LABEL => ("studio".to_string(), None),
        _ => (label.clone(), engine.at(&label)),
    });
    let versions = (update.current_version.as_str(), update.version.as_str());
    let said = update.raw_json.clone();
    let root = app.state::<Keeper>().root().to_path_buf();
    install::begin(&root, file, versions, said, windows.collect()).map_err(|e| {
        wrong(format!(
            "Couldn't start installer. Check permissions and retry. Details: {e}."
        ))
    })
}

/// Has the server make it. Without one, which can be what the update puts right, the app makes the same backup itself.
fn back_up(app: &AppHandle) -> Result<(), Wrong> {
    let no = |why: String, without| Wrong {
        during: Doing::Saving,
        say: format!(
            "Installation paused. Backup failed. Resolve the problem and retry. Details: {why}"
        ),
        without,
    };
    if let Some(run) = app.state::<Keeper>().run() {
        return running::back_up(&run).map_err(|why| no(why, false));
    }
    let app = app.clone();
    // On its own: what keeps the server from starting can be in the files, and stop this too.
    let made = std::thread::spawn(move || {
        let keeper = app.state::<Keeper>();
        keeper.alone(|store| store.back_up_before_update())
    });
    match made.join() {
        Ok(Ok(_)) => Ok(()),
        Ok(Err(why)) => Err(no(why.say, true)),
        Err(_) => Err(no("your files can't be read.".to_string(), true)),
    }
}

#[test]
fn it_looks_once_a_day_and_sooner_when_nobody_answered() {
    let now = |looked, tried| Now {
        looked,
        tried,
        ..Now::default()
    };
    let at = 10 * DAY;
    assert!(is_due(&now(None, None), at));
    assert!(!is_due(&now(None, Some(at - HOUR + 1)), at));
    assert!(is_due(&now(None, Some(at - HOUR)), at));
    assert!(!is_due(&now(Some(at - DAY + 1), Some(at - DAY + 1)), at));
    assert!(is_due(&now(Some(at - DAY), Some(at - DAY)), at));
}
