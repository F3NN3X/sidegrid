//! What goes to everybody, as a screen on Themely does: some of it only the user can say yes to, and every text of theirs is told, because
//! nobody else can know that "Emma's room" is private.
use super::shape::Shape;
use super::text::{Kind, is_between, is_four_numbers, kind_of_word};
use super::{Cleaner, Own, Parts};
use crate::package::embedded_catalog;
use std::collections::{BTreeMap, BTreeSet};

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
/// What stands at these isn't a text that is read, but a name of something.
const NO_TEXT: [&str; 9] = [
    "do", "icon", "page", "screen", "source", "theme", "use", "value", "widget",
];

/// The command, when it does something beyond the display, and what it is called.
pub fn acts(command: &str) -> Option<(&str, &str)> {
    let first = command.split('.').next().unwrap_or_default();
    if OF_THE_DISPLAY.contains(&first) {
        return None;
    }
    let found = embedded_catalog().command_of(command);
    let title = found.and_then(|(_, _, def)| def["title"].as_str());
    Some((command, title.unwrap_or(command)))
}

/// Whether this is the address of a page that anybody can open, with nothing in it that is only the user's.
fn is_public(text: &str) -> bool {
    let rest = text
        .strip_prefix("https://")
        .or_else(|| text.strip_prefix("http://"));
    let Some(rest) = rest.filter(|rest| !rest.contains(['@', '{', '}', '\\', ' '])) else {
        return false;
    };
    let (host, more) = match rest.find(['/', '?', '#']) {
        Some(at) => rest.split_at(at),
        None => (rest, ""),
    };
    let host = host.to_lowercase();
    let mut parts = host.split('.');
    let is_name = host.contains('.')
        && !host.contains(':')
        && !is_four_numbers(&host)
        && parts.clone().all(|part| !part.is_empty())
        && !parts.any(|part| AT_HOME.contains(&part));
    // What is behind the name can be a key, or another address.
    let mut words = more.split(|c: char| is_between(c) || matches!(c, '/' | '?' | '#'));
    is_name && !more.contains("://") && !words.any(|word| kind_of_word(word) == Some(Kind::Key))
}

/// Whether anybody would read this, and somebody wrote it: not only a value, a number, a colour or the name of a part.
fn is_read(shape: &Shape, key: &str, text: &str) -> bool {
    let mut deep = 0usize;
    let has_word = text.chars().any(|c| {
        match c {
            '{' => deep += 1,
            '}' => deep = deep.saturating_sub(1),
            _ => return deep == 0 && c.is_alphabetic(),
        }
        false
    });
    let is_name = ["ValueName", "Id", "PartName", "AnyIcon", "Color"]
        .iter()
        .any(|name| shape.is(name));
    let is_of_a_part = text.split_once('/').is_some_and(|(package, id)| {
        let is_id = |id: &str| crate::names::is_id(id);
        is_id(id) && (is_id(package) || crate::names::is_package(package))
    });
    has_word && !is_name && !NO_TEXT.contains(&key) && !is_of_a_part && !text.starts_with('#')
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
        is_public(text) && !says_who(self.own, text, self.parts)
    }

    pub(super) fn reads(&mut self, shape: &Shape, key: &str, text: &str) {
        let here = self.here();
        if let Some(asks) = self.asks.as_mut().filter(|_| is_read(shape, key, text)) {
            asks.texts.entry(text.to_string()).or_default().insert(here);
        }
    }
}

fn says_who(own: &Own, text: &str, parts: &Parts) -> bool {
    own.is_in_code(text, parts)
}

#[test]
fn only_a_page_that_anybody_can_open_is_asked_about() {
    for yes in [
        "https://www.example.com",
        "https://example.com/clock?size=2#top",
        "http://radar.example.org/map.png",
    ] {
        assert!(is_public(yes), "{yes}");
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
        "ftp://example.com",
        "example.com",
    ] {
        assert!(!is_public(no), "{no}");
    }
}
