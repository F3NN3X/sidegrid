//! The games that are installed on this PC: from Steam, Epic and Xbox, and those the user added. Only what the shops keep here is read, and
//! nothing is written or asked of anybody. It is read while something wants to know, and again only when a file of it is another one.
mod epic;
mod files;
mod known;
mod running;
mod shelf;
mod steam;
#[cfg(test)]
mod tests;
mod vdf;
mod xbox;

use crate::blocking::Calls;
use crate::host::{Context, PictureFile, Run, Source};
use crate::reading::{Reading, State};
use known::Known;
pub use known::{find, is_id, name_of};
use running::Running;
use serde_json::{Value, json};
use shelf::Shelf;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
pub use xbox::Package;

/// The setting with the user's own.
const OWN: &str = "games.own";
/// How often it is looked at whether anybody wants to know.
const ASKED: Duration = Duration::from_secs(1);
/// How often it is looked at whether a file is another one, and which games run.
const EVERY: Duration = Duration::from_secs(5);
/// Nobody has more. What a file says beyond this is left out.
const MOST: usize = 2_000;
const LONGEST_NAME: usize = 120;
/// A thousand terabytes, and a hundred years.
const LARGEST_SIZE: u64 = 1_000_000_000_000_000;
const LONGEST_PLAYED: u64 = 100 * 366 * 24 * 60;
/// Steam began in 2003.
const FIRST_PLAYED: u64 = 1_041_379_200;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shop {
    Steam,
    Epic,
    Xbox,
    Own,
}

impl Shop {
    const ALL: [Self; 4] = [Self::Steam, Self::Epic, Self::Xbox, Self::Own];

    pub fn id(self) -> &'static str {
        match self {
            Self::Steam => "steam",
            Self::Epic => "epic",
            Self::Xbox => "xbox",
            Self::Own => "own",
        }
    }

    fn title(self) -> &'static str {
        match self {
            Self::Steam => "Steam",
            Self::Epic => "Epic",
            Self::Xbox => "Xbox",
            Self::Own => "Your own",
        }
    }
}

/// How one is started. Every part of it was held to its shape when it was made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Start {
    /// What Windows' shell opens: the address that the shop's own shortcuts have, or the name of a package.
    Address(String),
    /// A program of the user's list, by its id there.
    Program(String),
}

#[derive(Debug, Clone, PartialEq)]
enum Picture {
    /// A file of the shop, and when it was written, as a number.
    File(PathBuf, u64),
    /// One of the user's library: `mine/<name>`.
    Library(String),
}

impl Picture {
    fn of(path: PathBuf) -> Option<Self> {
        let about = path.metadata().ok()?;
        let stamp = files::stamp([(path.as_path(), &about)]);
        Some(Self::File(path, stamp))
    }
}

/// What a game was read from, so that starting it reads that and nothing else.
#[derive(Debug, Clone, PartialEq)]
enum Origin {
    File(PathBuf),
    Package(Package),
    Settings,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Game {
    pub id: String,
    pub name: String,
    shop: Shop,
    cover: Option<Picture>,
    wide: Option<Picture>,
    /// In milliseconds since 1970.
    played: Option<u64>,
    seconds: Option<u64>,
    size: Option<u64>,
    /// Where it is, or the file of the program itself.
    folder: Option<PathBuf>,
    origin: Origin,
    /// None: what its shop says of it isn't what can be started.
    pub start: Option<Start>,
}

/// A name as it is shown: one line, and an end to it.
fn named(text: &str) -> Option<String> {
    let text: String = text.chars().filter(|c| !c.is_control()).collect();
    let text: String = text.trim().chars().take(LONGEST_NAME).collect();
    (!text.is_empty()).then_some(text)
}

/// Small letters and digits, and a dash for all else: a part of a name.
fn plain(text: &str) -> String {
    let text = text.to_lowercase();
    let words = text.split(|c: char| !c.is_ascii_lowercase() && !c.is_ascii_digit());
    let words: Vec<_> = words.filter(|word| !word.is_empty()).collect();
    words.join("-").chars().take(100).collect()
}

fn sized(bytes: Option<u64>) -> Option<u64> {
    bytes.filter(|bytes| (1..=LARGEST_SIZE).contains(bytes))
}

fn minutes(spent: u64) -> Option<u64> {
    (1..=LONGEST_PLAYED).contains(&spent).then_some(spent * 60)
}

/// A time in seconds since 1970, when it can be one.
fn moment(at: u64) -> Option<u64> {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs();
    (FIRST_PLAYED..=now + 24 * 3600)
        .contains(&at)
        .then_some(at * 1000)
}

/// A place that a file of a shop names: a whole path on a drive of this PC. None for any other. Even looking there can send this
/// user's name to another PC, or wait for it a long time. A link on `C:` that leads to another PC is followed all the same: only somebody
/// who may write there already can lay one, and looking at each part of each path would cost more than it keeps out.
fn here(path: &str) -> Option<PathBuf> {
    let path = path.replace('/', "\\");
    let has_drive = path.as_bytes().first().is_some_and(u8::is_ascii_alphabetic)
        && path.as_bytes().get(1..3) == Some(b":\\");
    (has_drive && !is_elsewhere(&path)).then(|| PathBuf::from(path))
}

fn is_elsewhere(path: &str) -> bool {
    #[cfg(windows)]
    return crate::win::names::remote(path);
    #[cfg(not(windows))]
    return path.starts_with("\\\\");
}

/// A colour of its own for each name, dark enough for white letters.
fn color(name: &str) -> String {
    let hash = name.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |all, b| {
        (all ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    });
    let hue = (hash % 360) as f64;
    let (light, strong) = (0.33, 0.42);
    let part = |n: f64| {
        let k = (n + hue / 30.0) % 12.0;
        let reach = strong * f64::min(light, 1.0 - light);
        let part = light - reach * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0);
        (part * 255.0).round() as u8
    };
    format!("#{:02x}{:02x}{:02x}", part(0.0), part(8.0), part(4.0))
}

