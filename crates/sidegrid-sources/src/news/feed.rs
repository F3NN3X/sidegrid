//! Reads RSS and Atom. Whoever wrote a feed is a stranger: it has no say in how much is read, nothing outside it is fetched for it, and
//! what comes out is plain text of a known length. Its links and pictures are left where they are.
use jiff::Timestamp;
use jiff::fmt::rfc2822::DateTimeParser;
use roxmltree::{Document, Node, ParsingOptions};
use std::borrow::Cow;
use std::collections::HashSet;
use std::hash::{DefaultHasher, Hash, Hasher};

/// So many parts a feed can have. The large ones have some ten thousand.
const NODES: u32 = 200_000;
/// So deep they can lie in each other. A feed has five levels, and what it quotes some more.
const DEEP: usize = 100;
/// So many entries are looked at. The newest ones of them are shown.
const LOOKED: usize = 500;
const TITLE: usize = 200;
const TEXT: usize = 400;
const NAME: usize = 60;
/// A little ahead is a clock that is wrong. More than this, in ms, is no time at all, or it would stay first.
const AHEAD: i64 = 60 * 60 * 1000;

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Entry {
    /// Of what the feed says it is, but not that itself: it is an address most of the time.
    pub id: String,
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
const TOO_MUCH: &str = "This feed is too large.";

/// Bytes from 0x80 to 0x9f as Windows writes them. Those that stand for nothing are left out.
const WINDOWS: &str = "€\u{0}‚ƒ„…†‡ˆ‰Š‹Œ\u{0}Ž\u{0}\u{0}‘’“”•–—˜™š›œ\u{0}žŸ";

/// The text of the file. Nearly all are UTF-8, and most others are of Western Europe.
fn letters(body: &[u8]) -> Result<Cow<'_, str>, &'static str> {
    if let Ok(text) = std::str::from_utf8(body) {
        return Ok(text.trim_start_matches('\u{feff}').into());
    }
    let head = String::from_utf8_lossy(&body[..body.len().min(200)]).to_ascii_lowercase();
    let is_western = ["iso-8859-1\"", "iso-8859-1'", "windows-1252"];
    if !is_western.iter().any(|name| head.contains(name)) {
        return Err(NO_LETTERS);
    }
    let windows: Vec<char> = WINDOWS.chars().collect();
    let one = |byte: &u8| match byte {
        0x80..=0x9f => windows[usize::from(byte - 0x80)],
        _ => char::from(*byte),
    };
    Ok(body.iter().map(one).filter(|c| *c != '\0').collect())
}

/// Whether parts lie in each other too deep. The reader below goes one call deeper for each, so this is looked at before.
fn is_deep(text: &str) -> bool {
    let (mut deep, mut rest) = (0usize, text);
    while let Some(at) = rest.find('<') {
        rest = &rest[at + 1..];
        let past = |end: &str| rest.find(end).map_or("", |at| &rest[at + end.len()..]);
        if rest.starts_with("![CDATA[") {
            rest = past("]]>");
        } else if rest.starts_with("!--") {
            rest = past("-->");
        } else if rest.starts_with(['?', '!']) {
            rest = past(">");
        } else if rest.starts_with('/') {
            deep = deep.saturating_sub(1);
        } else {
            // A `>` can stand in what an attribute says.
            let mut quote = None;
            let end = rest.char_indices().find(|(_, c)| match quote {
                Some(open) => {
                    if *c == open {
                        quote = None;
                    }
                    false
                }
                None => {
                    if matches!(c, '"' | '\'') {
                        quote = Some(*c);
                    }
                    *c == '>'
                }
            });
            let Some((end, _)) = end else { return false };
            if !rest[..end].ends_with('/') {
                deep += 1;
            }
            if deep > DEEP {
                return true;
            }
            rest = &rest[end + 1..];
        }
    }
    false
}

/// Reads one at `now`, in ms since 1970. Newest first, and at most `most` of them.
pub(super) fn read(body: &[u8], now: i64, most: usize) -> Result<Feed, &'static str> {
    let text = letters(body)?;
    if is_deep(&text) {
        return Err(TOO_MUCH);
    }
    let options = ParsingOptions {
        // Without one it has no entities of its own, and names no file outside.
        allow_dtd: false,
        nodes_limit: NODES,
        ..ParsingOptions::default()
    };
    let document = Document::parse_with_options(&text, options).map_err(|why| match why {
        roxmltree::Error::NodesLimitReached => TOO_MUCH,
        _ => NO_FEED,
    })?;
    let root = document.root_element();
    let is = |node: &Node, name: &str| node.tag_name().name() == name;
    let (about, all, entry) = match root.tag_name().name() {
        "feed" => (root, root, "entry"),
        "rss" => {
            let channel = root.children().find(|node| is(node, "channel"));
            let channel = channel.ok_or(NO_FEED)?;
            (channel, channel, "item")
        }
        // The old one, whose entries lie beside what they are of.
        "RDF" => {
            let channel = root.children().find(|node| is(node, "channel"));
            (channel.unwrap_or(root), root, "item")
        }
        _ => return Err(NO_FEED),
    };
    let mut seen = HashSet::new();
    let entries = all.children().filter(|node| is(node, entry)).take(LOOKED);
    let mut entries: Vec<_> = entries
        .filter_map(|node| entry_of(node, now))
        .filter(|entry| seen.insert(entry.id.clone()))
        .collect();
    // One without a time stays behind those that have one, in the order of the feed.
    entries.sort_by_key(|entry| std::cmp::Reverse(entry.at));
    entries.truncate(most);
    let name = own(about, &["title"]).and_then(|title| plain(&title, NAME));
    Ok(Feed { name, entries })
}

