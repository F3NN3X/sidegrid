//! What scenes.json says that the schema cannot: that what each step does is there, that it is something only Sidegrid does and no
//! widget, and that a scene comes to an end.
use super::{Ctx, items, text, unique};
use crate::explain::join;
use crate::finding::{Rule, Sink};
use crate::foreign::{
    ARRANGE_MONITORS, BACK_SCENE, SET_WALLPAPER, START_GAME, STOP_SCENE, not_by_itself,
};
use crate::names::{Slot, slots};
use crate::screen::Scene;
use crate::used::Used;
use crate::widget::{self, RUN};
use serde_json::Value;

/// The command that starts a program of the user's list.
const START: &str = "programs.start";
/// All that a scene waits together, in seconds.
const MOST_WAIT: f64 = 300.0;

pub(super) fn check(doc: &Value, ctx: &Ctx<'_>, sink: &mut Sink) {
    let mut ids = Vec::new();
    for (i, scene) in items(doc.get("scenes")).iter().enumerate() {
        let at = format!("scenes[{i}]");
        ids.push((join(&at, "id"), text(scene, "id").to_string()));
        one(scene, &at, ctx, sink);
    }
    unique("scene", &ids, sink);
}

fn one(scene: &Value, at: &str, ctx: &Ctx<'_>, sink: &mut Sink) {
    let steps = items(scene.get("steps"));
    let waits = steps.iter().filter_map(|step| step.get("wait")?.as_f64());
    if waits.sum::<f64>() > MOST_WAIT {
        sink.error(
            Rule::Meaning,
            &join(at, "steps"),
            format!("the steps wait more than {MOST_WAIT} seconds together"),
            "let some of them wait less",
        );
    }
    if let Some(when) = scene.get("when") {
        let (at, mut used) = (join(at, "when"), Used::default());
        widget::rule_condition(when, ctx.scope, ctx.scene, &at, &mut used, sink);
        if counts_down(when) {
            sink.error(
                Rule::Meaning,
                &at,
                "each screen has a countdown of its own, so a scene can't begin by one",
                "ask for another value",
            );
        }
    }
    // Which screen a display shows then isn't known here, so whether that has the page isn't wrong or right.
    let pages = steps.iter().map(|step| text(&step["do"], "page"));
    let around = Scene::new(ctx.scene.around, pages.map(str::to_string).collect());
    for (i, step) in steps.iter().enumerate() {
        let at = format!("{}[{i}].do", join(at, "steps"));
        let action = &step["do"];
        let begins = scene.get("when").is_some();
        let not = not_here(action).or_else(|| not_by_itself(action).filter(|_| begins));
        if let Some((problem, fix)) = not {
            sink.error(Rule::Meaning, &at, problem, fix);
            continue;
        }
        widget::action(action, ctx.scope, &around, &at, &mut Used::default(), sink);
    }
}

/// Whether a condition asks for a countdown, however deep.
fn counts_down(when: &Value) -> bool {
    let is_one = |name: &str| name.trim_start_matches('!').starts_with("countdown.");
    match when {
        Value::String(name) => is_one(name),
        Value::Object(parts) => {
            let groups = ["all", "any"].iter().filter_map(|key| parts.get(*key));
            let mut groups = groups.flat_map(|all| items(Some(all)));
            // What it is held against can be a value too.
            let bounds = ["above", "below"].iter().filter_map(|key| parts.get(*key));
            let mut own = parts.get("value").into_iter().chain(bounds);
            groups.any(counts_down) || own.any(|own| counts_down_in(own, is_one))
        }
        _ => false,
    }
}

fn counts_down_in(own: &Value, is_one: impl Fn(&str) -> bool) -> bool {
    let name = own.get("value").unwrap_or(own);
    name.as_str().is_some_and(is_one)
}

/// Why it is nothing that a scene can do.
fn not_here(action: &Value) -> Option<(&'static str, &'static str)> {
    if action.get("keys").is_some() {
        return Some((
            "a scene cannot open more buttons",
            "use the action of one of those buttons",
        ));
    }
    if action.get("remember").is_some() {
        return Some(("only a widget remembers something", "take this step away"));
    }
    if action.get("full").is_some() {
        return Some((
            "a scene is on no card that can fill the display",
            "take this step away",
        ));
    }
    if action["do"] == RUN {
        return Some((
            "a scene cannot run another scene",
            "add the steps of the other scene here",
        ));
    }
    if action["do"] == STOP_SCENE {
        return Some(("a scene cannot stop another scene", "take this step away"));
    }
    if action["do"] == BACK_SCENE {
        return Some((
            "a scene cannot put back what another scene changed",
            "take this step away",
        ));
    }
    let starts = [START, START_GAME].iter().any(|name| action["do"] == *name);
    let named_there = action["with"].as_object().into_iter().flatten();
    let mut named_there = named_there.filter_map(|(_, value)| value.as_str());
    if starts && named_there.any(|text| text.contains('{')) {
        return Some((
            "a scene names the program or the game outright",
            "choose it instead of a value",
        ));
    }
    let picture = action["with"]["picture"].as_str().unwrap_or_default();
    if action["do"] == SET_WALLPAPER && (!picture.starts_with("mine/") || picture.contains('{')) {
        return Some((
            "a scene sets a picture of your library as the wallpaper",
            "write its name after mine/, as in mine/harbour.jpg",
        ));
    }
    let arrangement = action["with"]["arrangement"].as_str().unwrap_or_default();
    if action["do"] == ARRANGE_MONITORS && arrangement.contains('{') {
        return Some((
            "a scene names the arrangement of the monitors outright",
            "choose it instead of a value",
        ));
    }
    if ["page", "screen"]
        .iter()
        .any(|key| text(action, key).contains('{'))
    {
        return Some((
            "a scene names the page or the screen outright",
            "write its name without braces",
        ));
    }
    let with = action.get("with").and_then(Value::as_object);
    let mut with = with.into_iter().flatten();
    let is_wrong = |value: &Value| {
        value
            .as_str()
            .is_some_and(|t| t.contains('{') && named(t).is_none())
    };
    with.any(|(_, value)| is_wrong(value)).then_some((
        "in a scene a value stands alone, without text around it",
        "write only the value's name in braces",
    ))
}

/// The value that a text is as a whole, as `{obs.scene}` is one.
fn named(text: &str) -> Option<String> {
    let all = slots(text).ok()?;
    match all.as_slice() {
        [Slot::Value { name, .. }] if text == format!("{{{name}}}") => Some(name.clone()),
        _ => None,
    }
}
