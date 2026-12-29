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

/// As `WireSent`.
pub(super) fn told_of(id: &str, own: &Own) -> Option<Value> {
    let last = own.last.as_ref()?;
    let mut told = json!({
        "id": id, "title": own.title, "version": last.version, "at": last.at, "state": last.state,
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
    Some(told)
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

/// What happens to it after the checks: `goes`, `because` and `more` of `WireSendLook`. Only what is certain is said to be so.
pub(super) fn outcome(
    own: &Value,
    now: &[Access],
) -> (&'static str, Option<&'static str>, Vec<Access>) {
    let signed = &own["signed"];
    if own["exists"] == false || (signed.is_null() && own["nextGoesLive"] == "person") {
        return ("person", Some("first"), Vec::new());
    }
    match (own["nextGoesLive"].as_str(), changed(&signed["may"], now)) {
        (Some("person"), _) if own["productUrl"].is_null() => {
            ("person", Some("unpublished"), Vec::new())
        }
        (Some("person"), _) => ("person", Some("other"), Vec::new()),
        (Some("itself"), Some(changed)) if !changed.new.is_empty() => {
            ("person", Some("more"), changed.new)
        }
        // The words can be another version's of the checker, and Themely's own are the same as before then.
        (Some("itself"), Some(changed)) if !changed.is_reworded => ("itself", None, Vec::new()),
        _ => ("unknown", None, Vec::new()),
    }
}

/// What Themely may call a submission.
pub(super) fn is_name(name: &str) -> bool {
    let is_one = |b: u8| b.is_ascii_alphanumeric() || b == b'-';
    (1..=80).contains(&name.len()) && name.bytes().all(is_one)
}
