//! What looks like the user's own in what goes to Themely as it is: in the texts they typed for it, and in the files of a folder. It is said
//! where, and nothing is taken out.
use super::super::Not;
use super::own;
use crate::store::{Kind, Store};
use serde_json::{Value, json};
use sidegrid_formats::Known;
use sidegrid_formats::private::{Cleaner, Left, Own, Parts};
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::path::Path;

/// So many lines of a file are named for one thing that is found in it.
const MOST_LINES: usize = 5;
/// So many things that are found are told.
const MOST: usize = 50;

pub struct Search {
    own: Own,
    parts: Parts,
}

/// Everything there is, to tell the names of values from those that somebody made up.
fn all(store: &Store) -> Vec<Known> {
    store.within(|root| {
        let mine = Known::read(&root.join("mine"), "mine");
        std::iter::once(mine)
            .chain(Known::installed(root))
            .collect()
    })
}

fn with_ours(all: &[Known]) -> Vec<&Known> {
    std::iter::once(Known::builtin()).chain(all).collect()
}

fn what(left: Left) -> &'static str {
    match left {
        Left::Address => "An address",
        Left::Key => "What looks like a key or a password",
        Left::Path => "The place of a file or a folder",
        Left::Word => {
            "An account, a place, this PC, or your name of a connection, a display or a value"
        }
        _ => "The name of something on this PC",
    }
}

fn line(left: Left, place: &str) -> Value {
    json!({ "say": what(left), "more": place })
}

/// What a package can have that is no text.
const MEDIA: [&str; 7] = [".png", ".jpg", ".jpeg", ".webp", ".mp4", ".webm", ".woff2"];
/// The files that are called the same in every package.
const FIXED: [&str; 11] = [
    "sidegrid.json",
    "README.md",
    "LICENSE",
    "icon.svg",
    "preview.png",
    "plugin.json",
    "plugin.js",
    "widget.json",
    "view.js",
    "theme.json",
    "screen.json",
];

/// What of the place of a file somebody chose, without what kind of file it is: `.md` is the end of web addresses too.
fn chosen_name(file: &str) -> Option<&str> {
    let (folder, last) = match file.rsplit_once('/') {
        Some((folder, last)) => (Some(folder), last),
        None => (None, file),
    };
    if FIXED.contains(&last) {
        return folder;
    }
    Some(file.rsplit_once('.').map_or(file, |(name, _)| name))
}

/// Whatever an editor saved it as: UTF-8, UTF-16 with a mark or without, or else one byte for each letter, which is never wrong and shows
/// every address and key as it is.
fn as_text(bytes: &[u8]) -> Cow<'_, str> {
    let wide = |bytes: &[u8], read: fn([u8; 2]) -> u16| {
        let all: Vec<u16> = bytes.as_chunks().0.iter().map(|two| read(*two)).collect();
        Cow::Owned(String::from_utf16_lossy(&all))
    };
    match bytes {
        [0xff, 0xfe, rest @ ..] => return wide(rest, u16::from_le_bytes),
        [0xfe, 0xff, rest @ ..] => return wide(rest, u16::from_be_bytes),
        _ => {}
    }
    // Of most letters in UTF-16 one of the two bytes is zero, and it is always the same one. In no other text is there any.
    let zeros = |from: usize| {
        let all = bytes.iter().skip(from).step_by(2);
        all.filter(|byte| **byte == 0).count()
    };
    let (even, odd) = (zeros(0), zeros(1));
    if odd > bytes.len() / 8 && odd > even {
        return wide(bytes, u16::from_le_bytes);
    }
    if even > bytes.len() / 8 {
        return wide(bytes, u16::from_be_bytes);
    }
    match std::str::from_utf8(bytes) {
        Ok(text) => Cow::Borrowed(text),
        Err(_) => Cow::Owned(bytes.iter().map(|byte| char::from(*byte)).collect()),
    }
}

