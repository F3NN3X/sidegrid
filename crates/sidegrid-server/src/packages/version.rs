//! Which of two versions is the newer one: three numbers, and perhaps a word after a dash that says it comes before those.
use std::cmp::Ordering;

/// A number of any length: the longer one is larger, once it starts with no zero.
fn number(text: &str) -> (usize, &str) {
    let text = text.trim_start_matches('0');
    (text.len(), text)
}

fn split(version: &str) -> (&str, Option<&str>) {
    match version.split_once('-') {
        Some((numbers, word)) => (numbers, Some(word)),
        None => (version, None),
    }
}

/// The three numbers alone.
pub fn numbers(a: &str, b: &str) -> Ordering {
    let (a, b) = (split(a).0.split('.'), split(b).0.split('.'));
    a.map(number).cmp(b.map(number))
}

pub fn compare(a: &str, b: &str) -> Ordering {
    let words = match (split(a).1, split(b).1) {
        (Some(a), Some(b)) => a.split('.').map(part).cmp(b.split('.').map(part)),
        (a, b) => a.is_none().cmp(&b.is_none()),
    };
    numbers(a, b).then(words)
}

/// A part of the word: a number comes before any text.
fn part(text: &str) -> (bool, usize, &str) {
    if text.bytes().all(|b| b.is_ascii_digit()) {
        let (length, digits) = number(text);
        return (false, length, digits);
    }
    (true, 0, text)
}

#[test]
fn an_older_version_is_not_taken_for_a_newer_one() {
    let in_order = [
        "1.0.0-beta.2",
        "1.0.0-beta.10",
        "1.0.0",
        "1.9.0",
        "1.10.0",
        "2.0.0",
    ];
    for pair in in_order.windows(2) {
        assert_eq!(compare(pair[0], pair[1]), Ordering::Less, "{pair:?}");
    }
    assert_eq!(numbers("2.0.0-alpha.0", "2.0.0"), Ordering::Equal);
}
