//! What goes to everybody, as a screen on Themely does: some of it only the user can say yes to, and every text of theirs is told, because
//! nobody else can know that "Emma's room" is private.
use super::shape::Shape;
use super::text::{Kind, is_between, is_four_numbers, kind_of_word};
use super::{Cleaner, Parts};
use crate::package::embedded_catalog;
use crate::path::percent_decode;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::net::Ipv4Addr;

/// What is asked about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Open {
    /// A web page, or a picture from the internet.
    Web,
    /// What a touch does with the PC, or with something that is connected to it.
    Touch,
}

/// Asks whether it goes, by what it is and what the user calls it, and where it is.
type Ask<'a> = &'a mut dyn FnMut(Open, (&str, &str), &str) -> bool;

pub struct Asks<'a> {
    pub ask: Ask<'a>,
    /// Every text that somebody typed and that stays, and where it is.
    pub texts: BTreeMap<String, BTreeSet<String>>,
}

/// The sources whose commands stay on the display: they turn its pages and run its timer.
const OF_THE_DISPLAY: [&str; 2] = ["screen", "timer"];
/// The ends of names that are in no network but one's own, or lead into it.
const AT_HOME: [&str; 15] = [
    "arpa",
    "box",
    "corp",
    "duckdns",
    "gateway",
    "home",
    "internal",
    "intra",
    "intranet",
    "lan",
    "local",
    "localdomain",
    "localhost",
    "private",
    "router",
];
/// Which page or screen a touch opens. It is a name, unless it is more than that.
const PLACES: [&str; 2] = ["page", "screen"];
/// Those of a theme's files that go by another name, or are asked about one by one.
const OF_A_THEME: [&str; 2] = ["font", "image"];

/// What a touch does beyond the display, with all that it is told: what it is known by, and as the user reads it.
pub fn acts(map: &Map<String, Value>) -> Option<(String, String)> {
    let command = map.get("do")?.as_str()?;
    let first = command.split('.').next().unwrap_or_default();
    if OF_THE_DISPLAY.contains(&first) {
        return None;
    }
    let found = embedded_catalog().command_of(command);
    let title = found.and_then(|(_, _, def)| def["title"].as_str());
    let title = title.unwrap_or(command);
    let Some(with) = map.get("with").filter(|with| **with != json!({})) else {
        return Some((command.into(), title.into()));
    };
    let told = |value: &Value| {
        value
            .as_str()
            .map_or(value.to_string(), |text| format!("“{text}”"))
    };
    let all = with.as_object().into_iter().flatten();
    let all: Vec<_> = all
        .map(|(key, value)| format!("{key} {}", told(value)))
        .collect();
    Some((
        format!("{command} {with}"),
        format!("{title}: {}", all.join(", ")),
    ))
}

/// The text without `%2e` and the like, however often it was written so.
fn decoded(text: &str) -> String {
    let mut text = text.to_string();
    while text.contains('%') {
        let next = percent_decode(&text);
        if next == text {
            break;
        }
        text = next;
    }
    text
}

/// Whether this is a place in a network that not everybody is in. An address can be sent on to one.
fn is_at_home(word: &str) -> bool {
    let word = word
        .trim_matches(|c: char| !c.is_alphanumeric())
        .to_lowercase();
    if let Some(ip) = word
        .rsplit('-')
        .next()
        .and_then(|own| own.parse::<Ipv4Addr>().ok())
    {
        let [a, b, ..] = ip.octets();
        let is_shared = a == 100 && (64..128).contains(&b);
        return ip.is_private() || ip.is_loopback() || ip.is_link_local() || is_shared || a == 0;
    }
    let mut parts = word.split('.');
    let last = parts.next_back().unwrap_or_default();
    match word.contains('.') {
        true => AT_HOME.contains(&last) || parts.any(|part| part == "duckdns"),
        false => word == "localhost",
    }
}

/// Whether this is the address of a page that anybody can open, with nothing in it that is only the user's. It is decoded.
fn is_public(text: &str) -> bool {
    let rest = text
        .strip_prefix("https://")
        .or_else(|| text.strip_prefix("http://"));
    let Some(rest) = rest.filter(|rest| !rest.contains(['@', '{', '}', '\\'])) else {
        return false;
    };
    let (host, more) = match rest.find(['/', '?', '#']) {
        Some(at) => rest.split_at(at),
        None => (rest, ""),
    };
    let host = host.to_lowercase();
    let is_name = host.contains('.')
        && host
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '.' | '-'))
        && !is_four_numbers(&host)
        && host
            .split('.')
            .all(|part| !part.is_empty() && !AT_HOME.contains(&part));
    // What is behind the name can be a key, or another address.
    let is_end = |c: char| is_between(c) || matches!(c, '/' | '?' | '#' | '+');
    let is_ours = |word: &str| {
        kind_of_word(word) == Some(Kind::Key)
            // With a port, or of the sixth version.
            || word.split(':').any(is_at_home)
            || word.contains("::")
            || word.split(':').count() > 4
            || word.rsplit_once(':').is_some_and(|(name, port)| {
                name.contains(char::is_alphabetic) && !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit())
            })
    };
    is_name && !more.contains("//") && !more.split(is_end).any(is_ours)
}

