//! Games from the Xbox app: packages of Windows with a `MicrosoftGame.config` in their folder. That file says the name and the pictures.
use super::files::{first, text, within};
use super::{Game, Origin, Picture, Shop, Start, here, named, plain};
use std::path::{Path, PathBuf};

const LARGEST: u64 = 1024 * 1024;
const CONFIG: &str = "MicrosoftGame.config";

/// A package that is installed, as Windows has it.
#[derive(Debug, Clone, PartialEq)]
pub struct Package {
    /// Its name with that of who made it, such as `Maker.Game_8wekyb3d8bbwe`.
    pub family: String,
    pub name: String,
    pub folder: PathBuf,
}

/// Of the first element with this name, what an attribute of it says.
fn attribute(file: &str, element: &str, name: &str) -> Option<String> {
    let mut rest = file;
    loop {
        rest = &rest[rest.find('<')? + 1..];
        if let Some(own) = rest.strip_prefix(element)
            && own.starts_with(|c: char| c.is_whitespace())
        {
            let own = &own[..own.find('>')?];
            let mut all = own.match_indices(name).map(|(at, _)| (at, at + name.len()));
            let (_, from) = all.find(|(at, end)| {
                own[..*at].ends_with(char::is_whitespace)
                    && own[*end..].trim_start().starts_with('=')
            })?;
            let value = own[from..].trim_start().strip_prefix('=')?.trim_start();
            let quote = value.chars().next().filter(|c| matches!(c, '"' | '\''))?;
            let value = &value[1..];
            let value = &value[..value.find(quote)?];
            let plain = [
                ("&quot;", "\""),
                ("&apos;", "'"),
                ("&lt;", "<"),
                ("&gt;", ">"),
                ("&amp;", "&"),
            ];
            let plain = plain
                .iter()
                .fold(value.to_string(), |all, (from, to)| all.replace(from, to));
            return Some(plain);
        }
    }
}

/// The name Windows starts one by: the family, and which of its programs.
pub fn app(family: &str, id: &str) -> Option<Start> {
    let (name, maker) = family.rsplit_once('_')?;
    let is_name = |text: &str, most: usize| {
        let is_fine = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-');
        (1..=most).contains(&text.len()) && text.bytes().all(is_fine)
    };
    let is_maker = maker.len() == 13 && maker.bytes().all(|b| b.is_ascii_alphanumeric());
    let is_whole = is_name(name, 50) && is_maker && is_name(id, 64);
    is_whole.then(|| Start::Address(format!("shell:AppsFolder\\{family}!{id}")))
}

pub fn game(package: &Package) -> Option<Game> {
    let folder = &here(package.folder.to_str()?)?;
    let config = text(&folder.join(CONFIG), LARGEST)?;
    let looks = |name: &str| attribute(&config, "ShellVisuals", name);
    // It can be a name that only Windows can look up. Then it is the one that Windows says.
    let own = looks("DefaultDisplayName").filter(|name| !name.starts_with("ms-resource"));
    let picture = |names: &[&str]| {
        let all = names
            .iter()
            .filter_map(|name| within(folder, &looks(name)?));
        first(all).and_then(Picture::of)
    };
    let manifest = text(&folder.join("AppxManifest.xml"), LARGEST);
    let id = manifest.and_then(|file| attribute(&file, "Application", "Id"));
    Some(Game {
        id: format!("xbox-{}", plain(&package.family)),
        name: named(&package.name).or_else(|| named(&own?))?,
        shop: Shop::Xbox,
        cover: picture(&["Square480x480Logo", "Square150x150Logo", "StoreLogo"]),
        wide: picture(&["SplashScreenImage"]),
        played: None,
        seconds: None,
        size: None,
        folder: Some(folder.clone()),
        origin: Origin::Package(package.clone()),
        start: id.and_then(|id| app(&package.family, &id)),
    })
}

pub fn games(packages: &[Package]) -> Vec<Game> {
    packages.iter().filter_map(game).collect()
}

/// Made-up ones, for a debug build: a folder for each, with the name of its family.
pub fn made_up(root: &Path) -> Vec<Package> {
    let all = super::files::inside(root, |_| true).into_iter();
    let one = |(folder, _): (PathBuf, _)| {
        let family = folder.file_name()?.to_str()?.to_string();
        let name = String::new();
        Some(Package {
            family,
            name,
            folder,
        })
    };
    all.filter_map(one).collect()
}
