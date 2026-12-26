//! Steam's games: a manifest for each in the folders of its library, their pictures in its cache, and the times of whoever played last.
use super::files::{first, inside, stamp, text};
use super::vdf::Vdf;
use super::{Game, Picture, Shop, Start, minutes, moment, named, sized};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

const LARGEST: u64 = 1024 * 1024;
/// The file with the times has all that somebody ever set in Steam.
const LARGEST_OWN: u64 = 48 * 1024 * 1024;
const MOST_LIBRARIES: usize = 32;
/// In `StateFlags`: all of it is here.
const INSTALLED: u64 = 4;
/// What other games need, which Steam keeps as a game.
const NO_GAMES: [u64; 1] = [228_980];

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
        let is_whole = path.as_bytes().get(1..3) == Some(b":\\") && !super::is_elsewhere(path);
        is_whole.then(|| PathBuf::from(path))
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

fn manifests(folder: &Path) -> Vec<(PathBuf, std::fs::Metadata)> {
    inside(folder, |name| {
        name.starts_with("appmanifest_") && name.ends_with(".acf")
    })
}

/// The settings of whoever used Steam last. The name of the folder is the number of an account, and goes no further than here.
fn own(root: &Path) -> Option<(PathBuf, std::fs::Metadata)> {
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
    let list = root.join("steamapps/libraryfolders.vdf");
    let pictures = root.join("appcache/librarycache");
    let alone = [list, pictures].into_iter();
    let alone = alone.filter_map(|path| path.metadata().ok().map(|about| (path, about)));
    let games = libraries(root).into_iter().flat_map(|own| manifests(&own));
    let all: Vec<_> = alone.chain(own(root)).chain(games).collect();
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

fn game(manifest: &Path, cache: &Path, played: &HashMap<u64, (u64, u64)>) -> Option<Game> {
    let file = Vdf::read(&text(manifest, LARGEST)?)?;
    let app = file
        .number("appid")
        .filter(|app| (1..=u64::from(u32::MAX)).contains(app))?;
    if NO_GAMES.contains(&app) || file.number("stateflags")? & INSTALLED == 0 {
        return None;
    }
    let (at, spent) = played.get(&app).copied().unwrap_or_default();
    let folder = file
        .text("installdir")
        .and_then(|name| super::files::within(Path::new(""), name));
    let folders = inside(&cache.join(app.to_string()), |_| true);
    let folders: Vec<_> = folders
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
        cover: picture(cache, &folders, app, &covers),
        wide: picture(cache, &folders, app, &wides),
        played: moment(at.max(file.number("lastplayed").unwrap_or_default())),
        seconds: minutes(spent),
        size: sized(file.number("sizeondisk")),
        folder: folder.and_then(|name| Some(manifest.parent()?.join("common").join(name))),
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

pub fn games(root: &Path) -> Vec<Game> {
    let (cache, times) = (root.join("appcache/librarycache"), times(root));
    let all = libraries(root).into_iter().flat_map(|own| manifests(&own));
    all.filter_map(|(path, _)| game(&path, &cache, &times))
        .collect()
}
