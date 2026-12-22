//! A font from Google, fetched by this PC when the user chooses it, and never again. Which there are comes with the app, so only the font
//! that is wanted is asked for: its name goes to one host of Google, and its files come from another. Nothing else is said of the user or
//! this PC, and no display ever asks.
use crate::store::{self, LARGEST_FONT};
use sidegrid_sources::Net;
use sidegrid_sources::asking::{Answer, Reach};
use std::time::Duration;
use url::Url;

/// A line for each font: see tools/fonts.mjs.
const LIST: &str = include_str!("google_fonts.txt");
/// Says where the files of a font are.
const STYLES: &str = "https://fonts.googleapis.com";
/// Has them.
const FILES: &str = "https://fonts.gstatic.com";
const LARGEST_STYLES: usize = 64 * 1024;
/// From here on a font is large, as those with thousands of letters are, and comes in two weights only: in bytes.
const LARGE: usize = 2 * 1024 * 1024;
const TIMEOUT: Duration = Duration::from_secs(90);
/// The weights every font has at least one of, or something near it.
const USUAL: u16 = 400;
const BOLD: u16 = 700;

/// One file of it, packed for the library, and how heavy it is.
pub type Face = (u16, Vec<u8>);

/// How heavy it can be, the nearest to the usual one first. None: there is no such font.
fn weights(family: &str) -> Option<Vec<u16>> {
    let mut lines = LIST.lines().filter(|line| !line.starts_with('#'));
    let line = lines.find(|line| line.split('|').next() == Some(family))?;
    let mut all: Vec<u16> = line
        .split('|')
        .nth(2)?
        .bytes()
        .filter(u8::is_ascii_digit)
        .map(|digit| u16::from(digit - b'0') * 100)
        .collect();
    all.sort_by_key(|weight| weight.abs_diff(USUAL));
    (!all.is_empty()).then_some(all)
}

/// The files that it says there are, by their weights. Only what lies at the one host for them, and is a font as programs have it.
fn files(styles: &str) -> Vec<(u16, String)> {
    let one = |part: &str| {
        let after = |word: &str| part.split_once(word).map(|(_, rest)| rest);
        let weight = after("font-weight:")?
            .split(';')
            .next()?
            .trim()
            .parse()
            .ok()?;
        let file = after("url(")?.split(')').next()?.trim_matches(['"', '\'']);
        let path = file.strip_prefix(FILES)?;
        let is_plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '/' | '.' | '_' | '-');
        let is_font = path.starts_with('/') && (path.ends_with(".ttf") || path.ends_with(".otf"));
        (is_font && !path.contains("..") && path.chars().all(is_plain))
            .then(|| (weight, path.to_string()))
    };
    styles.split("@font-face").skip(1).filter_map(one).collect()
}

async fn get(host: &str, path: &str, accept: &str, largest: usize) -> Result<Vec<u8>, String> {
    let url = Url::parse(&format!("{host}{path}")).map_err(|_| "This is no address.")?;
    let net = Net::outside()?;
    match net
        .get_now(&url, Reach::Public, accept, None, largest)
        .await
    {
        Ok(Answer::New(got)) => Ok(got.body),
        Ok(Answer::Same { .. }) => Err("Google sent nothing.".into()),
        Err(fail) => Err(format!(
            "The font didn't come from Google: {fail}. Nothing was changed."
        )),
    }
}

async fn all(family: &str) -> Result<Vec<Face>, String> {
    let wanted = weights(family).ok_or("There is no such font in the list.")?;
    let mut sorted = wanted.clone();
    sorted.sort_unstable();
    let list: Vec<_> = sorted.iter().map(u16::to_string).collect();
    let path = format!(
        "/css2?family={}:wght@{}",
        family.replace(' ', "+"),
        list.join(";")
    );
    let styles = get(STYLES, &path, "text/css", LARGEST_STYLES).await?;
    let files = files(&String::from_utf8_lossy(&styles));
    let mut found: Vec<Face> = Vec::new();
    let mut is_large = false;
    for weight in &wanted {
        let bold = wanted.iter().min_by_key(|weight| weight.abs_diff(BOLD));
        if is_large && Some(weight) != bold {
            continue;
        }
        let Some((_, path)) = files.iter().find(|(own, _)| own == weight) else {
            continue;
        };
        let bytes = get(FILES, path, "font/ttf, font/otf", LARGEST_FONT).await?;
        is_large |= bytes.len() > LARGE;
        let (own, weight) = (family.to_string(), *weight);
        let packed = tokio::task::spawn_blocking(move || store::pack(&bytes, Some((&own, weight))));
        let packed = packed.await.map_err(|_| "Something went wrong.")?;
        found.push((
            weight,
            packed.map_err(
                |_| "What came from Google is no font that can be read. Nothing was kept.",
            )?,
        ));
    }
    if found.is_empty() {
        return Err("Google has no file for this font any more. Nothing was changed.".into());
    }
    Ok(found)
}

/// Every weight of this font, the usual one first. Nothing is kept yet. Or why there is none.
pub async fn fetch(family: &str) -> Result<Vec<Face>, String> {
    let late = |_| "Google took too long. Nothing was changed.".to_string();
    tokio::time::timeout(TIMEOUT, all(family))
        .await
        .map_err(late)?
}

#[test]
fn only_files_of_the_one_host_are_fetched() {
    let face = |url: &str| {
        format!("@font-face {{ font-weight: 400; src: url({url}) format('truetype'); }}")
    };
    let good = files(&face("https://fonts.gstatic.com/s/a/v1/b_c-d.ttf"));
    assert_eq!(good, [(400, "/s/a/v1/b_c-d.ttf".to_string())]);
    for bad in [
        "https://example.com/a.ttf",
        "http://fonts.gstatic.com/a.ttf",
        "https://fonts.gstatic.com.example.com/a.ttf",
        "https://fonts.gstatic.com@example.com/a.ttf",
        "https://fonts.gstatic.com/../a.ttf",
        "https://fonts.gstatic.com/a.ttf?b.ttf",
        "https://fonts.gstatic.com/a.svg",
    ] {
        assert!(files(&face(bad)).is_empty(), "{bad}");
    }
    assert_eq!(weights("VT323"), Some(vec![400]));
    assert_eq!(weights("VT323:wght@400&family=Roboto"), None);
}
