//! The newest messages of every chat, in the order of time. They are only in memory. A message is taken once: a service that is asked
//! again after a break gives the last ones a second time, also those that were taken away or pushed out since.
use crate::words::{MESSAGE, NAME, clean};
use serde_json::{Value, json};
use std::collections::VecDeque;

pub(super) const MOST: usize = 100;
/// So many names of messages are remembered.
const SEEN: usize = 2000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum From {
    Twitch,
    YouTube,
}

/// No `Debug`: who said what is nobody else's business.
#[derive(Clone)]
pub(super) struct Message {
    pub from: From,
    pub id: String,
    /// Who it is by, as the service knows them. It is not shown.
    pub by: String,
    pub name: String,
    pub text: String,
    pub tint: Option<String>,
    /// What they are in this chat: `broadcaster`, `mod`, `vip`, `sub` or nothing.
    pub badge: Option<&'static str>,
    /// Milliseconds since 1970.
    pub at: i64,
}

#[derive(Default)]
pub(super) struct Window {
    all: Vec<Message>,
    seen: VecDeque<(From, String)>,
    /// What the signed-in user is called in each, in small letters.
    me: [Option<String>; 2],
}

/// A colour as `#rrggbb`, or none.
fn color(tint: &str) -> Option<String> {
    let digits = tint.strip_prefix('#')?;
    let is_one = digits.len() == 6 && digits.bytes().all(|b| b.is_ascii_hexdigit());
    is_one.then(|| tint.to_ascii_lowercase())
}

impl Window {
    fn is_new(&mut self, from: From, id: &str) -> bool {
        if self.seen.iter().any(|(f, i)| *f == from && i == id) {
            return false;
        }
        if self.seen.len() == SEEN {
            self.seen.pop_front();
        }
        self.seen.push_back((from, id.to_string()));
        true
    }

    pub fn add(&mut self, mut message: Message) {
        message.name = clean(&message.name, NAME).unwrap_or_default();
        message.text = clean(&message.text, MESSAGE).unwrap_or_default();
        message.tint = message.tint.as_deref().and_then(color);
        if message.id.is_empty() || message.text.is_empty() {
            return;
        }
        if !self.is_new(message.from, &message.id) {
            return;
        }
        let place = self.all.partition_point(|m| m.at <= message.at);
        self.all.insert(place, message);
        if self.all.len() > MOST {
            self.all.remove(0);
        }
    }

    /// Who is signed in, so that a message that names them says so.
    pub fn me(&mut self, from: From, name: Option<&str>) {
        let name = name.map(|n| n.trim_start_matches('@').to_lowercase());
        self.me[from as usize] = name.filter(|n| !n.is_empty()).map(|n| format!("@{n}"));
    }

    /// One that a moderator took away, also when it only comes later.
    pub fn take(&mut self, from: From, id: &str) {
        self.is_new(from, id);
        self.all.retain(|m| m.from != from || m.id != id);
    }

    /// All that somebody said.
    pub fn take_by(&mut self, from: From, by: &str) {
        self.all.retain(|m| m.from != from || m.by != by);
    }

    pub fn clear(&mut self, from: From) {
        self.all.retain(|m| m.from != from);
    }

    /// What was said before a stream began.
    pub fn clear_before(&mut self, from: From, at: i64) {
        self.all.retain(|m| m.from != from || m.at >= at);
    }

    pub fn rows(&self) -> Value {
        let row = |m: &Message| {
            let from = match m.from {
                From::Twitch => "twitch",
                From::YouTube => "youtube",
            };
            let id = format!("{from}:{}", m.id);
            let mention = self.me[m.from as usize]
                .as_ref()
                .is_some_and(|me| m.text.to_lowercase().contains(me));
            json!({
                "id": id, "service": from, "name": m.name, "text": m.text, "tint": m.tint,
                "badge": m.badge, "mention": mention, "at": m.at,
            })
        };
        self.all.iter().map(row).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn message(id: i64) -> Message {
        Message {
            from: From::Twitch,
            id: id.to_string(),
            by: "a".into(),
            name: "A\u{202e}b\n".into(),
            text: format!("<b>{id}</b>\u{1}"),
            tint: Some("#FF4500".into()),
            badge: None,
            at: id,
        }
    }

    /// How many there are, and the ids of some of them.
    fn ids(window: &Window, places: [usize; 2]) -> (usize, [String; 2]) {
        let rows = window.rows();
        let id = |i: usize| rows[i]["id"].as_str().unwrap_or_default().to_string();
        (rows.as_array().map_or(0, Vec::len), places.map(id))
    }

    #[test]
    fn a_message_comes_once_also_after_it_went() {
        let mut window = Window::default();
        (0..150).for_each(|n| window.add(message(n)));
        let is = |a: &str, b: &str| (MOST, [a.to_string(), b.to_string()]);
        assert_eq!(ids(&window, [0, 99]), is("twitch:50", "twitch:149"));
        let first = &window.rows()[0];
        assert_eq!(first["name"], "Ab");
        assert_eq!(first["text"], "<b>50</b>");
        assert_eq!(first["tint"], "#ff4500");
        // All of them again, after one was taken away and one that isn't there yet.
        window.take(From::Twitch, "149");
        window.take(From::Twitch, "150");
        (0..152).for_each(|n| window.add(message(n)));
        assert_eq!(ids(&window, [98, 99]), is("twitch:148", "twitch:151"));
        window.clear_before(From::YouTube, 151);
        window.clear_before(From::Twitch, 148);
        assert_eq!(ids(&window, [0, 1]).0, 2, "a stream began");
        window.take_by(From::Twitch, "a");
        assert_eq!(window.rows(), json!([]));
        window.me(From::Twitch, Some("Me"));
        window.add(Message {
            text: "hi @ME".into(),
            ..message(200)
        });
        assert_eq!(window.rows()[0]["mention"], true);
    }
}