/// Whether anybody would read this, and somebody wrote it: not only values, and not the name of one. What nobody can say is read.
fn is_read(shape: &Shape, key: &str, text: &str, parts: &Parts, is_told: bool) -> bool {
    let mut deep = 0usize;
    let has_word = text.chars().any(|c| {
        match c {
            '{' => deep += 1,
            '}' => deep = deep.saturating_sub(1),
            // How a time is written can have words in it.
            '\'' | '"' | ' ' if deep > 0 => return true,
            _ => return deep == 0 && c.is_alphanumeric(),
        }
        false
    });
    if is_told {
        return has_word;
    }
    let is_place = PLACES.contains(&key) && crate::names::is_id(text);
    has_word
        && !is_place
        && !OF_A_THEME.contains(&key)
        && !parts.is_whole_name(text)
        && shape.is_written(parts.is_name(text))
}

/// Whether this is a time zone, such as `Europe/Oslo`: it says where somebody lives.
pub fn is_zone(text: &str) -> bool {
    let is_part = |part: &str| part.starts_with(|c: char| c.is_ascii_uppercase());
    text.contains('/') && !text.contains(' ') && text.split('/').all(is_part)
}

impl Cleaner<'_> {
    fn here(&self) -> String {
        self.place.join(" › ")
    }

    /// Whether the user said yes to it. Where nobody asks, everything goes.
    pub(super) fn is_open(&mut self, what: Open, name: &str, title: &str) -> bool {
        let here = self.here();
        let asks = self.asks.as_mut();
        asks.is_none_or(|asks| (asks.ask)(what, (name, title), &here))
    }

    /// Whether it is a web address that can be asked about. Any other never goes.
    pub(super) fn is_page(&self, text: &str) -> bool {
        let whole = decoded(text);
        let says_who = |text: &str| self.own.is_in_code(text, self.parts);
        !text.contains(' ') && is_public(&whole) && !says_who(text) && !says_who(&whole)
    }

    pub(super) fn reads(&mut self, shape: &Shape, key: &str, text: &str) {
        let here = self.here();
        let is_read = is_read(shape, key, text, self.parts, self.is_told);
        if let Some(asks) = self.asks.as_mut().filter(|_| is_read) {
            asks.texts.entry(text.to_string()).or_default().insert(here);
        }
    }
}

#[test]
fn only_a_page_that_anybody_can_open_is_asked_about() {
    for yes in [
        "https://www.example.com",
        "https://example.com/clock?size=2#top",
        "http://radar.example.org/map.png",
        "https://example.com/home/local.html?at=59.91,10.75&time=10:30",
        "https://example.com/a%20b?v=1.2.3.4&by=example.org",
    ] {
        assert!(is_public(&decoded(yes)), "{yes}");
    }
    for no in [
        "http://192.168.1.20/x",
        "http://nas/x",
        "http://tower.lan/x",
        "https://a.duckdns.org",
        "https://example.com:8443/x",
        "https://me:secret@example.com",
        "https://example.com/{set.town}",
        "https://example.com/?to=http://nas.lan",
        "https://example.com/x?token=3f9a1c0b7e5d4a2f8c6b1d0e9f7a5c3b",
        "https://example.com/?host=192.168.1.20",
        "https://example.com/?host=nas-10.0.0.4:81",
        "https://example.com/?to=http%3A%2F%2Fnas.lan",
        "https://example.com/?to=http%253A%252F%252Fnas.lan%252Fx",
        "https://example.com/192%2e168%2e1%2e20",
        "https://example.com/?to=nas:8080",
        "https://example.com/?to=tower.local#x",
        "https://example.com/?to=localhost",
        "https://example.com/?to=[fd12::5]",
        "https://example.com/?to=me%40home.example",
        "https://nas%2elan/x",
        "ftp://example.com",
        "example.com",
    ] {
        assert!(!is_public(&decoded(no)), "{no}");
    }
}
