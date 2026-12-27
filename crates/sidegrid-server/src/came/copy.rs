//! Copies all that the preview has to where the real one keeps it. It is put together beside that place, read back from the disk, and then
//! gets its name in one step: so it is there whole or not at all, whenever it is cut off. In the preview's folder nothing is changed, and
//! what else is beside the new one isn't looked at.
use super::Came;
use crate::displays;
use crate::folder;
use crate::pc::{file::move_new, private_file};
use crate::store::{self, Doc, Kind, Refused, Store, disk};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{self, ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// What is only of use where it is: it is made again, or says how a server ran there.
const STAYS: [&str; 5] = [
    "cache",
    "logs",
    "server.lock",
    "state/run.json",
    // The one between the preview's server and the agents.
    "state/agents.key",
];
/// The settings of the agents, as they were. Only this user may read them, also here.
const PRIVATE: &str = "agents-before";
/// How the studio is laid out and what a window didn't get saved. It is the browser's own file, so without it everything else still comes.
const STUDIO: &str = "cache/webview/EBWebView/Default/Local Storage";
const SETTINGS: &str = "state/settings.json";
const AGENTS: &str = "state/agents.json";

/// What is done. Whoever hears it can end it with an error: then nothing is there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// So many bytes of so many are written, or were read again.
    Copied(u64, u64),
    Read(u64, u64),
    /// It is as this one needs it, and all of it is on the disk.
    Whole,
    There,
}

/// Why it isn't there. Nothing was changed then.
#[derive(Debug)]
pub enum Why {
    /// Whoever hears the steps ended it.
    Ended,
    /// The disk has so many bytes less than it needs. None: it is full, and nobody knows by how much.
    Full(Option<u64>),
    /// This one can't be read or written.
    Cannot(PathBuf, io::Error),
    /// What was read back isn't what was written, or the preview has another one.
    Differs(PathBuf),
    /// A save or a restore of the preview's was cut off, and can't be brought to its end here.
    CutOff,
}

fn cannot(file: &Path) -> impl FnOnce(io::Error) -> Why {
    move |e| match e.kind() {
        ErrorKind::StorageFull | ErrorKind::QuotaExceeded => Why::Full(None),
        _ => Why::Cannot(file.to_path_buf(), e),
    }
}

type Sum = [u8; 32];

struct One {
    /// From the data folder down.
    name: PathBuf,
    bytes: u64,
}

/// By its name from the data folder down, as this file writes them.
fn plain(name: &Path) -> String {
    name.to_string_lossy().replace('\\', "/").to_lowercase()
}

/// All files from here down, and the folders before what is in them. Also those that a save has not put in their place yet: with one that
/// was cut off the document comes back by them. A link is no file of ours: nothing here ever read what is behind one.
fn list(
    root: &Path,
    within: &Path,
    found: &mut Vec<One>,
    folders: &mut Vec<PathBuf>,
) -> Result<(), Why> {
    let folder = root.join(within);
    let no = || cannot(&folder);
    for entry in fs::read_dir(&folder).map_err(no())? {
        let entry = entry.map_err(no())?;
        let name = within.join(entry.file_name());
        let about = entry.metadata().map_err(cannot(&entry.path()))?;
        if STAYS.contains(&plain(&name).as_str()) || about.file_type().is_symlink() {
            continue;
        }
        if about.is_dir() {
            folders.push(name.clone());
            list(root, &name, found, folders)?;
        } else {
            let bytes = about.len();
            found.push(One { name, bytes });
        }
    }
    Ok(())
}

/// Reads all of a file, gives each part of it on, and says what it is.
fn read(file: &Path, mut part: impl FnMut(&[u8]) -> Result<(), Why>) -> Result<Sum, Why> {
    let opened = disk::patiently(|| File::open(file));
    let mut opened = opened.map_err(cannot(file))?;
    let mut hash = Sha256::new();
    let mut buffer = vec![0; 256 * 1024];
    loop {
        match opened.read(&mut buffer).map_err(cannot(file))? {
            0 => return Ok(hash.finalize().into()),
            n => {
                hash.update(&buffer[..n]);
                part(&buffer[..n])?;
            }
        }
    }
}