/// Those the user added, as the settings have them.
fn own(all: &Value) -> Vec<Game> {
    let one = |own: &Value| {
        let id = own["id"].as_str()?;
        let picture = |key: &str| {
            let name = own[key].as_str()?;
            Some(Picture::Library(name.to_string()))
        };
        Some(Game {
            id: format!("own-{}", plain(id)),
            name: named(own["title"].as_str()?)?,
            shop: Shop::Own,
            cover: picture("picture"),
            wide: picture("wide"),
            played: None,
            seconds: None,
            size: None,
            folder: None,
            origin: Origin::Settings,
            start: Some(Start::Program(own["program"].as_str()?.to_string())),
        })
    };
    told_apart(all.as_array().into_iter().flatten().filter_map(one))
}

/// Each id once. Where two games of a shop come to the same, it is the first of them, for who shows them and for who starts one.
fn told_apart(all: impl IntoIterator<Item = Game>) -> Vec<Game> {
    let mut seen = HashSet::new();
    let all = all.into_iter();
    all.filter(|game| seen.insert(game.id.clone())).collect()
}

/// Where the shops keep what they know.
#[derive(Default, Clone)]
struct Places {
    steam: Option<PathBuf>,
    epic: Option<PathBuf>,
    /// Made-up packages are in here. None: Windows is asked, where `asks` says so.
    xbox: Option<PathBuf>,
    asks: bool,
}

/// The folder with made-up shops. Only a debug build looks at it, and it never looks at the real ones: a test, or a try of ours, has no
/// business with what somebody plays.
fn made_up() -> Option<PathBuf> {
    std::env::var_os("SIDEGRID_GAMES").map(PathBuf::from)
}

/// What opens the address of a shop: Windows' own shell, which gives it to the program that is there for it.
pub fn opener() -> PathBuf {
    if cfg!(debug_assertions) {
        return made_up().unwrap_or_default().join("opener.exe");
    }
    let windows = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
    Path::new(&windows).join("explorer.exe")
}

impl Places {
    fn there() -> Self {
        if cfg!(debug_assertions) {
            return made_up()
                .map(|root| Self::in_folder(&root))
                .unwrap_or_default();
        }
        #[cfg(windows)]
        let steam = crate::win::registry::steam_folder();
        #[cfg(not(windows))]
        let steam = None::<String>;
        let data = std::env::var_os("ProgramData").map(PathBuf::from);
        Self {
            steam: steam.and_then(|path| here(&path)),
            epic: data.map(|data| data.join("Epic\\EpicGamesLauncher\\Data\\Manifests")),
            xbox: None,
            asks: true,
        }
    }

    fn in_folder(root: &Path) -> Self {
        Self {
            steam: Some(root.join("steam")),
            epic: Some(root.join("epic")),
            xbox: Some(root.join("xbox")),
            asks: false,
        }
    }

    fn packages(&self) -> Vec<Package> {
        if let Some(root) = &self.xbox {
            return xbox::made_up(root);
        }
        #[cfg(windows)]
        if self.asks {
            return crate::win::packages::all();
        }
        Vec::new()
    }

    fn games(&self, shop: Shop, own: &Value) -> Vec<Game> {
        let of = |root: &Option<PathBuf>, read: fn(&Path) -> Vec<Game>| {
            root.as_deref().map(read).unwrap_or_default()
        };
        told_apart(match shop {
            Shop::Steam => of(&self.steam, steam::games),
            Shop::Epic => of(&self.epic, epic::games),
            Shop::Xbox => xbox::games(&self.packages()),
            Shop::Own => self::own(own),
        })
    }
}

/// All there is to say at one moment.
#[derive(Debug, Clone, PartialEq)]
struct Look {
    games: Vec<Game>,
    running: HashSet<String>,
}

/// All of them as they are shown.
fn together(all: impl IntoIterator<Item = Game>) -> Vec<Game> {
    let mut games: Vec<_> = all.into_iter().collect();
    games.sort_by_cached_key(|game| (game.name.to_lowercase(), game.id.clone()));
    games.truncate(MOST);
    games
}

