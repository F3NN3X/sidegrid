//! Where updates come from: two addresses that say which versions there are, and the files they name. What they say is only believed when
//! our key signed the file, for that very version and as an installer of this app.
use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use serde::Serialize;
#[cfg(not(feature = "trial"))]
use sidegrid_build::Updates;
use sidegrid_server::log;
use std::cmp::Reverse;
use std::fs::{self, File};
use std::future::{Future, poll_fn};
use std::io::Read;
use std::os::windows::fs::OpenOptionsExt;
use std::path::Path;
use std::pin::pin;
use std::str::FromStr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::Poll;
use std::time::Duration;
use tauri::{AppHandle, Url};
use tauri_plugin_updater::{Error, Update, Updater, UpdaterBuilder, UpdaterExt};
use windows_sys::Win32::Storage::FileSystem::FILE_SHARE_READ;

/// How long one of the two has to say which version there is.
const ANSWER: Duration = Duration::from_secs(8);
/// How long nothing may come while a file is fetched.
const SILENCE: Duration = Duration::from_secs(60);
/// No installer is as large as this. It is in memory until it was looked at: the updater gives it in one piece.
const LARGEST: u64 = 200 * 1024 * 1024;

/// Who says which versions there are.
struct Place {
    /// `beta.json` and `stable.json` are here.
    lists: String,
    /// What the address of an installer has to begin with, for either of them.
    files: Vec<String>,
}

/// All of them are Sidegrid's own: InfoPanel Studio reads others. The preview and the real one have each their own lists, so neither is
/// ever offered the other, which would be installed beside it.
#[cfg(not(feature = "trial"))]
fn places() -> Vec<Place> {
    const GITHUB: &str = "https://github.com/F3NN3X/sidegrid/releases/download/";
    let Updates { site, lists, .. } = sidegrid_build::UPDATES;
    let files = [site.to_string(), format!("{GITHUB}app-")];
    [site.to_string(), format!("{GITHUB}{lists}/")]
        .map(|lists| Place {
            lists,
            files: files.to_vec(),
        })
        .into()
}

/// Whether an address leads to an installer of this app, by its name.
fn is_its_installer(file: &Url) -> bool {
    let name = file.path().rsplit('/').next().unwrap_or_default();
    name.starts_with(&format!("{}_", sidegrid_build::UPDATES.installer))
}

/// The same by what is signed with the file: its name, as with its version. Only for a signature that was found to be right. One key signs the
/// preview and the real one, and whoever changes a list can put the one's file in the place of the other's.
fn is_signed_as_its(signature: &str, version: &str) -> bool {
    let name = format!(
        "file:{}_{version}_x64-setup.exe",
        sidegrid_build::UPDATES.installer
    );
    let text = BASE64_STANDARD.decode(signature.trim()).ok();
    let text = text.and_then(|text| String::from_utf8(text).ok());
    let said = text.as_deref().and_then(|text| text.lines().nth(2));
    let said = said.and_then(|said| said.strip_prefix("trusted comment: "));
    said.is_some_and(|said| said.split('\t').any(|part| part == name))
}

/// Whether a file that our key signed is for this app. A stand-in calls them what it likes.
fn is_for_this(update: &Update) -> bool {
    cfg!(feature = "trial") || is_signed_as_its(&update.signature, &update.version)
}

const OF_ANOTHER: &str = "Incorrect installer for Sidegrid. Download the update again.";

/// A stand-in on this PC, in a build that only tries updates.
#[cfg(feature = "trial")]
fn places() -> Vec<Place> {
    let given = std::env::var("SIDEGRID_TRIAL_PLACES").unwrap_or_default();
    let all: Vec<String> = given.split(',').map(str::to_string).collect();
    let place = |lists: &String| Place {
        lists: lists.clone(),
        files: all.clone(),
    };
    all.iter().map(place).collect()
}

/// GitHub sends on to where it keeps the files, and once within itself when a repository has another name now. Nobody else sends anywhere.
/// `been` are the addresses until now.
fn may_go_on(been: &[Url], to: &Url) -> bool {
    const GITHUB: Option<&str> = Some("github.com");
    const FILES: [&str; 2] = [
        "release-assets.githubusercontent.com",
        "objects.githubusercontent.com",
    ];
    let is_from_github = been.last().and_then(Url::host_str) == GITHUB;
    let is_renamed = to.host_str() == GITHUB && been.len() == 1;
    let is_plain = to.scheme() == "https" && to.port().is_none();
    is_from_github && is_plain && (is_renamed || to.host_str().is_some_and(|h| FILES.contains(&h)))
}

