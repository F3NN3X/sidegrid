//! What Themely says of a package and of what was sent, in the words of this app.
use super::*;

/// How a submission stands, by what Themely says of it.
pub(super) fn state(own: &Value) -> Option<(&'static str, Option<String>)> {
    let why = |text: &Value| text.as_str().map(line).filter(|text| !text.is_empty());
    if own["pulled"].is_object() {
        return Some(("pulled", why(&own["pulled"]["reason"])));
    }
    let is_over = own["check"]["status"] == "passed"
        && matches!(own["scan"]["status"].as_str(), Some("clean" | "skipped"));
    Some(match own["status"].as_str()? {
        "pending" if is_over && own["goesLive"] == "person" => ("person", None),
        "pending" => ("checking", None),
        // Its author hasn't shown it to anybody.
        "live" | "superseded" if own["productUrl"].is_null() => ("accepted", None),
        "live" | "superseded" => ("live", None),
        "rejected" => {
            let issues = own["check"]["report"]["issues"].as_array();
            let mut issues = issues.into_iter().flatten();
            let first = issues.find(|one| one["severity"] == "error");
            let first = first.and_then(|one| why(&one["message"]));
            ("refused", why(&own["reviewNote"]).or(first))
        }
        _ => return None,
    })
}

/// Puts what Themely says of it now into what is known of it.
pub(super) fn learn(last: &mut Last, own: &Value) {
    if let Some((state, why)) = state(own) {
        (last.state, last.why) = (state.into(), why);
    }
    let page = |name: &str| own[name].as_str().and_then(ask::page);
    if let Some(page) = page("editUrl") {
        last.edit_url = Some(page);
    }
    last.product_url = page("productUrl");
}

/// What there is to say of one that was sent. What a file says besides isn't known.
const STATES: [&str; 8] = [
    UNKNOWN, NEVER, "checking", "person", "accepted", "live", "refused", "pulled",
];
/// Nobody knows whether Themely has it.
pub(super) const UNKNOWN: &str = "unknown";
/// Themely never got it.
pub(super) const NEVER: &str = "lost";

/// As `WireSent`.
pub(super) fn told_of(id: &str, title: &str, last: &Last) -> Value {
    let state = STATES.iter().find(|own| **own == last.state);
    let mut told = json!({
        "id": id, "title": title, "version": last.version, "at": last.at, "state": state.unwrap_or(&UNKNOWN),
    });
    let more = [
        ("why", &last.why),
        ("page", &last.product_url),
        ("edit", &last.edit_url),
    ];
    for (name, text) in more {
        if let Some(text) = text {
            told[name] = text.as_str().into();
        }
    }
    told
}

/// What Themely has against it, as the checker here says such things.
pub(super) fn refused(answer: &Value) -> packages::Not {
    let text = |own: &Value, key: &str| own[key].as_str().map(line).unwrap_or_default();
    let issues = answer["report"]["issues"].as_array();
    let issues = issues.into_iter().flatten();
    let mut errors: Vec<Finding> = issues
        .filter(|one| one["severity"] == "error")
        .map(|one| Finding {
            rule: Rule::Format,
            level: Level::Error,
            file: text(one, "file"),
            at: place(&text(one, "file"), &text(one, "field")),
            problem: text(one, "message"),
            fix: String::new(),
        })
        .collect();
    let more = errors.len().saturating_sub(MOST_FINDINGS);
    errors.truncate(MOST_FINDINGS);
    packages::Not::Refused(errors, more)
}

/// Where something is in a package: the page doesn't know which file it is about.
pub(super) fn place(file: &str, at: &str) -> String {
    match (file, at) {
        (file, "") => file.into(),
        ("", at) => at.into(),
        (file, at) => format!("{file}: {at}"),
    }
}

/// What it may do that the version before couldn't, or that is said in other words now.
pub(super) struct Changed {
    pub(super) new: Vec<Access>,
    pub(super) is_reworded: bool,
}