/// The addresses of the pictures, by the id of the game: first the cover, then the wide one.
type Shown = HashMap<String, [Option<String>; 2]>;

fn pictures(context: &Context, games: &[Game]) -> Shown {
    let one = |game: &Game| {
        let of = |field: &str, picture: &Option<Picture>| {
            let file = match picture.as_ref()? {
                Picture::File(path, stamp) => PictureFile::Path(path, *stamp),
                Picture::Library(name) => PictureFile::Library(name),
            };
            context.picture_file(&format!("games.{}.{field}", game.id), file)
        };
        (
            game.id.clone(),
            [of("cover", &game.cover), of("wide", &game.wide)],
        )
    };
    games.iter().map(one).collect()
}

fn readings(look: &Look, shown: &Shown) -> Vec<Reading> {
    let row = |game: &Game| {
        let [cover, wide] = shown.get(&game.id).cloned().unwrap_or_default();
        json!({
            "id": game.id, "name": game.name, "shop": game.shop.id(), "color": color(&game.name),
            "cover": cover, "wide": wide, "played": game.played, "time": game.seconds, "size": game.size,
            "running": look.running.contains(&game.id),
        })
    };
    let count = |shop: Shop| look.games.iter().filter(|game| game.shop == shop).count();
    let shops = Shop::ALL.into_iter().filter(|shop| count(*shop) > 0);
    let shops = shops.map(|s| json!({ "id": s.id(), "name": s.title(), "count": count(s) }));
    let last = look.games.iter().filter(|game| game.played.is_some());
    let last = last.max_by_key(|game| game.played);
    let id = |game: &Game| game.id.clone();
    vec![
        Reading::new("games.last", last.map(id)),
        Reading::new("games.pick", last.or(look.games.first()).map(id)),
        Reading::new("games", look.games.iter().map(row).collect::<Vec<_>>()),
        Reading::new("games.shops", shops.collect::<Vec<_>>()),
    ]
}

pub struct Games;

impl Source for Games {
    fn id(&self) -> &'static str {
        "games"
    }
    fn declares(&self) -> &'static [&'static str] {
        &["games"]
    }
    fn run<'a>(&'a self, context: &'a Context) -> Run<'a> {
        Box::pin(async move {
            serve(context, Places::there(), known::shown()).await;
            Ok(())
        })
    }
}

async fn serve(context: &Context, places: Places, known: &Known) {
    // Each shop by itself: a drive that doesn't answer keeps the others from nothing.
    let shops = [Shop::Steam, Shop::Epic, Shop::Xbox];
    let shelves = shops.map(|shop| Arc::new(Mutex::new(Shelf::new(places.clone(), shop))));
    let calls = shops.map(|_| Calls::default());
    let mut read: [Option<Vec<Game>>; 3] = Default::default();
    let (running, runs) = (Arc::new(Mutex::new(Running::default())), Calls::default());
    let mut last: Option<Look> = None;
    let mut shown = Shown::new();
    context.state(State::Ok { note: None });
    loop {
        if !["games", "games.last", "games.pick", "games.shops"]
            .iter()
            .any(|name| context.wanted(name))
        {
            if !context.pause(ASKED).await {
                return;
            }
            continue;
        }
        let look = |shelf: &Mutex<Shelf>| locked(shelf).look();
        let (steam, epic, xbox) = tokio::join!(
            calls[0].ask(&shelves[0], look),
            calls[1].ask(&shelves[1], look),
            calls[2].ask(&shelves[2], look),
        );
        // None: a disk takes its time. What was known stays until it has answered.
        for ((shop, now), read) in shops.into_iter().zip([steam, epic, xbox]).zip(&mut read) {
            if let Some(now) = now {
                known.learn(shop, &now);
                *read = Some(now);
            }
        }
        if read.iter().any(Option::is_some) {
            let own = own(&context.setting(OWN).unwrap_or_default());
            let all = read.iter().flatten().flatten().cloned();
            let mut now = Look {
                games: together(all.chain(own)),
                running: last.as_ref().map(|l| l.running.clone()).unwrap_or_default(),
            };
            let mut say = |now: &Look| {
                if last.as_ref() == Some(now) {
                    return;
                }
                if last.as_ref().is_none_or(|last| last.games != now.games) {
                    shown = pictures(context, &now.games);
                }
                context.publish(readings(now, &shown));
                last = Some(now.clone());
            };
            say(&now);
            // Only then what runs: that looks at the folder of each game, wherever its shop says it is.
            if places.asks {
                let folders = now.games.iter();
                let folders = folders.filter_map(|g| Some((g.id.clone(), g.folder.clone()?)));
                let folders: Vec<_> = folders.collect();
                let look = move |running: &Mutex<Running>| {
                    let folders = folders
                        .iter()
                        .map(|(id, path)| (id.as_str(), path.as_path()));
                    locked(running).of(folders)
                };
                if let Some(running) = runs.ask(&running, look).await {
                    now.running = running;
                    say(&now);
                }
            }
        }
        tokio::select! {
            goes_on = context.pause(EVERY) => if !goes_on { return },
            () = context.changed() => {}
        }
    }
}

fn locked<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