/// What is written in the first of these that is there and says something. Names with a prefix count by what comes after it.
fn own(node: Node, names: &[&str]) -> Option<String> {
    names.iter().find_map(|name| {
        let is_it = |child: &Node| {
            let space = child.tag_name().namespace().unwrap_or_default();
            // A picture beside an entry has a title of its own.
            child.tag_name().name() == *name && !space.contains("mrss") && !space.contains("itunes")
        };
        let all = node.children().filter(is_it);
        all.map(|child| {
            let texts = child.descendants().filter(Node::is_text);
            texts.filter_map(|text| text.text()).collect::<String>()
        })
        .find(|text| !text.trim().is_empty())
    })
}

fn entry_of(node: Node, now: i64) -> Option<Entry> {
    let text = own(node, &["description", "summary", "content", "encoded"]);
    let text = text.and_then(|text| plain(&text, TEXT));
    let title = own(node, &["title"]).and_then(|title| plain(&title, TITLE));
    // Some have only a text.
    let title = title.or_else(|| Some(shortened(text.as_deref()?, TITLE)))?;
    let at = own(node, &["pubDate", "published", "updated", "date"]).and_then(|at| time_of(&at));
    let named = own(node, &["guid", "id", "link"]);
    let mut hasher = DefaultHasher::new();
    named.as_deref().unwrap_or(&title).trim().hash(&mut hasher);
    Some(Entry {
        id: format!("{:016x}", hasher.finish()),
        text: text.filter(|text| *text != title),
        title,
        at: at.filter(|at| (0..now + AHEAD).contains(at)),
    })
}

fn time_of(text: &str) -> Option<i64> {
    let text = text.trim();
    let mail = || {
        let parser = DateTimeParser::new().relaxed_weekday(true);
        parser.parse_timestamp(text).ok()
    };
    let at: Option<Timestamp> = text.parse().ok().or_else(mail);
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
        "nbsp" => ' ',
        "ndash" => '–',
        "mdash" => '—',
        "hellip" => '…',
        "euro" => '€',
        _ => match name.strip_prefix('#')? {
            hex if hex.starts_with(['x', 'X']) => number(&hex[1..], 16)?,
            decimal => number(decimal, 10)?,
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

    /// 1 October 2026, noon.
    const NOW: i64 = 1_790_856_000_000;

    fn of(xml: &str) -> Result<Feed, &'static str> {
        read(xml.as_bytes(), NOW, 10)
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
            read(western, NOW, 10).unwrap().name.as_deref(),
            Some("Fjørd – 1")
        );
    }

    #[test]
    fn a_feed_that_means_harm_is_refused_or_cut() {
        let outside = r#"<!DOCTYPE r [<!ENTITY x SYSTEM "file:///c:/windows/win.ini">]><rss><channel><title>&x;</title></channel></rss>"#;
        assert_eq!(of(outside), Err(NO_FEED));
        assert_eq!(of("<html><body>No</body></html>"), Err(NO_FEED));
        let deep = format!("<rss><channel>{}", "<a b='>'>".repeat(400_000));
        assert_eq!(of(&deep), Err(TOO_MUCH));
        let many = format!("<rss><channel>{}</channel></rss>", "<a/>".repeat(300_000));
        assert_eq!(of(&many), Err(TOO_MUCH));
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
        for broken in ["", "<", "<rss", "<rss><channel><item>", "&", "<rss a='"] {
            assert_eq!(of(broken), Err(NO_FEED), "{broken}");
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
}
