//! What alerts.json says that the schema cannot: that an alert is about a value or a notification and not both, that what it asks
//! about is there, and what its words may name.
use super::{Ctx, items, repeats, screens, text, unique};
use crate::explain::{join, suggest};
use crate::finding::{Level, Rule, Sink};
use crate::names::Scope;
use crate::screen::Scene;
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
    asks(alert, at, (ctx.scope, ctx.scene), used, sink);
    let mut shown = Vec::new();
    for (i, screen) in items(alert.get("screens")).iter().enumerate() {
        let here = format!("{}[{i}]", join(at, "screens"));
        if let Some(name) = screen.as_str() {
            shown.push((here.clone(), name.to_string()));
            screens::find(ctx.root, name, &here, Level::Warning, sink);
        }
    }
    repeats("list of screens", &shown, sink);
    if let Some(go) = alert.get("go") {
        page(alert, go, &join(at, "go"), ctx, sink);
    }
}

/// Those that go with a screen of a package. They can name no other screen, and only its pages.
pub(crate) fn with_screen(
    alerts: &[Value],
    (scope, scene): (&Scope<'_>, &Scene<'_>),
    used: &mut Used,
    sink: &mut Sink,
) {
    let mut ids = Vec::new();
    for (i, alert) in alerts.iter().enumerate() {
        let at = format!("alerts[{i}]");
        ids.push((join(&at, "id"), text(alert, "id").to_string()));
        asks(alert, &at, (scope, scene), used, sink);
        let named = items(alert.get("screens")).iter().enumerate();
        let named = named.map(|(i, name)| (format!("{at}.screens[{i}]"), name));
        let go = alert.get("go");
        let to = go.and_then(|go| go.get("screen"));
        let named = named.chain(to.map(|name| (format!("{at}.go.screen"), name)));
        for (here, name) in named.filter_map(|(at, name)| Some((at, name.as_str()?))) {
            if let Err((problem, fix)) = scene.screen(name) {
                sink.error(Rule::Names, &here, problem, fix);
            }
        }
        if let Some(go) = go
            && let Err((problem, fix)) = scene.page(text(go, "page"))
        {
            sink.error(Rule::Names, &format!("{at}.go.page"), problem, fix);
        }
    }
    unique("alert", &ids, sink);
}

/// What it asks about, and what it says.
fn asks(
    alert: &Value,
    at: &str,
    (scope, scene): (&Scope<'_>, &Scene<'_>),
    used: &mut Used,
    sink: &mut Sink,
) {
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
    for key in ["when", "until"] {
        if let Some(condition) = alert.get(key) {
            widget::alert_condition(condition, scope, scene, &join(at, key), used, sink);
        }
    }
    if let Some(words) = alert
        .get("text")
        .and_then(Value::as_str)
        .filter(|t| t.contains('{'))
    {
        widget::alert_template(
            words,
            has("notice"),
            scope,
            scene,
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
