//! Steam's games: a manifest for each in the folders of its library, their pictures in its cache, and the times of whoever played last.
use super::files::{first, inside, stamp, text};
use super::vdf::Vdf;
use super::{Game, Origin, Picture, Shop, Start, here, minutes, moment, named, sized};
use std::collections::HashMap;
use std::fs::Metadata;
use std::path::{Path, PathBuf};

const LARGEST: u64 = 1024 * 1024;
/// The file with the times has all that somebody ever set in Steam.
const LARGEST_OWN: u64 = 48 * 1024 * 1024;
const MOST_LIBRARIES: usize = 32;
/// In `StateFlags`: all of it is here.
const INSTALLED: u64 = 4;
/// What games need or are made with, which Steam keeps like a game. A manifest doesn't say so, and the one file of Steam that does is in a
/// form of its own that changes, so these are known by their numbers.
const NO_GAMES: [u64; 32] = [
    // Steamworks Common Redistributables, and the Source SDK with its bases.
    228_980, 211, 215, 218, 243_730, 243_750, // Steam Linux Runtime.
    1_070_560, 1_391_110, 1_628_350, 4_183_110, 4_690_330,
    // Proton, from 3.7 to 11, and what it needs for games with a guard against cheats.
    858_280, 930_400, 961_940, 996_510, 1_054_830, 1_113_280, 1_245_040, 1_420_170, 1_493_710,
    1_580_130, 1_887_720, 2_180_100, 2_230_260, 2_348_590, 2_805_730, 3_086_180, 3_658_110,
    4_628_710, 4_628_740, 1_161_040, 1_826_330,
];

/// Every folder with games, that of Steam itself first.
fn libraries(root: &Path) -> Vec<PathBuf> {
    let list = text(&root.join("steamapps/libraryfolders.vdf"), LARGEST);
    let list = list.and_then(|text| Vdf::read(&text));
    let others = list.iter().flat_map(Vdf::all).filter_map(|(_, one)| {
        // Until 2021 the folder stood there by itself.
        let path = match one {
            Vdf::Text(path) => path.as_str(),
            Vdf::Map(_) => one.text("path")?,
        };
        here(path)
    });
    let mut all = vec![root.to_path_buf()];
    for path in others.take(MOST_LIBRARIES) {
        let is_known = |own: &PathBuf| same(own) == same(&path);
        if !all.iter().any(is_known) {
            all.push(path);
        }
    }
    all.into_iter().map(|path| path.join("steamapps")).collect()
}

fn same(path: &Path) -> String {
    let path = path.to_string_lossy().to_lowercase().replace('/', "\\");
    path.trim_end_matches('\\').to_string()
}

fn manifests(folder: &Path) -> Vec<(PathBuf, Metadata)> {
    inside(folder, |name| {
        name.starts_with("appmanifest_") && name.ends_with(".acf")
    })
}

/// The settings of whoever used Steam last. The name of the folder is the number of an account, and goes no further than here.
fn own(root: &Path) -> Option<(PathBuf, Metadata)> {
    let all = inside(&root.join("userdata"), |name| {
        name.bytes().all(|b| b.is_ascii_digit())
    });
    let all = all.into_iter().filter_map(|(folder, _)| {
        let file = folder.join("config/localconfig.vdf");
        let about = file.metadata().ok()?;
        Some((file, about))
    });
    all.max_by_key(|(_, about)| about.modified().ok())
}

pub fn stamped(root: &Path) -> u64 {
    let alone = known([root.join("steamapps/libraryfolders.vdf")]);
    let games = libraries(root).into_iter().flat_map(|own| manifests(&own));
    let all: Vec<_> = alone.chain(own(root)).chain(games).collect();
    stamp(all.iter().map(|(path, about)| (path.as_path(), about)))
}

fn known(all: impl IntoIterator<Item = PathBuf>) -> impl Iterator<Item = (PathBuf, Metadata)> {
    let all = all.into_iter();
    all.filter_map(|path| path.metadata().ok().map(|about| (path, about)))
}

/// The same for the pictures of these games: Steam fetches them after the game, and others when the shop has new ones. A new one changes the
/// folder it comes into, and one that is written over is looked at itself.
pub fn pictured(root: &Path, games: &[Game]) -> u64 {
    let cache = root.join("appcache/librarycache");
    let of = |game: &Game| {
        let shown = [&game.cover, &game.wide].into_iter().flatten();
        let shown = shown.filter_map(|picture| match picture {
            Picture::File(path, _) => Some(path.clone()),
            Picture::Library(_) => None,
        });
        let own = inside(&cache.join(game.id.trim_start_matches("steam-")), |_| true);
        own.into_iter().chain(known(shown.collect::<Vec<_>>()))
    };
    let all: Vec<_> = known([cache.clone()])
        .chain(games.iter().flat_map(of))
        .collect();
    stamp(all.iter().map(|(path, about)| (path.as_path(), about)))
}

