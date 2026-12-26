//! The games that are installed on this PC: from Steam, Epic and Xbox, and those the user added. Only what the shops keep here is read, and
//! nothing is written or asked of anybody. It is read while something wants to know, and again only when a file of it is another one.
mod epic;
mod files;
mod running;
mod steam;
#[cfg(test)]
mod tests;
mod vdf;
mod xbox;

use crate::blocking::Calls;
use crate::host::{Context, PictureFile, Run, Source};
use crate::reading::{Reading, State};
use running::Running;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
pub use xbox::Package;

/// The setting with the user's own.
const OWN: &str = "games.own";
/// How often it is looked at whether anybody wants to know.
const ASKED: Duration = Duration::from_secs(1);
/// How often it is looked at whether a file is another one, and which games run.
const EVERY: Duration = Duration::from_secs(5);
/// How often Windows is asked for its packages, which takes longer.
const PACKAGES_EVERY: Duration = Duration::from_secs(60);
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

/// Whether a path is on another PC, where looking can take a long time.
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
            start: Some(Start::Program(own["program"].as_str()?.to_string())),
        })
    };
    all.as_array()
        .into_iter()
        .flatten()
        .filter_map(one)
        .collect()
}

/// Where the shops keep what they know.
#[derive(Default)]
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
        let steam = crate::win::registry::steam_folder().filter(|path| !is_elsewhere(path));
        #[cfg(not(windows))]
        let steam = None::<String>;
        let data = std::env::var_os("ProgramData").map(PathBuf::from);
        Self {
            steam: steam.map(|path| PathBuf::from(path.replace('/', "\\"))),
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
        match shop {
            Shop::Steam => of(&self.steam, steam::games),
            Shop::Epic => of(&self.epic, epic::games),
            Shop::Xbox => xbox::games(&self.packages()),
            Shop::Own => self::own(own),
        }
    }
}

/// The game with this id as it is on this PC at this moment, for whoever starts it. Only its own shop is looked through. `own` is what the
/// settings have of the user's. It waits for the disk.
pub fn find(id: &str, own: &Value) -> Option<Game> {
    find_in(&Places::there(), id, own)
}

fn find_in(places: &Places, id: &str, own: &Value) -> Option<Game> {
    let (shop, _) = id.split_once('-')?;
    let shop = Shop::ALL.into_iter().find(|own| own.id() == shop)?;
    let mut all = places.games(shop, own).into_iter();
    all.find(|game| game.id == id)
}

/// What was read, and what of the files it was read from.
struct Shelf {
    places: Places,
    steam: (Option<u64>, Vec<Game>),
    epic: (Option<u64>, Vec<Game>),
    xbox: (Option<Instant>, Vec<Game>),
    running: Running,
}

/// All there is to say at one moment.
#[derive(Debug, Clone, PartialEq)]
struct Look {
    games: Vec<Game>,
    running: HashSet<String>,
}

fn again<T: PartialEq + Copy>(
    held: &mut (Option<T>, Vec<Game>),
    now: T,
    read: impl FnOnce() -> Vec<Game>,
) {
    if held.0 != Some(now) {
        *held = (Some(now), read());
    }
}

impl Shelf {
    fn new(places: Places) -> Self {
        Self {
            places,
            steam: (None, Vec::new()),
            epic: (None, Vec::new()),
            xbox: (None, Vec::new()),
            running: Running::default(),
        }
    }

    /// Looks at the files, and reads those of a shop again when one of them is another.
    fn look(&mut self, own: &Value) -> Look {
        let places = &self.places;
        if let Some(root) = &places.steam {
            again(&mut self.steam, steam::stamped(root), || steam::games(root));
        }
        if let Some(root) = &places.epic {
            again(&mut self.epic, epic::stamped(root), || epic::games(root));
        }
        if self.xbox.0.is_none_or(|at| at.elapsed() >= PACKAGES_EVERY) {
            self.xbox = (Some(Instant::now()), places.games(Shop::Xbox, own));
        }
        let shops = [&self.steam.1, &self.epic.1, &self.xbox.1, &self::own(own)];
        let mut games: Vec<_> = shops.into_iter().flatten().cloned().collect();
        games.sort_by_cached_key(|game| (game.name.to_lowercase(), game.id.clone()));
        // One can be in two libraries, after it was moved.
        let mut seen = HashSet::new();
        games.retain(|game| seen.insert(game.id.clone()));
        games.truncate(MOST);
        let folders = games
            .iter()
            .filter_map(|g| Some((g.id.as_str(), g.folder.as_deref()?)));
        let running = if places.asks {
            self.running.of(folders)
        } else {
            HashSet::new()
        };
        Look { games, running }
    }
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
    let last = look.games.iter().max_by_key(|game| game.played);
    vec![
        Reading::new("games.last", last.map(|game| game.id.clone())),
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
            serve(context, Places::there()).await;
            Ok(())
        })
    }
}

async fn serve(context: &Context, places: Places) {
    let shelf = Arc::new(Mutex::new(Shelf::new(places)));
    let calls = Calls::default();
    let mut last: Option<Look> = None;
    let mut shown = Shown::new();
    context.state(State::Ok { note: None });
    loop {
        if !["games", "games.last", "games.shops"]
            .iter()
            .any(|name| context.wanted(name))
        {
            if !context.pause(ASKED).await {
                return;
            }
            continue;
        }
        let own = context.setting(OWN).unwrap_or_default();
        let look = move |shelf: &Mutex<Shelf>| {
            shelf
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .look(&own)
        };
        // None: a disk takes its time. What was known stays until it has answered.
        if let Some(look) = calls.ask(&shelf, look).await
            && last.as_ref() != Some(&look)
        {
            if last.as_ref().is_none_or(|last| last.games != look.games) {
                shown = pictures(context, &look.games);
            }
            context.publish(readings(&look, &shown));
            last = Some(look);
        }
        tokio::select! {
            goes_on = context.pause(EVERY) => if !goes_on { return },
            () = context.changed() => {}
        }
    }
}
