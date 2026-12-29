//! Reads RSS and Atom, piece by piece. Whoever wrote a feed is a stranger: it has no say in how much is read or for how long, nothing
//! outside it is fetched for it, and what comes out is plain text of a known length. Its links and pictures are left where they are.
//!
//! The reader keeps no table of names, and looks up nothing in what it has read: such a table can be made to take days by a small file.
use jiff::Timestamp;
use jiff::civil::DateTime;
use jiff::fmt::rfc2822::DateTimeParser;
use jiff::tz::TimeZone;
use quick_xml::events::{BytesStart, Event};
use quick_xml::{Reader, XmlVersion};
use std::borrow::Cow;
use std::collections::HashSet;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::time::Instant;

/// So deep its parts can lie in each other. A feed has five levels, and what it quotes some more.
const DEEP: usize = 100;
/// So much of one text is kept until its tags are out of it, in bytes.
const TAKEN: usize = 1024 * 1024;
const TITLE: usize = 200;
const TEXT: usize = 400;
const NAME: usize = 60;
/// In ms. So far ahead is a wrong clock or a zone that nobody knows, and means now. More is no time at all.
const DAY: i64 = 24 * 60 * 60 * 1000;

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Entry {
    /// Of what the feed says it is, but not that itself: it is an address most of the time.
    pub id: String,
    /// Of where it leads, in the same way: another feed can have the same article.
    pub link: Option<u64>,
    pub title: String,
    pub text: Option<String>,
    /// In ms since 1970.
    pub at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Feed {
    pub name: Option<String>,
    pub entries: Vec<Entry>,
}

pub(super) const NO_FEED: &str =
    "This isn't a news feed. Use the address of an RSS or Atom feed, not of the website.";
const NO_LETTERS: &str = "This feed uses a character set that Sidegrid can't read.";
const TOO_MUCH: &str = "This feed is built in a way that Sidegrid doesn't read.";
pub(super) const TOO_LONG: &str = "This feed takes too long to read.";
const BROKEN: &str = "This feed has a mistake in it, or its end is missing. Try again later. If it stays, only the site can mend it.";

/// Bytes from 0x80 to 0x9f as Windows writes them. Those that stand for nothing are left out.
const WINDOWS: &str = "€\u{0}‚ƒ„…†‡ˆ‰Š‹Œ\u{0}Ž\u{0}\u{0}‘’“”•–—˜™š›œ\u{0}žŸ";
/// What ISO-8859-15 has instead of what ISO-8859-1 has there.
const FIFTEEN: [(u8, char); 8] = [
    (0xa4, '€'),
    (0xa6, 'Š'),
    (0xa8, 'š'),
    (0xb4, 'Ž'),
    (0xb8, 'ž'),
    (0xbc, 'Œ'),
    (0xbd, 'œ'),
    (0xbe, 'Ÿ'),
];

/// The text of the file. Nearly all are UTF-8, and most others are of Western Europe.
fn letters(body: &[u8]) -> Result<Cow<'_, str>, &'static str> {
    if let Ok(text) = std::str::from_utf8(body) {
        return Ok(text.trim_start_matches('\u{feff}').into());
    }
    if body.starts_with(&[0xfe, 0xff]) || body.starts_with(&[0xff, 0xfe]) {
        return Err(NO_LETTERS);
    }
    let head = String::from_utf8_lossy(&body[..body.len().min(200)]).to_ascii_lowercase();
    let head: String = head.chars().filter(|c| !c.is_whitespace()).collect();
    let named = head.split_once("encoding=").and_then(|(_, rest)| {
        let quote = rest.chars().next().filter(|c| "\"'".contains(*c))?;
        rest[1..].split_once(quote).map(|(name, _)| name)
    });
    // One bad byte among good ones is a mistake in one place. Without any good one it was never UTF-8, whatever is said.
    let mut parts = body.utf8_chunks();
    let has_good = parts.any(|part| !part.valid().is_ascii());
    match named {
        None | Some("utf-8") if has_good => return Ok(String::from_utf8_lossy(body)),
        // Nobody says what it is, and no word of Western Europe has four such letters in a row.
        None if body
            .windows(4)
            .any(|four| four.iter().all(|byte| *byte >= 0xc0)) =>
        {
            return Err(NO_LETTERS);
        }
        None | Some("utf-8" | "us-ascii" | "iso-8859-1" | "iso-8859-15" | "windows-1252") => {}
        Some(_) => return Err(NO_LETTERS),
    }
    let windows: Vec<char> = WINDOWS.chars().collect();
    let is_fifteen = named == Some("iso-8859-15");
    let one = |byte: &u8| match byte {
        0x80..=0x9f => windows[usize::from(byte - 0x80)],
        _ => {
            let own = FIFTEEN.iter().find(|(at, _)| is_fifteen && at == byte);
            own.map_or(char::from(*byte), |(_, own)| *own)
        }
    };
    Ok(body.iter().map(one).filter(|c| *c != '\0').collect())
}

#[derive(Clone, Copy, PartialEq)]
enum Form {
    Rss,
    Atom,
    /// The old one, whose entries lie beside what they are of.
    Rdf,
}

/// What is read of an entry, the best first where several say the same. Names are taken as nearly all feeds write them.
const TITLES: [&str; 2] = ["title", "dc:title"];
const TEXTS: [&str; 4] = ["description", "summary", "content", "content:encoded"];
const TIMES: [&str; 5] = ["pubDate", "published", "updated", "dc:date", "date"];
const NAMED: [&str; 3] = ["guid", "id", "link"];

/// Tags inside a word or a sentence. All others part what stands before them from what comes after.
const INLINE: [&str; 14] = [
    "a", "abbr", "b", "code", "em", "i", "mark", "q", "s", "small", "span", "strong", "sub", "sup",
];

fn is_inline(name: &str) -> bool {
    INLINE.contains(&name.rsplit(':').next().unwrap_or(name))
}

/// The texts of an entry by their names.
type Texts = Vec<(&'static str, String)>;

/// What was open when something is read.
#[derive(Default)]
struct State {
    form: Option<Form>,
    /// What stands before every name, when the feed gives its own ones a prefix.
    front: String,
    deep: usize,
    is_in_channel: bool,
    has_channel: bool,
    name: Option<String>,
    /// The entry that is read, and how deep it lies.
    entry: Option<(usize, Texts)>,
    /// The text that is read, and how deep its part lies.
    text: Option<(usize, &'static str, String)>,
    entries: Vec<Entry>,
    seen: HashSet<String>,
}

impl State {
    fn opens(&mut self, part: &BytesStart, deep: usize) -> Result<(), &'static str> {
        if deep > DEEP {
            return Err(TOO_MUCH);
        }
        let whole = part.name();
        let whole = whole.as_ref();
        if deep == 1 {
            let (front, name) = whole.rsplit_once(':').unwrap_or(("", whole));
            self.form = Some(match name {
                "rss" => Form::Rss,
                "feed" => Form::Atom,
                // Its own prefix is only that of the frame.
                "RDF" => Form::Rdf,
                _ => return Err(NO_FEED),
            });
            if self.form == Some(Form::Atom) && !front.is_empty() {
                self.front = format!("{front}:");
            }
            return Ok(());
        }
        if let Some((_, _, text)) = &mut self.text {
            // Two paragraphs are two words.
            if !is_inline(whole) {
                text.push(' ');
            }
            return Ok(());
        }
        // The old one can have a prefix for all but the frame.
        if self.form == Some(Form::Rdf)
            && deep == 2
            && self.front.is_empty()
            && let Some((front, "channel" | "item")) = whole.rsplit_once(':')
        {
            self.front = format!("{front}:");
        }
        let name = whole.strip_prefix(self.front.as_str()).unwrap_or(whole);
        // These two are those of Atom, whatever a feed calls it.
        let name = match name.rsplit_once(':') {
            Some((_, time @ ("published" | "updated"))) => time,
            _ => name,
        };
        if let Some((at, texts)) = &mut self.entry {
            if deep != *at + 1 {
                return Ok(());
            }
            let mut all = TITLES.iter().chain(&TEXTS).chain(&TIMES).chain(&NAMED);
            let Some(wanted) = all.find(|wanted| **wanted == name) else {
                return Ok(());
            };
            // Atom has it as an attribute. Only the first ones are looked at.
            if *wanted == "link"
                && let Some(to) = link_of(part)
            {
                keep(texts, "link", to);
            }
            self.text = Some((deep, wanted, String::new()));
            return Ok(());
        }
        let is_entry = match self.form {
            Some(Form::Rss) => self.is_in_channel && deep == 3 && name == "item",
            Some(Form::Atom) => deep == 2 && name == "entry",
            Some(Form::Rdf) => deep == 2 && name == "item",
            None => false,
        };
        let is_atom = self.form == Some(Form::Atom);
        if is_entry {
            self.entry = Some((deep, Texts::new()));
        } else if !is_atom && deep == 2 && name == "channel" {
            (self.is_in_channel, self.has_channel) = (true, true);
        } else if name == "title"
            && (if is_atom {
                deep == 2
            } else {
                self.is_in_channel && deep == 3
            })
        {
            self.text = Some((deep, "title", String::new()));
        }
        Ok(())
    }

    fn closes(&mut self, whole: &str, deep: usize, now: i64) {
        if let Some((_, name, text)) = self.text.take_if(|(at, ..)| *at == deep) {
            match &mut self.entry {
                Some((_, texts)) => keep(texts, name, text),
                None if self.name.is_none() => self.name = plain(&text, NAME),
                None => {}
            }
        } else if let Some((_, _, text)) = &mut self.text
            && !is_inline(whole)
        {
            text.push(' ');
        }
        if let Some((_, texts)) = self.entry.take_if(|(at, _)| *at == deep)
            && let Some(entry) = entry_of(&texts, now)
            && self.seen.insert(entry.id.clone())
        {
            self.entries.push(entry);
        }
        if deep == 2 {
            self.is_in_channel = false;
        }
    }

    fn says(&mut self, said: &str) {
        if let Some((_, _, text)) = &mut self.text
            && text.len() < TAKEN
        {
            text.push_str(said);
        }
    }
}

/// The first one that says something counts.
fn keep(texts: &mut Texts, name: &'static str, text: String) {
    if !text.trim().is_empty() && !texts.iter().any(|(is, _)| *is == name) {
        texts.push((name, text));
    }
}

/// Where a link of Atom leads. One to something beside the article isn't it.
fn link_of(part: &BytesStart) -> Option<String> {
    let mut to = None;
    // Not whether one is there twice: that is looked up in all that came before.
    for own in part.attributes().with_checks(false).take(8).flatten() {
        let value = || own.normalized_value(XmlVersion::Implicit1_0).ok();
        match own.key.as_ref() {
            "rel" if value()? != "alternate" => return None,
            "href" => to = value().map(Cow::into_owned),
            _ => {}
        }
    }
    to
}

/// Reads one at `now`, in ms since 1970, and stops when it isn't done by `until`. Newest first, and at most `most` of them.
pub(super) fn read(
    body: &[u8],
    now: i64,
    most: usize,
    until: Instant,
) -> Result<Feed, &'static str> {
    let text = letters(body)?;
    let mut reader = Reader::from_str(&text);
    // "This & that" is a mistake that many make.
    reader.config_mut().allow_dangling_amp = true;
    let mut state = State::default();
    for count in 0_usize.. {
        if count.is_multiple_of(256) && Instant::now() >= until {
            return Err(TOO_LONG);
        }
        let why = if state.form.is_some() {
            BROKEN
        } else {
            NO_FEED
        };
        match reader.read_event().map_err(|_| why)? {
            Event::Start(part) => {
                state.deep += 1;
                state.opens(&part, state.deep)?;
            }
            Event::Empty(part) => {
                state.opens(&part, state.deep + 1)?;
                state.closes(part.name().as_ref(), state.deep + 1, now);
            }
            Event::End(part) => {
                state.closes(part.name().as_ref(), state.deep, now);
                state.deep = state.deep.saturating_sub(1);
            }
            Event::Text(said) => state.says(&said.into_inner()),
            Event::CData(said) => state.says(&said.into_inner()),
            // None of the feed's own is known: what a DOCTYPE says isn't read.
            Event::GeneralRef(name) => {
                let whole = format!("{};", name.into_inner());
                match sign(&whole) {
                    Some((sign, _)) => state.says(sign.encode_utf8(&mut [0; 4])),
                    None => state.says(&format!("&{whole}")),
                }
            }
            Event::Eof if state.deep > 0 => return Err(why),
            Event::Eof => break,
            Event::Comment(_) | Event::Decl(_) | Event::PI(_) | Event::DocType(_) => {}
        }
    }
    let is_feed = match state.form {
        Some(Form::Rss) => state.has_channel,
        form => form.is_some(),
    };
    if !is_feed {
        return Err(NO_FEED);
    }
    let mut entries = state.entries;
    // One without a time stays behind those that have one, in the order of the feed.
    entries.sort_by_key(|entry| std::cmp::Reverse(entry.at));
    entries.truncate(most);
    Ok(Feed {
        name: state.name,
        entries,
    })
}

fn hash_of(text: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    text.hash(&mut hasher);
    hasher.finish()
}

/// The same place, whatever is said of where one comes from.
fn place_of(link: &str) -> String {
    let (link, part) = link.split_once('#').unwrap_or((link, ""));
    let (page, asks) = link.split_once('?').unwrap_or((link, ""));
    let asks = asks.split('&').filter(|one| !one.starts_with("utm_"));
    let asks = asks.collect::<Vec<_>>().join("&");
    let mut place = page.to_string();
    for (sign, more) in [('?', asks.as_str()), ('#', part)] {
        if !more.is_empty() {
            place.push(sign);
            place.push_str(more);
        }
    }
    place
}

fn entry_of(texts: &Texts, now: i64) -> Option<Entry> {
    let of = |names: &[&str]| {
        let mut all = names.iter();
        all.find_map(|name| {
            texts
                .iter()
                .find(|(is, _)| is == name)
                .map(|(_, text)| text.as_str())
        })
    };
    let text = of(&TEXTS).and_then(|text| plain(text, TEXT));
    let title = of(&TITLES).and_then(|title| plain(title, TITLE));
    // Some have only a text.
    let title = title.or_else(|| Some(shortened(text.as_deref()?, TITLE)))?;
    let named = of(&NAMED).unwrap_or(&title).trim();
    let link = of(&["link"]).map(|link| hash_of(&place_of(link.trim())));
    let at = of(&TIMES).and_then(time_of);
    let at = at.filter(|at| (0..now + DAY).contains(at));
    Some(Entry {
        id: format!("{:016x}", hash_of(named)),
        link,
        text: text.filter(|text| *text != title),
        title,
        at: at.map(|at| at.min(now)),
    })
}

/// Zones by the names that feeds write, which stand for one time only. Those of America are known to who reads the rest.
const ZONES: [(&str, &str); 14] = [
    ("WEST", "+0100"),
    ("BST", "+0100"),
    ("CET", "+0100"),
    ("CEST", "+0200"),
    ("EET", "+0200"),
    ("EEST", "+0300"),
    ("MSK", "+0300"),
    ("HKT", "+0800"),
    ("JST", "+0900"),
    ("KST", "+0900"),
    ("AEST", "+1000"),
    ("AEDT", "+1100"),
    ("NZST", "+1200"),
    ("NZDT", "+1300"),
];

fn time_of(text: &str) -> Option<i64> {
    let text = text.trim();
    // As a letter has it.
    let mail = || {
        let word = |word: &str| {
            let zone = ZONES.iter().find(|(name, _)| *name == word);
            match zone {
                Some((_, zone)) => (*zone).to_string(),
                // 9:05 is 09:05.
                None if word.as_bytes().get(1) == Some(&b':') => format!("0{word}"),
                None => word.to_string(),
            }
        };
        // None is longer than this.
        let words: Vec<_> = text.split_whitespace().take(8).map(word).collect();
        let parser = DateTimeParser::new().relaxed_weekday(true);
        parser.parse_timestamp(words.join(" ")).ok()
    };
    // Without a zone it is taken as that of Greenwich.
    let plain = || {
        let at: DateTime = text.parse().ok()?;
        Some(at.to_zoned(TimeZone::UTC).ok()?.timestamp())
    };
    let at: Option<Timestamp> = text.parse().ok().or_else(plain).or_else(mail);
    at.map(Timestamp::as_millisecond)
}

/// What a text says without its tags, on one line, and no longer than this. None: nothing is left.
fn plain(text: &str, most: usize) -> Option<String> {
    let mut said = String::new();
    let mut rest = text;
    // Far more than is shown is never gone through: most of it can be tags.
    while let Some(c) = rest.chars().next().filter(|_| said.len() < 16 * most) {
        let after = &rest[c.len_utf8()..];
        if c == '<' && after.starts_with(|c: char| c.is_ascii_alphabetic() || "/!?".contains(c)) {
            rest = past_tag(after);
            // Two paragraphs are two words.
            said.push(' ');
        } else if let Some((sign, after)) = (c == '&').then(|| sign(after)).flatten() {
            said.push(sign);
            rest = after;
        } else {
            said.push(c);
            rest = after;
        }
    }
    let good = |c: char| if c.is_whitespace() { ' ' } else { c };
    let said: String = said.chars().map(good).filter(|c| !is_hidden(*c)).collect();
    let words: Vec<&str> = said.split_whitespace().collect();
    let line = shortened(&words.join(" "), most);
    (!line.is_empty()).then_some(line)
}

/// What comes after a tag. What a script or a style says is no text.
fn past_tag(after: &str) -> &str {
    let past = |text: &str, end: &str| -> usize {
        let at = text.find(end);
        at.map_or(text.len(), |at| at + end.len())
    };
    if after.starts_with("!--") {
        return &after[past(after, "-->")..];
    }
    let inner = &after[past(after, ">")..];
    let begins = |name: &str| {
        let head = after.get(..name.len());
        head.is_some_and(|head| head.eq_ignore_ascii_case(name))
    };
    for name in ["script", "style"] {
        if begins(name) {
            let mut rest = inner;
            while let Some(at) = rest.find("</") {
                rest = &rest[at + 2..];
                let head = rest.get(..name.len());
                if head.is_some_and(|head| head.eq_ignore_ascii_case(name)) {
                    return &rest[past(rest, ">")..];
                }
            }
            return "";
        }
    }
    inner
}

/// The names in HTML of the letters from 0xa0 to 0xff, in their order.
const LATIN: &str = "nbsp iexcl cent pound curren yen brvbar sect uml copy ordf laquo not shy reg macr deg plusmn sup2 sup3 acute micro \
    para middot cedil sup1 ordm raquo frac14 frac12 frac34 iquest Agrave Aacute Acirc Atilde Auml Aring AElig Ccedil Egrave Eacute Ecirc \
    Euml Igrave Iacute Icirc Iuml ETH Ntilde Ograve Oacute Ocirc Otilde Ouml times Oslash Ugrave Uacute Ucirc Uuml Yacute THORN szlig \
    agrave aacute acirc atilde auml aring aelig ccedil egrave eacute ecirc euml igrave iacute icirc iuml eth ntilde ograve oacute ocirc \
    otilde ouml divide oslash ugrave uacute ucirc uuml yacute thorn yuml";

/// The sign that is written as `&name;`, and what comes after it.
fn sign(after: &str) -> Option<(char, &str)> {
    let end = after.bytes().take(10).position(|b| b == b';')?;
    let (name, rest) = (&after[..end], &after[end + 1..]);
    let number = |text: &str, base| char::from_u32(u32::from_str_radix(text, base).ok()?);
    let sign = match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" | "rsquo" => '\'',
        "lsquo" => '‘',
        "ldquo" => '“',
        "rdquo" => '”',
        "ndash" => '–',
        "mdash" => '—',
        "hellip" => '…',
        "euro" => '€',
        "bull" => '•',
        "trade" => '™',
        _ => match name.strip_prefix('#') {
            Some(hex) if hex.starts_with(['x', 'X']) => number(&hex[1..], 16)?,
            Some(decimal) => number(decimal, 10)?,
            None => {
                let at = LATIN.split(' ').position(|latin| latin == name)?;
                char::from(0xa0 + u8::try_from(at).ok()?)
            }
        },
    };
    Some((sign, rest))
}