/// A picture of a game: Steam has kept them in three ways, one after the other.
fn picture(cache: &Path, folders: &[PathBuf], app: u64, names: &[&str]) -> Option<Picture> {
    let own = cache.join(app.to_string());
    let of = |name: &&str| {
        let flat = cache.join(format!("{app}_{name}"));
        let deeper = folders.iter().map(|folder| folder.join(name));
        first([own.join(name), flat].into_iter().chain(deeper))
    };
    names.iter().find_map(of).and_then(Picture::of)
}

/// The file of a game in one of the folders. It has the number of the game in its name, and one that says another inside is none.
fn manifest_of(folder: &Path, app: u64) -> PathBuf {
    folder.join(format!("appmanifest_{app}.acf"))
}

/// `cache`: where the pictures are, for whoever shows them.
fn game(manifest: &Path, cache: Option<&Path>, played: &HashMap<u64, (u64, u64)>) -> Option<Game> {
    let file = Vdf::read(&text(manifest, LARGEST)?)?;
    let app = file
        .number("appid")
        .filter(|app| (1..=u64::from(u32::MAX)).contains(app))?;
    let is_named = manifest
        .file_name()
        .zip(manifest_of(Path::new(""), app).file_name())
        .is_some_and(|(is, wanted)| is.eq_ignore_ascii_case(wanted));
    if !is_named {
        return None;
    }
    if NO_GAMES.contains(&app) || file.number("stateflags")? & INSTALLED == 0 {
        return None;
    }
    let (at, spent) = played.get(&app).copied().unwrap_or_default();
    let folder = file
        .text("installdir")
        .and_then(|name| super::files::within(Path::new(""), name));
    let folders = cache.map(|cache| inside(&cache.join(app.to_string()), |_| true));
    let folders: Vec<_> = folders
        .unwrap_or_default()
        .into_iter()
        .filter_map(|(path, about)| about.is_dir().then_some(path))
        .collect();
    let covers = [
        "library_600x900.jpg",
        "library_capsule.jpg",
        "library_600x900.png",
    ];
    let wides = [
        "library_hero.jpg",
        "library_hero.png",
        "header.jpg",
        "library_header.jpg",
    ];
    Some(Game {
        id: format!("steam-{app}"),
        name: named(file.text("name")?)?,
        shop: Shop::Steam,
        cover: cache.and_then(|cache| picture(cache, &folders, app, &covers)),
        wide: cache.and_then(|cache| picture(cache, &folders, app, &wides)),
        played: moment(at.max(file.number("lastplayed").unwrap_or_default())),
        seconds: minutes(spent),
        size: sized(file.number("sizeondisk")),
        folder: folder.and_then(|name| Some(manifest.parent()?.join("common").join(name))),
        origin: Origin::File(manifest.to_path_buf()),
        start: Some(Start::Address(format!("steam://rungameid/{app}"))),
    })
}

/// When each was played last, in seconds since 1970, and for how many minutes in all.
fn times(root: &Path) -> HashMap<u64, (u64, u64)> {
    let file = own(root).and_then(|(path, _)| Vdf::read(&text(&path, LARGEST_OWN)?));
    let apps = file
        .as_ref()
        .and_then(|file| file.at(&["software", "valve", "steam", "apps"]));
    let all = apps.map(Vdf::all).unwrap_or_default().iter();
    let of = |(app, one): &(String, Vdf)| {
        let number = |name| one.number(name).unwrap_or_default();
        Some((
            app.parse().ok()?,
            (number("lastplayed"), number("playtime")),
        ))
    };
    all.filter_map(of).collect()
}

/// The one with this number, from its own file. Neither its pictures nor its hours are looked for.
pub fn one(root: &Path, app: u64) -> Option<Game> {
    let mut all = libraries(root).into_iter();
    all.find_map(|folder| game(&manifest_of(&folder, app), None, &HashMap::new()))
}

pub fn games(root: &Path) -> Vec<Game> {
    let (cache, times) = (root.join("appcache/librarycache"), times(root));
    let all = libraries(root).into_iter().flat_map(|own| manifests(&own));
    all.filter_map(|(path, _)| game(&path, Some(&cache), &times))
        .collect()
}
