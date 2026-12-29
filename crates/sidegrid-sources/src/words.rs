//! Text from a service, as it may be shown: what other people wrote is only words here. It has no control characters, none that turn
//! the order of what follows around, and none that is there without being seen. An emoji that is joined out of several stays whole.

/// The most characters of what somebody or something is called, of a title, and of a message.
pub(crate) const NAME: usize = 100;
pub(crate) const TITLE: usize = 300;
pub(crate) const MESSAGE: usize = 500;

const JOINER: char = '\u{200d}';

fn is_odd(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{61c}' | '\u{200b}' | '\u{200e}' | '\u{200f}')
        || matches!(c, '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

/// Whether nothing may be cut between these two: they are one emoji.
fn is_one(before: char, after: char) -> bool {
    let is_part = |c: char| {
        matches!(c, JOINER | '\u{20e3}' | '\u{fe00}'..='\u{fe0f}')
            || matches!(c, '\u{1f3fb}'..='\u{1f3ff}' | '\u{e0020}'..='\u{e007f}')
    };
    before == JOINER || is_part(after)
}

/// Whether a cut at `end` goes through a flag, which is two letters of its own kind.
fn is_in_a_flag(all: &[char], end: usize) -> bool {
    let is_letter = |c: &&char| matches!(**c, '\u{1f1e6}'..='\u{1f1ff}');
    all[..end].iter().rev().take_while(is_letter).count() % 2 == 1
        && all.get(end).is_some_and(|c| is_letter(&c))
}

/// Whether this can be the name of a channel of Twitch: nothing else may be in it.
pub(crate) fn is_channel(name: &str) -> bool {
    let fits = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    (1..=25).contains(&name.len()) && name.bytes().all(fits)
}

/// None when nothing is left.
pub(crate) fn clean(text: &str, longest: usize) -> Option<String> {
    let line = |c: char| match c {
        '\t' | '\n' | '\r' | '\u{2028}' | '\u{2029}' => ' ',
        c => c,
    };
    let all = text.trim().chars().map(line).filter(|c| !is_odd(*c));
    let all: Vec<char> = all.take(longest + 1).collect();
    let mut end = all.len().min(longest);
    if all.len() > longest {
        while end > 0 && (is_one(all[end - 1], all[end]) || is_in_a_flag(&all, end)) {
            end -= 1;
        }
    }
    let text: String = all[..end].iter().collect();
    let text = text.trim_matches(|c: char| c.is_whitespace() || c == JOINER);
    (!text.is_empty()).then(|| text.to_string())
}

#[test]
fn what_cannot_be_seen_goes_and_a_joined_emoji_stays_whole() {
    let odd = "\u{202e}A\u{200b}\u{200e}\u{200f}\u{61c}b\u{1}\nc\u{2028}d\u{2029}\u{2066}";
    assert_eq!(clean(odd, NAME).as_deref(), Some("Ab c d"));
    let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}";
    assert_eq!(clean(family, NAME).as_deref(), Some(family));
    // Three characters fit, and the family has five.
    assert_eq!(clean(&format!("ab{family}"), 5).as_deref(), Some("ab"));
    let flags = "\u{1f1f3}\u{1f1f4}\u{1f1f5}\u{1f1f9}";
    assert_eq!(clean(flags, 3), Some(flags.chars().take(2).collect()));
    assert_eq!(
        clean(&"é".repeat(400), TITLE).map(|t| t.chars().count()),
        Some(300)
    );
    assert_eq!(clean("\u{200b} \u{200d}\n", MESSAGE), None);
}