fn client(client: reqwest::ClientBuilder) -> reqwest::ClientBuilder {
    let policy = reqwest::redirect::Policy::custom(|attempt| {
        if may_go_on(attempt.previous(), attempt.url()) {
            attempt.follow()
        } else {
            attempt.error("it sends somewhere else")
        }
    });
    client
        .redirect(policy)
        .read_timeout(SILENCE)
        .https_only(cfg!(not(feature = "trial")))
}

fn updater(builder: UpdaterBuilder, list: &str) -> tauri_plugin_updater::Result<Updater> {
    let builder = builder.endpoints(vec![Url::parse(list)?])?;
    builder.timeout(ANSWER).configure_client(client).build()
}

/// Why nobody named a version.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Silence {
    Nobody,
    /// They answered, but none has a list for these versions.
    NoList,
}

type Heard<T> = Result<T, (Silence, String)>;

async fn ask_one(app: &AppHandle, place: &Place, channel: &str) -> Heard<Option<Update>> {
    let nobody = |why: String| (Silence::Nobody, why);
    let list = format!("{}{channel}.json", place.lists);
    // The updater says the same of an empty answer as of a list with nothing newer in it. It only compares when there is a list.
    let is_there = Arc::new(AtomicBool::new(false));
    let sees = is_there.clone();
    let builder = app.updater_builder().version_comparator(move |own, one| {
        sees.store(true, Ordering::Relaxed);
        one.version > own
    });
    let updater = updater(builder, &list).map_err(|e| nobody(e.to_string()))?;
    let found = updater.check().await.map_err(|e| {
        let silence = match e {
            Error::ReleaseNotFound => Silence::NoList,
            _ => Silence::Nobody,
        };
        (silence, e.to_string())
    })?;
    if !is_there.load(Ordering::Relaxed) {
        return Err((Silence::NoList, format!("{list} is empty")));
    }
    let is_ours = |update: &Update| {
        let mut files = place.files.iter();
        // A stand-in calls them what it likes.
        let is_named = cfg!(feature = "trial") || is_its_installer(&update.download_url);
        is_named && files.any(|start| update.download_url.as_str().starts_with(start))
    };
    if found.as_ref().is_some_and(|update| !is_ours(update)) {
        return Err(nobody("it names a file that is somewhere else".to_string()));
    }
    Ok(found)
}

/// What the answers say together. One list is enough. Without any, somebody who can't be reached could have one: only when all of them
/// answered is there none.
fn together<T>(answers: Vec<Heard<Option<T>>>) -> Result<Vec<T>, Silence> {
    let (lists, silences): (Vec<_>, Vec<_>) = answers.into_iter().partition(Result::is_ok);
    if !lists.is_empty() {
        return Ok(lists.into_iter().flatten().flatten().collect());
    }
    let silences: Vec<_> = silences.into_iter().filter_map(Result::err).collect();
    for (_, why) in &silences {
        log::say(&format!(
            "Couldn't check for updates. Try again later. Details: {why}"
        ));
    }
    let has_none = !silences.is_empty() && silences.iter().all(|(is, _)| *is == Silence::NoList);
    Err(if has_none {
        Silence::NoList
    } else {
        Silence::Nobody
    })
}

/// Asks all of them at once, so that an old list on one hides nothing. Gives what is newer than this version, the newest first. It is only
/// an error when none of them has a list.
pub async fn ask(app: &AppHandle, channel: &'static str) -> Result<Vec<Update>, Silence> {
    let asked: Vec<_> = places()
        .into_iter()
        .map(|place| {
            let app = app.clone();
            tauri::async_runtime::spawn(async move { ask_one(&app, &place, channel).await })
        })
        .collect();
    let mut answers = Vec::new();
    for one in asked {
        let failed = |e: tauri::Error| Err((Silence::Nobody, e.to_string()));
        answers.push(one.await.unwrap_or_else(failed));
    }
    let mut named = together(answers)?;
    newest_first(&mut named, |u| &u.version, &app.package_info().version);
    Ok(named)
}