fn copy(from: &Path, to: &Path, is_private: bool) -> Result<Sum, Why> {
    let mut out = if is_private {
        // Made with nothing in it, so that nobody else can open it before it has.
        let made = private_file::create(to, b"");
        made.and_then(|()| File::options().write(true).open(to))
    } else {
        File::create_new(to)
    }
    .map_err(cannot(to))?;
    let sum = read(from, |part| out.write_all(part).map_err(cannot(to)))?;
    // Some things go when they are so many days old.
    if let Ok(when) = fs::metadata(from).and_then(|about| about.modified()) {
        let _ = out.set_modified(when);
    }
    Ok(sum)
}

fn refused(file: &Path) -> impl FnOnce(Refused) -> Why {
    move |why| match why {
        Refused::Full => Why::Full(None),
        why => Why::Cannot(file.to_path_buf(), io::Error::other(format!("{why:?}"))),
    }
}

/// Goes on with what was cut off, as the preview's own next start would, and looks whether every document is the one it would have then.
fn start(from: &Path, made: &Path) -> Result<Store, Why> {
    let theirs = store::documents(from).map_err(cannot(from))?;
    let store = Store::open(made, env!("CARGO_PKG_VERSION"));
    if store::is_cut_off(made) {
        return Err(Why::CutOff);
    }
    let ours = store::documents(made).map_err(cannot(made))?;
    let mut names = theirs.keys().chain(ours.keys());
    // One that can't be used is put aside.
    let is_other = |name: &&String| {
        let one = theirs.get(*name);
        one != Some(&None) && one != ours.get(*name)
    };
    match names.find(is_other) {
        Some(name) => Err(Why::Differs(made.join(name))),
        None => Ok(store),
    }
}

/// Has the server start where the preview's was, whatever is usual here: every display shows its key there. Settings that can't be used say
/// nothing: they are put aside, the last good ones count, and the port is the one where the preview was last.
fn at_port(store: &Store, port: u16) -> Result<(), Refused> {
    store.look_at(&Doc::new(Kind::Settings, None)?);
    let is_lost = store::lost_settings(store.root()).is_some();
    let last = displays::last_port(store).unwrap_or(port);
    store.change_settings(&|settings| {
        let Some(settings) = settings.as_object_mut() else {
            return;
        };
        let network = settings.entry("network").or_insert_with(|| json!({}));
        let Some(network) = network.as_object_mut() else {
            return;
        };
        if is_lost {
            network.insert("port".into(), last.into());
        } else {
            network.entry("port").or_insert_with(|| port.into());
        }
    })?;
    // They are the last good ones too: those count while another program holds the file.
    store.settings(Duration::ZERO);
    Ok(())
}

/// They are switched on for the preview. Here nobody has seen yet what is written where, but what the files were like before is known.
fn agents_off(before: Option<&[u8]>) -> Option<Value> {
    let mut agents: Value = serde_json::from_slice(before?).ok()?;
    let all = agents.as_object_mut()?;
    all.insert("on".into(), false.into());
    all.insert("limits".into(), false.into());
    all.remove("codex");
    Some(agents)
}

/// What a copy alone doesn't do.
fn fit(made: &Path, from: &Path, port: u16) -> Result<(), Why> {
    at_port(&start(from, made)?, port).map_err(refused(&made.join(SETTINGS)))?;
    let agents = made.join(AGENTS);
    let before = disk::read(made, &agents).map_err(cannot(&agents))?;
    if let Some(off) = agents_off(before.as_deref()) {
        let json = serde_json::to_vec_pretty(&off).unwrap_or_default();
        disk::write(made, &agents, &json).map_err(cannot(&agents))?;
    }
    let came = Came {
        from: from.to_path_buf(),
        settled: false,
        seen: false,
    };
    came.write(made).map_err(cannot(made))
}

