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
    /// By what Themely says of the package, and what this version may do by the checks here. Only what is certain is said to be so: Themely's
    /// own checker decides, and it says the same as this one only when it is the same one. That a person looks at it is never certain:
    /// Themely doesn't say whom it trusts, and what a trusted author sends can go live by itself, also after it waited.
    pub(super) fn of(own: &Value, now: &[Access], checks: u32) -> Self {
        let signed = &own["signed"];
        let is_same = own["checksVersion"] == checks;
        let is_first = signed.is_null();
        let is_public = !own["productUrl"].is_null();
        let none = Vec::new;
        let (goes, because, more) =
            match (own["nextGoesLive"].as_str(), changed(&signed["may"], now)) {
                // Whatever nobody rejected has a number, so there was one, and nobody has it any more.
                _ if is_first && !own["highest"].is_null() => ("unknown", Some("pulled"), none()),
                // Nobody gets either of them before its author publishes the page, which can be before the checks are over.
                _ if is_first && !is_public => ("unknown", Some("first"), none()),
                _ if !is_public => ("unknown", Some("unpublished"), none()),
                _ if is_first => ("unknown", Some("other"), none()),
                (Some("person"), _) => ("unknown", Some("other"), none()),
                (Some("itself"), Some(changed)) if !changed.new.is_empty() => {
                    ("unknown", Some("more"), changed.new)
                }
                (Some("itself"), Some(changed)) if changed.is_reworded => {
                    ("unknown", is_same.then_some("reworded"), none())
                }
                (Some("itself"), Some(_)) if is_same => ("itself", None, none()),
                _ => ("unknown", None, none()),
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
fn nothing_is_promised_that_is_not_certain() {
    let one = |id: &str| Access {
        id: id.into(),
        title: id.into(),
        detail: id.into(),
    };
    let (code, host) = (one("code"), one("host:x"));
    // `checks`: of the checker that Themely has now.
    let there = |next: &str, page: Value, checks: Value| {
        json!({
            "exists": true, "nextGoesLive": next, "productUrl": page, "highest": "1.0.0", "checksVersion": checks,
            "signed": { "version": "1.0.0", "checksVersion": 1, "may": [code] },
        })
    };
    let of = |there: &Value, now: &[Access]| {
        let comes = Comes::of(there, now, 2);
        (comes.goes, comes.because)
    };
    let page = json!("https://themely.dev/product/x");
    let same = [code.clone()];
    let more = [code.clone(), host];
    let worded = [Access {
        detail: "in other words".into(),
        ..code.clone()
    }];
    // Its page can be published while it is checked. A trusted author's goes live by itself, and nobody gets it either.
    let unpublished = there("person", Value::Null, json!(2));
    assert_eq!(of(&unpublished, &same), ("unknown", Some("unpublished")));
    let trusted = there("itself", Value::Null, json!(2));
    assert_eq!(of(&trusted, &more), ("unknown", Some("unpublished")));
    let other = there("person", page.clone(), json!(2));
    assert_eq!(of(&other, &same), ("unknown", Some("other")));
    let known = there("itself", page.clone(), json!(2));
    assert_eq!(of(&known, &same), ("itself", None));
    // Themely says what comes of one that may do the same. Whether its author is trusted with more it doesn't say.
    assert_eq!(of(&known, &more), ("unknown", Some("more")));
    assert_eq!(of(&known, &worded), ("unknown", Some("reworded")));
    // Another checker can find something else in it, and so can one that nobody knows.
    for checks in [json!(1), json!(3), Value::Null] {
        let another = there("itself", page.clone(), checks);
        assert_eq!(of(&another, &same), ("unknown", None));
        assert_eq!(of(&another, &more), ("unknown", Some("more")));
        assert_eq!(of(&another, &worded), ("unknown", None));
    }
    for next in ["person", "itself"] {
        let first = json!({ "exists": false, "nextGoesLive": next });
        assert_eq!(of(&first, &more), ("unknown", Some("first")));
    }
    // All of its versions were withdrawn, or none ever was right.
    let mut pulled = there("person", page, json!(2));
    pulled["signed"] = Value::Null;
    assert_eq!(of(&pulled, &same), ("unknown", Some("pulled")));
    pulled["highest"] = Value::Null;
    assert_eq!(of(&pulled, &same), ("unknown", Some("other")));
}
