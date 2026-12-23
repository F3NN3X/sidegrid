//! What Twitch's chat says, a line at a time: `[@tags ][:who ]COMMAND what [:text]`. Nothing here goes out or comes in.
use super::window::{From, Message};

/// What a line means for the list of messages. No `Debug`: there are messages in it.
pub(super) enum Said {
    Message(Message),
    /// Everything somebody said goes, or all there is.
    Clear(Option<String>),
    Take(String),
    /// To be sent back.
    Ping(String),
    Welcome,
    /// Twitch wants a new connection.
    Again,
    /// The token isn't taken.
    Refused,
    Other,
}

struct Line<'a> {
    tags: &'a str,
    who: &'a str,
    command: &'a str,
    /// The text comes last.
    what: Vec<&'a str>,
}

fn split(line: &str) -> Option<Line<'_>> {
    let (mut tags, mut who, mut rest) = ("", "", line);
    if let Some(tagged) = rest.strip_prefix('@') {
        (tags, rest) = tagged.split_once(' ')?;
        rest = rest.trim_start();
    }
    if let Some(after) = rest.strip_prefix(':') {
        (who, rest) = after.split_once(' ')?;
        rest = rest.trim_start();
    }
    let (command, mut rest) = rest.split_once(' ').unwrap_or((rest, ""));
    let mut what = Vec::new();
    while !rest.is_empty() {
        if let Some(text) = rest.strip_prefix(':') {
            what.push(text);
            break;
        }
        let (one, after) = rest.split_once(' ').unwrap_or((rest, ""));
        what.push(one);
        rest = after.trim_start();
    }
    Some(Line {
        tags,
        who,
        command,
        what,
    })
}

/// A tag's text, in which some characters are written another way.
fn unescaped(value: &str) -> String {
    let mut out = String::new();
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        let c = match c {
            '\\' => match chars.next() {
                Some('s' | 'r' | 'n') => ' ',
                Some(':') => ';',
                Some(other) => other,
                None => break,
            },
            c => c,
        };
        out.push(c);
    }
    out
}

impl Line<'_> {
    fn tag(&self, name: &str) -> String {
        let mut all = self.tags.split(';').filter_map(|tag| tag.split_once('='));
        let found = all.find(|(n, _)| *n == name);
        found.map_or_else(String::new, |(_, value)| unescaped(value))
    }

    fn message(&self, now: i64) -> Option<Message> {
        let text = self.what.get(1)?;
        // What somebody does (`/me`) comes wrapped, and is shown as text.
        let done = text.strip_prefix("\u{1}ACTION ");
        let text = done.map_or(*text, |t| t.trim_end_matches('\u{1}'));
        let by = self.who.split('!').next().unwrap_or_default();
        let name = self.tag("display-name");
        Some(Message {
            from: From::Twitch,
            id: self.tag("id"),
            by: by.to_ascii_lowercase(),
            name: if name.is_empty() { by.into() } else { name },
            text: text.into(),
            tint: Some(self.tag("color")),
            badge: badge(&self.tag("badges")),
            at: self.tag("tmi-sent-ts").parse().unwrap_or(now),
        })
    }
}

/// The highest of what Twitch's `badges` tag lists, such as `moderator/1,subscriber/12`.
fn badge(list: &str) -> Option<&'static str> {
    let has = |name: &str| list.split(',').any(|b| b.split('/').next() == Some(name));
    [
        ("broadcaster", "broadcaster"),
        ("moderator", "mod"),
        ("vip", "vip"),
        ("subscriber", "sub"),
        ("founder", "sub"),
    ]
    .into_iter()
    .find_map(|(theirs, ours)| has(theirs).then_some(ours))
}

/// `now` is for a message that doesn't say when it was sent.
pub(super) fn read(line: &str, now: i64) -> Said {
    let Some(line) = split(line) else {
        return Said::Other;
    };
    match line.command {
        "PRIVMSG" => line.message(now).map_or(Said::Other, Said::Message),
        "PING" => Said::Ping(line.what.last().copied().unwrap_or_default().to_string()),
        "RECONNECT" => Said::Again,
        "001" => Said::Welcome,
        "CLEARCHAT" => Said::Clear(line.what.get(1).map(|by| by.to_ascii_lowercase())),
        "CLEARMSG" => Said::Take(line.tag("target-msg-id")),
        // One that is for nobody yet: the sign-in itself went wrong.
        "NOTICE" if line.what.first() == Some(&"*") => {
            let text = line.what.last().copied().unwrap_or_default();
            let text = text.to_ascii_lowercase();
            if text.contains("authentication") || text.contains("improperly formatted auth") {
                Said::Refused
            } else {
                Said::Other
            }
        }
        _ => Said::Other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WHO: &str = ":someone!someone@someone.tmi.twitch.tv";

    fn message(line: &str) -> (String, String, String, i64) {
        match read(line, 5) {
            Said::Message(m) => (m.id, m.name, m.text, m.at),
            _ => panic!("a message"),
        }
    }

    #[test]
    fn a_line_is_read_as_what_it_is() {
        let tags = "@color=#FF4500;display-name=Some\\sOne;id=abc-1;tmi-sent-ts=1700000000123";
        let is = |id: &str, name: &str, text: &str, at| {
            (id.to_string(), name.to_string(), text.to_string(), at)
        };
        assert_eq!(
            message(&format!("{tags} {WHO} PRIVMSG #chan :Kappa: hi")),
            is("abc-1", "Some One", "Kappa: hi", 1_700_000_000_123)
        );
        assert_eq!(
            message(":Nick!n@n PRIVMSG #c :\u{1}ACTION waves\u{1}"),
            is("", "Nick", "waves", 5)
        );
        assert_eq!(badge("subscriber/12,moderator/1"), Some("mod"));
        assert_eq!(badge("premium/1"), None);
        let said = |what: &str| read(&format!(":tmi.twitch.tv {what}"), 0);
        assert!(matches!(said("CLEARCHAT #c :Bad"), Said::Clear(Some(by)) if by == "bad"));
        assert!(matches!(said("CLEARCHAT #c"), Said::Clear(None)));
        assert!(matches!(said("NOTICE #c :Slow mode"), Said::Other));
        let taken = read("@target-msg-id=m-9 :tmi.twitch.tv CLEARMSG #c :x", 0);
        assert!(matches!(taken, Said::Take(id) if id == "m-9"));
        assert!(matches!(read("PING :tmi.twitch.tv", 0), Said::Ping(of) if of == "tmi.twitch.tv"));
        assert!(matches!(read("", 0), Said::Other));
        let refused = "Login authentication failed";
        assert!(matches!(
            said(&format!("NOTICE * :{refused}")),
            Said::Refused
        ));
        // The same words from somebody in the chat are only words.
        assert_eq!(message(&format!("{WHO} PRIVMSG #c :{refused}")).2, refused);
    }
}
