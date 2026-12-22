//! What alerts.json says that the schema cannot: that an alert is about a value or a notification and not both, that what it asks
//! about is there, and what its words may name.
use super::{Ctx, items, repeats, screens, text, unique};
use crate::explain::{join, suggest};
use crate::finding::{Level, Rule, Sink};
use crate::used::Used;
use crate::widget;
use serde_json::Value;

pub(super) fn check(doc: &Value, ctx: &Ctx<'_>, used: &mut Used, sink: &mut Sink) {
    if let Some(quiet) = doc.get("quiet")
        && text(quiet, "from") == text(quiet, "to")
        && quiet.get("from").is_some()
    {
        sink.error(
            Rule::Meaning,
            "quiet",
            "the quiet hours start and end at the same time, and last no time at all",
            "make \"to\" another time than \"from\"",
        );
    }
    let mut ids = Vec::new();
    for (i, alert) in items(doc.get("alerts")).iter().enumerate() {
        let at = format!("alerts[{i}]");
        ids.push((join(&at, "id"), text(alert, "id").to_string()));
        one(alert, &at, ctx, used, sink);
    }
    unique("alert", &ids, sink);
}

fn one(alert: &Value, at: &str, ctx: &Ctx<'_>, used: &mut Used, sink: &mut Sink) {
    let has = |key: &str| alert.get(key).is_some();
    match (has("when"), has("notice")) {
        (true, true) => sink.error(
            Rule::Meaning,
            at,
            "it has both \"when\" and \"notice\"",
            "an alert is about a value or about a notification: keep one of them",
        ),
        (false, false) => sink.error(
            Rule::Complete,
            at,
            "it needs \"when\" or \"notice\"",
            "add one of them: \"when\" for a value, \"notice\" for a Windows notification",
        ),
        _ => {}
    }
    if has("until") && !has("when") {
        sink.error(
            Rule::Meaning,
            &join(at, "until"),
            "\"until\" says when an alert about a value is over, and this one has no \"when\"",
            "remove \"until\"",
        );
    }
    let mut shown = Vec::new();
    for (i, screen) in items(alert.get("screens")).iter().enumerate() {
        let here = format!("{}[{i}]", join(at, "screens"));
        if let Some(name) = screen.as_str() {
            shown.push((here.clone(), name.to_string()));
            screens::find(ctx.root, name, &here, Level::Warning, sink);
        }
    }
    repeats("list of screens", &shown, sink);
    for key in ["when", "until"] {
        if let Some(condition) = alert.get(key) {
            widget::alert_condition(condition, ctx.scope, ctx.scene, &join(at, key), used, sink);
        }
    }
    if let Some(go) = alert.get("go") {
        page(alert, go, &join(at, "go"), ctx, sink);
    }
    if let Some(words) = alert
        .get("text")
        .and_then(Value::as_str)
        .filter(|t| t.contains('{'))
    {
        widget::alert_template(
            words,
            has("notice"),
            ctx.scope,
            ctx.scene,
            &join(at, "text"),
            used,
            sink,
        );
    }
}

/// The page an alert opens has to be on the screen it names, or on one of the screens the alert is for.
fn page(alert: &Value, go: &Value, at: &str, ctx: &Ctx<'_>, sink: &mut Sink) {
    let named: Vec<(&str, String)> = match go.get("screen").and_then(Value::as_str) {
        Some(name) => vec![(name, join(at, "screen"))],
        // Which screens there are is not known here, so an alert for all of them is not looked into.
        None => items(alert.get("screens"))
            .iter()
            .filter_map(Value::as_str)
            .map(|name| (name, at.to_string()))
            .collect(),
    };
    let wanted = text(go, "page");
    let count = named.len();
    let mut found: Vec<Value> = Vec::new();
    // A screen of the alert's own list that isn't there has been said, where the list is.
    let own = go.get("screen").is_some();
    let mut said = Sink::new("");
    for (name, here) in &named {
        let to = if own { &mut *sink } else { &mut said };
        found.extend(screens::find(ctx.root, name, here, Level::Warning, to));
    }
    let all: Vec<&str> = found.iter().flat_map(screens::pages).collect();
    if count > 0 && found.len() == count && !all.contains(&wanted) {
        sink.error(
            Rule::Names,
            &join(at, "page"),
            format!("no screen it's for has a page called \"{wanted}\""),
            suggest(wanted, &all),
        );
    }
}