#[test]
fn a_file_is_read_whatever_it_was_saved_as() {
    let text = "Größe\nMade at nas.home.lan";
    let le: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let be: Vec<u8> = text.encode_utf16().flat_map(u16::to_be_bytes).collect();
    let latin: Vec<u8> = text.chars().map(|c| c as u8).collect();
    let marked = |mark: &[u8], rest: &[u8]| [mark, rest].concat();
    for bytes in [
        text.as_bytes().to_vec(),
        marked(&[0xff, 0xfe], &le),
        marked(&[0xfe, 0xff], &be),
        le,
        be,
        latin,
    ] {
        assert_eq!(as_text(&bytes), text);
    }
}

#[test]
fn only_what_somebody_chose_of_a_name_is_looked_at() {
    for (file, name) in [
        ("README.md", None),
        (
            "widgets/nas.home.lan/widget.json",
            Some("widgets/nas.home.lan"),
        ),
        (
            "widgets/a/files/tower.lan.png",
            Some("widgets/a/files/tower.lan"),
        ),
        ("LICENSE-font.txt", Some("LICENSE-font")),
    ] {
        assert_eq!(chosen_name(file), name);
    }
}

impl Search {
    pub fn open(store: &Store, pc: &str) -> Result<Self, Not> {
        let all = all(store);
        let known = with_ours(&all);
        Ok(Self {
            own: own::words(store, pc, &known, true)?,
            parts: Parts::of(&known),
        })
    }

    fn find(&self, text: &str) -> Option<Left> {
        let found = self.own.find(text, false, &self.parts);
        let is_in_code = || self.own.is_in_code(text, &self.parts);
        found.or_else(|| is_in_code().then_some(Left::Word))
    }

    /// Each of these texts that has something in it, by what the user calls it. Each as `WireMay`.
    pub fn texts(&self, texts: &[(&str, &str)]) -> Vec<Value> {
        let one = |(place, text): &(&str, &str)| Some(line(self.find(text)?, place));
        texts.iter().filter_map(one).collect()
    }

    /// The same for the files of this folder, with the lines it is in. Pictures, videos and fonts aren't looked into.
    pub fn files(&self, folder: &Path, files: &[String]) -> Result<Vec<Value>, Not> {
        let mut found = Vec::new();
        for file in files {
            let name = chosen_name(file).and_then(|name| self.find(name));
            found.extend(name.map(|left| line(left, file)));
            if MEDIA
                .iter()
                .any(|end| file.to_ascii_lowercase().ends_with(end))
            {
                continue;
            }
            let bytes = std::fs::read(folder.join(file)).map_err(|e| {
                Not::Say(format!(
                    "{file} can't be read, so nobody can say what is in it: {e}"
                ))
            })?;
            let text = as_text(&bytes);
            let mut lines: BTreeMap<Left, Vec<usize>> = BTreeMap::new();
            for (at, text) in text.lines().enumerate() {
                if let Some(left) = self.find(text) {
                    lines.entry(left).or_default().push(at + 1);
                }
            }
            for (left, lines) in lines {
                let named: Vec<String> = lines
                    .iter()
                    .take(MOST_LINES)
                    .map(usize::to_string)
                    .collect();
                let more = match lines.len() - named.len() {
                    0 => String::new(),
                    more => format!(" and {more} more"),
                };
                let what = if lines.len() == 1 { "line" } else { "lines" };
                let place = format!("{file}, {what} {}{more}", named.join(", "));
                found.push(line(left, &place));
            }
        }
        let more = found.len().saturating_sub(MOST);
        found.truncate(MOST);
        if more > 0 {
            found.push(json!({ "say": format!("{more} more of these") }));
        }
        Ok(found)
    }
}

/// A widget, a theme or a screen of the user's own as it would be given away: without what is only theirs.
pub fn cleaned(store: &Store, pc: &str, kind: Kind, doc: &Value) -> Result<Value, Not> {
    let all = all(store);
    let known = with_ours(&all);
    let (own, parts) = (own::words(store, pc, &known, true)?, Parts::of(&known));
    let mut doc = doc.clone();
    let title = match kind {
        Kind::Themes => "Theme",
        Kind::Screens => "Screen",
        _ => "Widget",
    };
    Cleaner::new(&own, &known, &parts).clean(title, &mut doc);
    Ok(doc)
}
