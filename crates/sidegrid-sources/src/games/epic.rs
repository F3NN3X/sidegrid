//! Epic's games: its launcher keeps one file for each that is installed. No hours are in it, and no pictures.
use super::files::{inside, stamp, text};
use super::{Game, Origin, Shop, Start, here, named, plain, sized};
use serde_json::Value;
use std::path::{Path, PathBuf};

const LARGEST: u64 = 2 * 1024 * 1024;

fn manifests(root: &Path) -> Vec<(PathBuf, std::fs::Metadata)> {
    inside(root, |name| name.ends_with(".item"))
}

pub fn stamped(root: &Path) -> u64 {
    let all = manifests(root);
    stamp(all.iter().map(|(path, about)| (path.as_path(), about)))
}

/// One part of the launcher's address. Nothing in it can end the part, or begin another.
fn is_part(text: &str) -> bool {
    let is_fine = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.');
    (1..=128).contains(&text.len()) && text.bytes().all(is_fine)
}

/// As the launcher's own shortcuts on the desktop have it.
pub fn address(space: &str, item: &str, app: &str) -> Option<Start> {
    [space, item, app].into_iter().all(is_part).then(|| {
        Start::Address(format!(
            "com.epicgames.launcher://apps/{space}%3A{item}%3A{app}?action=launch&silent=true"
        ))
    })
}

/// The one that this file is of.
pub fn game(path: &Path) -> Option<Game> {
    let file: Value = serde_json::from_str(&text(path, LARGEST)?).ok()?;
    let said = |key: &str| file[key].as_str().unwrap_or_default();
    let app = said("AppName");
    let kinds = file["AppCategories"].as_array();
    let is_game = kinds.is_none_or(|all| all.iter().any(|kind| kind == "games"));
    // What is bought for a game has a file of its own, which names the game.
    let main = said("MainGameAppName");
    let is_more = !main.is_empty() && main != app;
    if !is_game || is_more || file["bIsIncompleteInstall"] == true || app.is_empty() {
        return None;
    }
    Some(Game {
        id: format!("epic-{}", plain(app)),
        name: named(said("DisplayName"))?,
        shop: Shop::Epic,
        cover: None,
        wide: None,
        played: None,
        seconds: None,
        size: sized(file["InstallSize"].as_u64()),
        folder: here(said("InstallLocation")),
        origin: Origin::File(path.to_path_buf()),
        start: address(said("CatalogNamespace"), said("CatalogItemId"), app),
    })
}

pub fn games(root: &Path) -> Vec<Game> {
    let all = manifests(root).into_iter();
    all.filter_map(|(path, _)| game(&path)).collect()
}
