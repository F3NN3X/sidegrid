//! Files of a later version. They aren't broken: they say who saved them or what they need, and nobody touches them.
use serde_json::Value;

/// This version. Every document of the app says under `savedBy` which one saved it.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The first version that knows connections that stay open (`live` and `whenDown` in plugin.json). An older one refuses such a package,
/// and says why only when the package says what it needs.
pub const LIVE_SINCE: &str = "2026.1229.1";
/// The same of devices that speak SNMP (`speaks`, `oids` and `table`).
pub const SNMP_SINCE: &str = "2026.1229.2";
/// The same of a sign-in with several cookies (a list in `cookie`) and of older readings (`earlier`).
pub const COOKIES_SINCE: &str = "2027.102.1";
pub const EARLIER_SINCE: &str = "2027.102.1";
/// Smooth movement, which a theme or a card can choose. Betas had it first, and what they shared names them.
const SMOOTH_SINCE: &str = "2027.101.3";
/// Light round the lines of graphs, how thick rings are, and pictures that wait until they are seen.
const GLOW_SINCE: &str = "2027.102.1";

/// Whether a package that has something which came with version `since` has to say so, because it says a lower one or none. What is built
/// before that version is out can try one that needs just what it is.
pub fn has_to_need(manifest: &Value, since: &'static str) -> bool {
    let least = std::cmp::min_by_key(since, VERSION, |version| numbers(version));
    let needs = manifest.pointer("/needs/sidegrid").and_then(Value::as_str);
    needs.and_then(numbers) < numbers(least)
}

/// What of this theme, screen or widget an older Sidegrid refuses, and the first version that knows it. What the script of a widget gives isn't
/// seen here.
pub fn came_with(title: &str, doc: &Value) -> Vec<(&'static str, &'static str)> {
    // A choice of a theme can have elements of its own.
    let in_theme = |at: &str| title == "Theme" && any(doc, &|one| one.pointer(at).is_some());
    let in_look = |key: &str| {
        title == "Screen"
            && any(doc, &|one| {
                one.get("look").is_some_and(|look| look.get(key).is_some())
            })
    };
    let waits = |one: &Value| one.get("image").is_some() && one.get("waits").is_some();
    [
        (
            in_theme("/elements/trend/smooth") || in_look("smooth"),
            "\"smooth\"",
            SMOOTH_SINCE,
        ),
        (
            in_theme("/elements/trend/glow"),
            "\"glow\" for graphs",
            GLOW_SINCE,
        ),
        (in_theme("/elements/rings"), "\"rings\"", GLOW_SINCE),
        (in_look("graphGlow"), "\"graphGlow\"", GLOW_SINCE),
        (in_look("ringThick"), "\"ringThick\"", GLOW_SINCE),
        (
            title == "Widget" && any(doc, &waits),
            "\"waits\"",
            GLOW_SINCE,
        ),
    ]
    .into_iter()
    .filter_map(|(is_used, what, since)| is_used.then_some((what, since)))
    .collect()
}

/// Whether this holds for the document or anything in it.
fn any(doc: &Value, holds: &dyn Fn(&Value) -> bool) -> bool {
    holds(doc)
        || match doc {
            Value::Array(all) => all.iter().any(|one| any(one, holds)),
            Value::Object(all) => all.values().any(|one| any(one, holds)),
            _ => false,
        }
}

fn numbers(version: &str) -> Option<[u64; 3]> {
    let mut parts = version.split(['-', '+']).next()?.split('.');
    let mut next = || parts.next()?.parse().ok();
    Some([next()?, next()?, next()?])
}

/// The version in this place as people say it, when it comes after this one: `2026.1224.1`.
fn after(doc: &Value, at: &str) -> Option<String> {
    let said = doc.pointer(at)?.as_str().and_then(numbers)?;
    let [major, minor, patch] = said;
    (Some(said) > numbers(VERSION)).then(|| match patch {
        0 => format!("{major}.{minor}"),
        _ => format!("{major}.{minor}.{patch}"),
    })
}

/// The later version that saved this document. This one can often read it all the same.
pub fn saved_by_later(doc: &Value) -> Option<String> {
    after(doc, "/savedBy")
}

/// What to say of one that a later version saved, when this one can't read it.
pub fn cannot_read(by: &str) -> String {
    format!("Sidegrid {by} saved it, and this version can't read it")
}

/// Why a document of this format can't be read here, when it says itself that it is of a later version: a package by what it needs, and
/// everything by its format.
pub fn later(title: &str, doc: &Value) -> Option<String> {
    let needs = after(doc, "/needs/sidegrid").filter(|_| title == "Package");
    if let Some(needs) = needs {
        return Some(format!("this needs Sidegrid {needs}"));
    }
    let format = doc.get("format").and_then(Value::as_u64);
    format.filter(|format| *format > 1).map(|_| {
        let by = saved_by_later(doc);
        by.map_or("this needs a later Sidegrid".into(), |by| cannot_read(&by))
    })
}

#[test]
fn what_is_of_a_later_one_says_so_and_nothing_else_does() {
    use serde_json::json;
    let says = |title, doc| later(title, &doc);
    let needs = |version| json!({ "format": 1, "needs": { "sidegrid": version }, "new": 1 });
    let said = Some("this needs Sidegrid 9999.1".to_string());
    assert_eq!(says("Package", needs("9999.1.0")), said);
    assert_eq!(says("Package", needs("2.0.0")), None);
    assert_eq!(says("Widget", needs("9999.1.0")), None);
    let said = Some("this needs a later Sidegrid".to_string());
    assert_eq!(says("Widget", json!({ "format": 2 })), said);
    assert_eq!(says("Theme", json!({ "format": 1 })), None);
    let by = |version| saved_by_later(&json!({ "savedBy": version }));
    assert_eq!(by("9999.1.2").as_deref(), Some("9999.1.2"));
    assert_eq!(by("9999.1.0-beta.1").as_deref(), Some("9999.1"));
    assert_eq!((by(VERSION), by("later")), (None, None));
    let said = says("Theme", json!({ "format": 2, "savedBy": "9999.0.0" }));
    assert_eq!(said, Some(cannot_read("9999.0")));
}
