//! Files of a later version. They aren't broken: they say what they need, and nobody touches them.
use serde_json::Value;

/// The formats that say it under `needs`. In a widget that word is a condition.
const SAYING: [&str; 3] = ["Package", "Screen", "Settings"];

fn numbers(version: &str) -> Option<[u64; 3]> {
    let mut parts = version.split(['-', '+']).next()?.split('.');
    let mut next = || parts.next()?.parse().ok();
    Some([next()?, next()?, next()?])
}

/// What a document of this format needs, when that is a later Sidegrid than this one: it says so, or has a later format.
pub fn later(title: &str, doc: &Value) -> Option<String> {
    let needs = doc.pointer("/needs/sidegrid").and_then(Value::as_str);
    let needs = needs.filter(|_| SAYING.contains(&title));
    let own = env!("CARGO_PKG_VERSION");
    if let Some(all) = needs
        .and_then(numbers)
        .filter(|all| Some(*all) > numbers(own))
    {
        let [major, minor, patch] = all;
        let patch = if patch == 0 {
            String::new()
        } else {
            format!(".{patch}")
        };
        return Some(format!("this needs Sidegrid {major}.{minor}{patch}"));
    }
    let format = doc.get("format").and_then(Value::as_u64);
    format
        .filter(|format| *format > 1)
        .map(|_| "this needs a later Sidegrid".to_string())
}

#[test]
fn what_needs_a_later_one_says_so_and_nothing_else_does() {
    use serde_json::json;
    let says = |title, doc| later(title, &doc);
    let needs = |version| json!({ "format": 1, "needs": { "sidegrid": version }, "new": 1 });
    let said = Some("this needs Sidegrid 2.1".to_string());
    for title in SAYING {
        assert_eq!(says(title, needs("2.1.0")), said);
        assert_eq!(says(title, needs("2.0.0")), None);
    }
    assert_eq!(says("Widget", needs("2.1.0")), None);
    let said = Some("this needs a later Sidegrid".to_string());
    assert_eq!(says("Widget", json!({ "format": 2 })), said);
    assert_eq!(says("Theme", json!({ "format": 1 })), None);
}