/// `like` only says what a version is.
fn newest_first<T, V: Ord + FromStr>(all: &mut [T], version: impl Fn(&T) -> &str, _like: &V) {
    all.sort_by_cached_key(|one| Reverse(version(one).parse::<V>().ok()));
}

/// Why a file isn't here.
pub struct Missed {
    pub why: String,
    /// It came, and isn't what our key signed: another try gives the same.
    pub is_false: bool,
}

impl From<Error> for Missed {
    fn from(e: Error) -> Self {
        log::say(&format!(
            "Download failed. Check the connection and retry. Details: {e}"
        ));
        let is_false = matches!(
            e,
            Error::Minisign(_)
                | Error::Base64(_)
                | Error::SignatureUtf8(_)
                | Error::SignedVersionMismatch { .. }
                | Error::MissingSignedVersion
        );
        let why = match e {
            _ if is_false => "Can't verify this update version. Download it again.".to_string(),
            Error::Reqwest(e) if e.is_redirect() => "its address sends somewhere else".to_string(),
            Error::Reqwest(e) if e.is_connect() => "connection failed".to_string(),
            Error::Reqwest(e) if e.is_timeout() => "download stalled".to_string(),
            Error::Reqwest(e) if e.is_body() || e.is_decode() => {
                "connection interrupted".to_string()
            }
            Error::Network(why) => why,
            e => e.to_string(),
        };
        Self { why, is_false }
    }
}

/// Fetches a file, and looks whether it is what was signed. `came` hears how much there is by now, and of how much.
pub async fn fetch(
    update: &Update,
    mut came: impl FnMut(u64, Option<u64>) + Send,
) -> Result<Vec<u8>, Missed> {
    let (mut had, is_too_large) = (0, AtomicBool::new(false));
    let hears = |bytes: usize, all: Option<u64>| {
        had += bytes as u64;
        is_too_large.fetch_or(had.max(all.unwrap_or(0)) > LARGEST, Ordering::Relaxed);
        came(had, all);
    };
    let mut download = pin!(update.download(hears, || {}));
    let bytes = poll_fn(|context| {
        let done = download.as_mut().poll(context);
        if is_too_large.load(Ordering::Relaxed) {
            return Poll::Ready(None);
        }
        done.map(Some)
    });
    let too_large = || Missed {
        why: "download exceeds the size limit".to_string(),
        is_false: true,
    };
    let bytes = bytes.await.ok_or_else(too_large)??;
    if !is_for_this(update) {
        return Err(Missed {
            why: OF_ANOTHER.to_string(),
            is_false: true,
        });
    }
    Ok(bytes)
}

/// Opens the installer so that nobody can change it from here on, and then looks whether it is what was signed, for this version
/// and this app.
pub fn open(file: &Path, update: &Update) -> Result<File, String> {
    let words = |e: std::io::Error| e.to_string();
    let mut options = File::options();
    let opened = options.read(true).share_mode(FILE_SHARE_READ).open(file);
    let mut opened = opened.map_err(words)?;
    if opened.metadata().map_err(words)?.len() > LARGEST {
        return Err("it is far too large".to_string());
    }
    let mut bytes = Vec::new();
    opened.read_to_end(&mut bytes).map_err(words)?;
    update.verify(&bytes).map_err(|e| e.to_string())?;
    if !is_for_this(update) {
        return Err(OF_ANOTHER.to_string());
    }
    Ok(opened)
}

/// The same for the copy that runs the installer, which has no app: `said` is what the address said of the version.
pub fn open_later(file: &Path, said: serde_json::Value) -> Result<File, String> {
    let words = |e: tauri_plugin_updater::Error| e.to_string();
    let builder = tauri::Builder::default().plugin(tauri_plugin_updater::Builder::new().build());
    let app = builder.build(crate::context());
    let app = app.map_err(|e| e.to_string())?;
    // It is asked nothing.
    let list = places().first().map(|place| place.lists.clone());
    let updater = updater(app.updater_builder(), &list.unwrap_or_default()).map_err(words)?;
    let update = updater.restore_update(said).map_err(words)?;
    open(file, &update.ok_or("version already installed or older")?)
}