/// `before` as Themely has it. None: that can't be read.
pub(super) fn changed(before: &Value, now: &[Access]) -> Option<Changed> {
    let one = |own: &Value| {
        let text = |key: &str| own[key].as_str().map(str::to_string);
        Some((text("id")?, (text("title")?, text("detail")?)))
    };
    let before: Option<BTreeMap<_, _>> = before.as_array()?.iter().map(one).collect();
    let before = before?;
    let new = now.iter().filter(|own| !before.contains_key(&own.id));
    let is_other = |own: &Access| {
        let known = before.get(&own.id);
        known.is_some_and(|(title, detail)| *title != own.title || *detail != own.detail)
    };
    Some(Changed {
        new: new.cloned().collect(),
        is_reworded: now.iter().any(is_other),
    })
}

/// What happens to it after the checks, as `WireSendLook` has it.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Comes {
    pub(super) goes: &'static str,
    pub(super) because: Option<&'static str>,
    pub(super) more: Vec<Access>,
    /// The version people have now.
    pub(super) before: Option<String>,
}

impl Comes {
    /// By what Themely says of the package, and what this version may do by the checks here. Only what is certain is said to be so.
    pub(super) fn of(own: &Value, now: &[Access], checks: u32) -> Self {
        let signed = &own["signed"];
        let is_first =
            own["exists"] == false || (signed.is_null() && own["nextGoesLive"] == "person");
        let (goes, because, more) =
            match (own["nextGoesLive"].as_str(), changed(&signed["may"], now)) {
                _ if is_first => ("person", Some("first"), Vec::new()),
                // Its author can publish its page before the checks are over, and then it goes live by itself.
                (Some("person"), _) if own["productUrl"].is_null() => {
                    ("unknown", Some("unpublished"), Vec::new())
                }
                (Some("person"), _) => ("unknown", Some("other"), Vec::new()),
                (Some("itself"), Some(changed)) if !changed.new.is_empty() => {
                    // Other checks can have another name for what it could do before too.
                    let is_same = signed["checksVersion"] == checks;
                    let goes = if is_same { "person" } else { "unknown" };
                    (goes, Some("more"), changed.new)
                }
                // The words can be another version's of the checker, and Themely's own are the same as before then.
                (Some("itself"), Some(changed)) if !changed.is_reworded => {
                    ("itself", None, Vec::new())
                }
                _ => ("unknown", None, Vec::new()),
            };
        Self {
            goes,
            because,
            more,
            before: signed["version"].as_str().map(line),
        }
    }
}

/// What Themely may call a submission.
pub(super) fn is_name(name: &str) -> bool {
    let is_one = |b: u8| b.is_ascii_alphanumeric() || b == b'-';
    (1..=80).contains(&name.len()) && name.bytes().all(is_one)
}

#[test]
fn a_person_is_promised_only_when_that_is_certain() {
    let one = |id: &str| Access {
        id: id.into(),
        title: id.into(),
        detail: id.into(),
    };
    let (code, host) = (one("code"), one("host:x"));
    let there = |next: &str, page: Value, checks: u32| {
        json!({
            "exists": true, "nextGoesLive": next, "productUrl": page,
            "signed": { "version": "1.0.0", "checksVersion": checks, "may": [code] },
        })
    };
    let of = |there: &Value, now: &[Access]| {
        let comes = Comes::of(there, now, 2);
        (comes.goes, comes.because)
    };
    let page = json!("https://themely.dev/product/x");
    let same = [code.clone()];
    let more = [code.clone(), host];
    // Its page can be published, and its author verified, while it is checked.
    let unpublished = there("person", Value::Null, 2);
    assert_eq!(of(&unpublished, &same), ("unknown", Some("unpublished")));
    let other = there("person", page.clone(), 2);
    assert_eq!(of(&other, &same), ("unknown", Some("other")));
    let known = there("itself", page.clone(), 2);
    assert_eq!(of(&known, &same), ("itself", None));
    assert_eq!(of(&known, &more), ("person", Some("more")));
    let older = there("itself", page, 1);
    assert_eq!(of(&older, &more), ("unknown", Some("more")));
    let first = json!({ "exists": false, "nextGoesLive": "person" });
    assert_eq!(of(&first, &more), ("person", Some("first")));
}