/// What isn't seen, or turns round what stands beside it.
fn is_hidden(c: char) -> bool {
    c.is_control()
        || matches!(
            c,
            '\u{ad}' | '\u{61c}' | '\u{180e}' | '\u{200b}' | '\u{200e}' | '\u{200f}'
        )
        || matches!(c, '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}')
        || matches!(c, '\u{fff0}'..='\u{fffb}' | '\u{e0000}'..='\u{e0fff}')
}

/// At most so many letters, and a sign that there was more.
fn shortened(text: &str, most: usize) -> String {
    if text.chars().count() <= most {
        return text.to_string();
    }
    let cut: String = text.chars().take(most - 1).collect();
    format!("{}…", cut.trim_end())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    /// 1 October 2026, noon.
    const NOW: i64 = 1_790_856_000_000;

    fn later() -> Instant {
        Instant::now() + Duration::from_secs(5)
    }

    fn of(xml: &str) -> Result<Feed, &'static str> {
        read(xml.as_bytes(), NOW, 10, later())
    }

    #[test]
    fn rss_and_atom_become_plain_texts_with_the_newest_first() {
        let feed = of(r#"<?xml version="1.0"?><rss version="2.0" xmlns:media="http://search.yahoo.com/mrss/"><channel>
            <title>Harbour &amp; Post</title>
            <item><title>Older</title><guid>a</guid><pubDate>Wed, 30 Sep 2026 08:00:00 GMT</pubDate></item>
            <item><media:title>A picture</media:title><title>Boats &lt;b&gt;back&lt;/b&gt;: 3 < 5 &amp;amp; more</title><link>https://example.com/?key=secret</link>
              <pubDate>Thu, 01 Oct 2026 10:00:00 +0200</pubDate>
              <description><![CDATA[<p>One</p><p>two&nbsp;three</p><script>alert(1)</script><img src="https://example.com/x.png">]]></description></item>
            <item><title>From the future</title><guid>f</guid><pubDate>Fri, 01 Oct 2027 10:00:00 GMT</pubDate></item>
            <item><title>Older again</title><guid>a</guid></item>
        </channel></rss>"#.replace("3 < 5", "3 &lt; 5").as_str()).unwrap();
        assert_eq!(feed.name.as_deref(), Some("Harbour & Post"));
        let titles: Vec<_> = feed.entries.iter().map(|e| e.title.as_str()).collect();
        assert_eq!(
            titles,
            ["Boats back : 3 < 5 & more", "Older", "From the future"]
        );
        assert_eq!(feed.entries[0].text.as_deref(), Some("One two three"));
        assert_eq!(
            (feed.entries[0].at, feed.entries[2].at),
            (Some(NOW - 4 * 3_600_000), None)
        );
        assert!(!format!("{feed:?}").contains("example.com"));

        let atom = of(r#"<feed xmlns="http://www.w3.org/2005/Atom"><title>T</title><entry><id>1</id><title type="html">&lt;i&gt;Hi&lt;/i&gt;</title>
            <updated>2026-10-01T09:00:00Z</updated><summary>S</summary></entry></feed>"#).unwrap();
        assert_eq!(
            (
                atom.entries[0].title.as_str(),
                atom.entries[0].text.as_deref()
            ),
            ("Hi", Some("S"))
        );
        assert_eq!(
            of("<rss><channel><title>Quiet</title></channel></rss>")
                .unwrap()
                .entries,
            []
        );
        let western = b"<?xml version=\"1.0\" encoding=\"ISO-8859-1\"?><rss><channel><title>Fj\xf8rd \x96 1</title></channel></rss>";
        assert_eq!(
            read(western, NOW, 10, later()).unwrap().name.as_deref(),
            Some("Fjørd – 1")
        );
    }

    #[test]
    fn a_feed_that_means_harm_is_refused_or_cut() {
        // What it names outside is never looked at, and nothing it makes up is known.
        let outside = r#"<!DOCTYPE r [<!ENTITY x SYSTEM "file:///c:/windows/win.ini"><!ENTITY y "yy">]><rss><channel><title>&x;&y;</title></channel></rss>"#;
        assert_eq!(of(outside).unwrap().name.as_deref(), Some("&x;&y;"));
        assert_eq!(of("<html><body>No</body></html>"), Err(NO_FEED));
        let deep = format!("<rss><channel>{}", "<a b='>'>".repeat(200_000));
        assert_eq!(of(&deep), Err(TOO_MUCH));
        // Each of these kept a core busy for hours or days once.
        let names: String = (0..60_000).map(|n| format!(" xmlns:n{n}='x'")).collect();
        let children = "<a xmlns:b='x'/>".repeat(60_000);
        let names = format!("<rss{names}><channel>{children}</channel></rss>");
        let words: String = (0..240_000).map(|n| format!(" a{n:x}=''")).collect();
        let words = format!("<feed><entry><link{words}/><title{words}>One</title></entry></feed>");
        let parts = format!("<rss><channel>{}</channel></rss>", "<a/>".repeat(400_000));
        let tags = format!(
            "<rss><channel><item><title>{}</title></item></channel></rss>",
            "&lt;!--".repeat(200_000)
        );
        for (what, xml, most) in [
            ("names", names, 0),
            ("words", words, 1),
            ("parts", parts, 0),
            ("tags", tags, 0),
        ] {
            let began = Instant::now();
            assert_eq!(of(&xml).unwrap().entries.len(), most, "{what}");
            assert!(
                began.elapsed() < Duration::from_secs(4),
                "{what}: {:?}",
                began.elapsed()
            );
        }
        // Whatever takes long is given up in time.
        assert_eq!(read(b"<rss/>", NOW, 10, Instant::now()), Err(TOO_LONG));
        let odd = format!(
            "<rss><channel><item><title>\u{202e}a\u{200b}b{}</title></item>{}</channel></rss>",
            "x".repeat(5000),
            "<item><title>&lt;script&gt;</title></item>".repeat(20)
        );
        let feed = of(&odd).unwrap();
        // What says nothing isn't there at all.
        assert_eq!(feed.entries.len(), 1);
        assert!(
            feed.entries[0].title.starts_with("abx")
                && feed.entries[0].title.chars().count() == TITLE
        );
        for broken in ["", "<", "<rss", "&", "<rss a='", "<rss/>"] {
            assert_eq!(of(broken), Err(NO_FEED), "{broken}");
        }
        for broken in [
            "<rss><channel><item>",
            "<feed><entry></feed>",
            "<feed></entry>",
        ] {
            assert_eq!(of(broken), Err(BROKEN), "{broken}");
        }
        for text in [
            "&",
            "&#;",
            "&#xffffffff;",
            "&#0;",
            "<",
            "<!--",
            "<script",
            "</",
            "&ø;",
            "<sø",
        ] {
            plain(text, 10);
        }
    }

    #[test]
    fn a_feed_is_read_as_people_write_them() {
        // The time of a zone that is known, one that isn't, one of tomorrow, and one that nobody can mean.
        let hour = 3_600_000;
        for (said, at) in [
            ("Thu, 01 Oct 2026 13:00:00 CEST", Some(NOW - hour)),
            (
                "Thu, 1 Oct 2026 9:05:00 GMT",
                Some(NOW - 3 * hour + 5 * 60_000),
            ),
            ("Thu, 01 Oct 2026 20:00:00 JST", Some(NOW - hour)),
            ("Thu, 01 Oct 2026 15:00:00 XYZT", Some(NOW)),
            ("2026-10-01T09:00:00", Some(NOW - 3 * hour)),
            ("2026-10-01 11:00:00+02:00", Some(NOW - 3 * hour)),
            ("Sat, 03 Oct 2026 12:00:00 GMT", None),
            ("soon", None),
        ] {
            let feed = of(&format!(
                "<rss><channel><item><title>x</title><pubDate>{said}</pubDate></item></channel></rss>"
            ));
            assert_eq!(feed.unwrap().entries[0].at, at, "{said}");
        }
        // The newest of a long one stands last.
        let many: String = (0..700)
            .map(|n| {
                format!(
                    "<item><title>{n}</title><pubDate>{}</pubDate></item>",
                    Timestamp::from_second(1_700_000_000 + n).unwrap()
                )
            })
            .collect();
        assert_eq!(
            of(&format!("<rss><channel>{many}</channel></rss>"))
                .unwrap()
                .entries[0]
                .title,
            "699"
        );
        // An old one with its DOCTYPE, a name of HTML, and a sign that should have been written otherwise.
        let old = r#"<?xml version="1.0"?><!-- <a> --><!DOCTYPE rss PUBLIC "-//N//DTD RSS 0.91//EN" "http://example.com/rss.dtd">
            <rss version="0.91"><channel><title>Caf&eacute;&nbsp;& Bar</title></channel></rss>"#;
        assert_eq!(of(old).unwrap().name.as_deref(), Some("Café & Bar"));
        let atom = of(
            r#"<a:feed xmlns:a="x"><a:entry><a:title type="xhtml"><div><p>One</p><p>two</p></div></a:title><media:title>No</media:title>
            <a:link rel="self" href="https://example.com/self"/><a:link href="https://example.com/1?utm_source=x"/></a:entry></a:feed>"#,
        );
        let atom = &atom.unwrap().entries[0];
        assert_eq!(
            (atom.title.as_str(), atom.link),
            ("One two", Some(hash_of("https://example.com/1")))
        );
        for (link, place) in [
            (
                "https://a.example/?utm_source=x&p=1",
                "https://a.example/?p=1",
            ),
            (
                "https://a.example/?p=1&utm_source=x#v3",
                "https://a.example/?p=1#v3",
            ),
            (
                "https://a.example/one?utm_a=1&utm_b=2",
                "https://a.example/one",
            ),
        ] {
            assert_eq!(place_of(link), place);
        }
        // Prefixes of a feed's own choosing, and tags inside a word.
        let net = of(
            r#"<rss xmlns:a10="x"><channel><item><title>x</title><a10:updated>2026-10-01T09:00:00Z</a10:updated></item></channel></rss>"#,
        );
        assert_eq!(net.unwrap().entries[0].at, Some(NOW - 3 * hour));
        let rdf = of("<rdf:RDF><rss:channel><rss:title>N</rss:title></rss:channel><rss:item><rss:title>One</rss:title></rss:item></rdf:RDF>").unwrap();
        assert_eq!((rdf.name.as_deref(), rdf.entries.len()), (Some("N"), 1));
        let joined = of(
            r#"<feed><entry><title type="xhtml"><div><b>H</b>arbour<br/>Post</div></title></entry></feed>"#,
        );
        assert_eq!(joined.unwrap().entries[0].title, "Harbour Post");
        let picture = format!(
            "<rss><channel><item><title>x</title><description>&lt;img src='{}'&gt;Text</description></item></channel></rss>",
            "A".repeat(100_000)
        );
        assert_eq!(
            of(&picture).unwrap().entries[0].text.as_deref(),
            Some("Text")
        );
        let named =
            |body: &[u8]| read(body, NOW, 10, later()).map(|feed| feed.name.unwrap_or_default());
        let of_title = |head: &str, title: &[u8]| {
            let parts = [
                head.as_bytes(),
                b"<rss><channel><title>",
                title,
                b"</title></channel></rss>",
            ];
            named(&parts.concat())
        };
        assert_eq!(
            of_title("<?xml version='1.0' encoding='ISO-8859-15'?>", b"5 \xa4"),
            Ok("5 €".into())
        );
        assert_eq!(of_title("", b"Fj\xf8rd"), Ok("Fjørd".into()));
        assert_eq!(
            of_title("<?xml version='1.0' encoding='utf-8'?>", b"\xc3\xb8 \xf8!"),
            Ok("ø \u{fffd}!".into())
        );
        for head in [
            "<?xml version='1.0' encoding='windows-1251'?>",
            "<?xml version='1.0' encoding = 'windows-1251'?>",
            "",
        ] {
            let privet = b"\xcf\xf0\xe8\xe2\xe5\xf2";
            assert_eq!(of_title(head, privet), Err(NO_LETTERS), "{head}");
        }
    }
}