/// Writes it all the way on the disk: the PC can go off while it is installed.
pub fn put(file: &Path, bytes: &[u8]) -> std::io::Result<()> {
    fs::write(file, bytes)?;
    File::options().write(true).open(file)?.sync_all()
}

#[test]
fn it_is_only_sent_on_by_github_to_itself_once_and_to_its_own_files() {
    let url = |text: &str| Url::parse(text).expect("an address");
    let github = url("https://github.com/F3NN3X/sidegrid/releases/download/app-2.0.0/a.exe");
    let renamed = url("https://github.com/F3NN3X/other/releases/download/app-2.0.0/a.exe");
    let files = url("https://release-assets.githubusercontent.com/a?b=c");
    let first = std::slice::from_ref(&github);
    let second = [github.clone(), renamed.clone()];
    assert!(may_go_on(first, &files) && may_go_on(first, &renamed) && may_go_on(&second, &files));
    assert!(!may_go_on(&second, &github), "once");
    for to in [
        "http://release-assets.githubusercontent.com/a",
        "http://github.com/F3NN3X/other/a.exe",
        "https://github.com:444/F3NN3X/other/a.exe",
        "https://example.com/",
        "https://github.com@example.com/",
    ] {
        assert!(!may_go_on(first, &url(to)), "{to}");
    }
    let from_files = [github.clone(), files.clone()];
    assert!(!may_go_on(&from_files, &github) && !may_go_on(&from_files, &files));
    let themely = url("https://sidegrid.themely.dev/updates/2/beta.json");
    assert!(!may_go_on(std::slice::from_ref(&themely), &files));
    assert!(!may_go_on(&[themely], &github));
}

#[test]
fn an_old_list_hides_nothing_newer() {
    let like = &crate::context::<tauri::test::MockRuntime>()
        .package_info()
        .version
        .clone();
    // The first betas had a 2 in front.
    let mut all = [
        "2.2026.1225-beta.1",
        "2026.1224.1-beta.9",
        "2026.1224.1",
        "2026.1224.1-beta.10",
        "2027.105.1-beta.1",
    ];
    newest_first(&mut all, |version| version, like);
    assert_eq!(
        all,
        [
            "2027.105.1-beta.1",
            "2026.1224.1",
            "2026.1224.1-beta.10",
            "2026.1224.1-beta.9",
            "2.2026.1225-beta.1"
        ]
    );
}

#[test]
fn an_empty_answer_tells_nothing_while_another_cannot_be_reached() {
    let says = |silence| Err((silence, String::new()));
    let empty = || says(Silence::NoList);
    let away = || says(Silence::Nobody);
    let all = |one, other| together::<&str>(vec![one, other]);
    assert_eq!(all(empty(), away()), Err(Silence::Nobody));
    assert_eq!(all(empty(), empty()), Err(Silence::NoList));
    assert_eq!(all(empty(), Ok(None)), Ok(vec![]));
    assert_eq!(all(away(), Ok(Some("2.0.1"))), Ok(vec!["2.0.1"]));
}

#[test]
fn an_installer_of_the_other_one_is_never_taken() {
    let name = sidegrid_build::UPDATES.installer;
    let at = |file: &str| {
        let address =
            format!("https://github.com/F3NN3X/sidegrid/releases/download/app-2.0.0/{file}");
        is_its_installer(&Url::parse(&address).expect("an address"))
    };
    assert!(at(&format!("{name}_2.0.0_x64-setup.exe")));
    for other in ["Sidegrid", "Sidegrid-Preview", "Sidegrid-Trial"] {
        let file = format!("{other}_2.0.0_x64-setup.exe");
        assert_eq!(at(&file), other == name, "{file}");
        // As Tauri's command line writes it.
        let signed = |about: &str| {
            BASE64_STANDARD.encode(format!("untrusted comment: x\nRUQ=\n{about}\nAA==\n"))
        };
        let about = format!("trusted comment: timestamp:1\tfile:{file}\tversion:2.0.0");
        assert_eq!(
            is_signed_as_its(&signed(&about), "2.0.0"),
            other == name,
            "{file}"
        );
        assert!(!is_signed_as_its(&signed(&about), "2.0.1"));
    }
    assert!(!is_signed_as_its("", "2.0.0"));
}