/// The studio's own part, when the browser lets it be read.
fn bring_studio(from: &Path, made: &Path) {
    let (from, to) = (from.join(STUDIO), made.join(STUDIO));
    if disk::is_missing(&from) || disk::is_link_itself(&from) {
        return;
    }
    let (mut all, mut folders) = (Vec::new(), Vec::new());
    let mut bring = || {
        list(&from, Path::new(""), &mut all, &mut folders)?;
        fs::create_dir_all(&to).map_err(cannot(&to))?;
        for folder in &folders {
            fs::create_dir_all(to.join(folder)).map_err(cannot(&to))?;
        }
        for one in &all {
            copy(&from.join(&one.name), &to.join(&one.name), false)?;
        }
        Ok::<(), Why>(())
    };
    if bring().is_err() {
        // A part of it is worse than none.
        let _ = fs::remove_dir_all(made.join("cache"));
    }
}

/// Whether there is something to bring.
pub fn is_there(from: &Path) -> bool {
    ["mine", "state"].iter().any(|one| from.join(one).is_dir())
}

/// Copies what is in `from`, for a server that begins at `port`, unless `to` is there already: then nothing is done. `free` says how many
/// bytes the disk of a folder still takes. For who has made sure that nobody else has either folder.
pub fn come(
    from: &Path,
    to: &Path,
    port: u16,
    free: impl FnOnce(&Path) -> Option<u64>,
    hears: &mut dyn FnMut(Step) -> io::Result<()>,
) -> Result<(), Why> {
    let made = folder::coming(to);
    let within = to.parent().unwrap_or(to);
    // What was cut off before is begun anew, also when somebody made the other one since.
    if !disk::is_missing(&made) {
        disk::remove_itself(within, &made).map_err(cannot(&made))?;
    }
    if !disk::is_missing(to) {
        return Ok(());
    }
    let done = put_together(from, &made, port, free, hears).and_then(|()| {
        hears(Step::Whole).map_err(|_| Why::Ended)?;
        disk::retry(|| move_new(&made, to)).map_err(cannot(to))
    });
    if done.is_err() {
        let _ = disk::remove_itself(within, &made);
        return done;
    }
    // It is there, whatever is said now.
    let _ = hears(Step::There);
    Ok(())
}

fn put_together(
    from: &Path,
    made: &Path,
    port: u16,
    free: impl FnOnce(&Path) -> Option<u64>,
    hears: &mut dyn FnMut(Step) -> io::Result<()>,
) -> Result<(), Why> {
    let mut say = |step| {
        hears(step).map_err(|e| match e.kind() {
            ErrorKind::StorageFull => Why::Full(None),
            _ => Why::Ended,
        })
    };
    let (mut all, mut folders) = (Vec::new(), Vec::new());
    list(from, Path::new(""), &mut all, &mut folders)?;
    let bytes: u64 = all.iter().map(|one| one.bytes).sum();
    fs::create_dir_all(made).map_err(cannot(made))?;
    if let Some(less) = free(made)
        .and_then(|free| bytes.checked_sub(free))
        .filter(|less| *less > 0)
    {
        return Err(Why::Full(Some(less)));
    }
    for folder in &folders {
        let folder = made.join(folder);
        fs::create_dir_all(&folder).map_err(cannot(&folder))?;
    }
    let mut sums = Vec::new();
    let mut had = 0;
    say(Step::Copied(0, bytes))?;
    for one in &all {
        let is_private = one.name.starts_with(PRIVATE);
        sums.push(copy(
            &from.join(&one.name),
            &made.join(&one.name),
            is_private,
        )?);
        had += one.bytes;
        say(Step::Copied(had, bytes))?;
    }
    disk::flush(made).map_err(cannot(made))?;
    had = 0;
    for (one, sum) in all.iter().zip(sums) {
        let file = made.join(&one.name);
        if read(&file, |_| Ok(()))? != sum {
            return Err(Why::Differs(file));
        }
        had += one.bytes;
        say(Step::Read(had, bytes))?;
    }
    fit(made, from, port)?;
    bring_studio(from, made);
    disk::flush(made).map_err(cannot(made))
}
