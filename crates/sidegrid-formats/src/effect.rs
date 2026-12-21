//! What an effect does when it is run: in the script helper, against a stand-in for `fx` and `g` that counts what it draws.
use crate::explain::suggest;
use crate::finding::{Rule, Sink};
use serde_json::{Map, Value, json};
use sidegrid_scripts::{Extras, Helper, Limits, Script, Trouble};
use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

/// What the stand-in does after the effect is loaded: its harness, in the same module.
const HARNESS: &str = include_str!("effect.js");
const GUARD: &str = include_str!("effect_guard.js");
const EVENTS: [&str; 6] = ["arrive", "state", "change", "page", "alert", "touch"];
const DRAWING_CALLS: [&str; 7] = [
    "rect", "circle", "ellipse", "path", "curve", "image", "inside",
];
/// Frames run, which is three seconds at 30 a second.
const FRAMES: usize = 90;
/// More than this drawn at once is slow on a weak PC.
const MOST_THINGS: u64 = 150;
/// Changes between light and dark in one second: two of them are a flash, and three flashes are the most.
const MOST_CHANGES: usize = 6;

/// `colours` are the names an effect may draw in, with the colour each has in the theme's standard palette. `pictures` are the
/// files of the theme's `images/` folder. `options` are what the theme's options start at.
pub fn check(
    source: &str,
    colours: &BTreeMap<String, String>,
    options: &Map<String, Value>,
    pictures: &BTreeSet<String>,
    helper: &Helper,
    sink: &mut Sink,
) {
    let source = source.trim_start_matches('\u{feff}');
    // The engine's own loader says whether there is a default export and whether it is a function.
    match Script::load(source, Limits::default(), helper) {
        Ok(script) if script.exports().iter().any(|(n, f)| n == "default" && *f) => {}
        Ok(_) => {
            sink.error(
                Rule::Complete,
                "",
                "the effect exports no function by default",
                "write export default fx => { ... }",
            );
            return;
        }
        Err(why) => {
            sink.error(
                Rule::Stop,
                "",
                format!("the effect does not load: {why}"),
                "fix it where it says; it is an ES module with no imports",
            );
            return;
        }
    }
    // The effect is a module of its own, and the harness that runs it another: they share no scope. A third runs first and keeps
    // what the harness needs of the built-ins.
    let mut script = match Script::load_with(
        HARNESS,
        &[("guard.js", GUARD), ("effect.js", source)],
        // Only for an effect that never ends: how fast it is depends on the PC, and is for the page to measure.
        Limits {
            time: Duration::from_secs(15),
            ..Limits::default()
        },
        helper,
    ) {
        Ok(script) => script,
        Err(why) => {
            sink.error(
                Rule::Stop,
                "",
                format!("the effect does not load: {why}"),
                "fix it where it says; it is an ES module with no imports",
            );
            return;
        }
    };
    let luma = |color: &str| {
        let [r, g, b] = [1, 3, 5].map(|i| {
            color
                .get(i..i + 2)
                .and_then(|h| u8::from_str_radix(h, 16).ok())
                .map_or(0.0, |v| f64::from(v) / 255.0)
        });
        0.2126 * r + 0.7152 * g + 0.0722 * b
    };
    let lights: Map<String, Value> = colours
        .iter()
        .map(|(name, color)| (name.clone(), json!(luma(color))))
        .collect();
    let plan = json!({
        "frames": FRAMES,
                "luma": lights,
        "card": colours.get("card").map_or(0.0, |c| luma(c)),
        "options": options,
        "events": EVENTS.iter().map(|e| (e.to_string(), Value::Bool(true))).collect::<Map<String, Value>>(),
    });
    let mut refuse =
        |_: &str, _: &Value| Err(Trouble::Refused("an effect asks for nothing".into()));
    let outcome = match script.call("sidegridTrial", &plan, &Extras::default(), &mut refuse) {
        Ok(outcome) => outcome.value,
        Err(why) => {
            sink.error(
                Rule::Stop,
                "",
                format!("the effect is stopped: {why}"),
                "fix it where it says; it only has fx and g",
            );
            return;
        }
    };
    // What the harness says is a text it wrote itself.
    let Some(outcome) = outcome
        .as_str()
        .and_then(|t| serde_json::from_str::<Value>(t).ok())
    else {
        sink.error(
            Rule::Stop,
            "",
            "the effect was run, and what came back could not be read",
            "the effect may have broken what checks it: keep to fx and g",
        );
        return;
    };
    report(&outcome, pictures, sink);
}

fn numbers(value: &Value) -> Vec<f64> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_f64)
        .collect()
}

fn mean(of: &[f64]) -> f64 {
    of.iter().sum::<f64>() / of.len().max(1) as f64
}

/// What the stand-in counted, as findings.
fn report(outcome: &Value, pictures: &BTreeSet<String>, sink: &mut Sink) {
    for problem in outcome["problems"].as_array().into_iter().flatten() {
        let name = problem["name"].as_str().unwrap_or_default();
        let at = match problem["line"].as_u64() {
            Some(line) if line > 0 => format!("line {line}"),
            _ => String::new(),
        };
        let (problem, fix) = match problem["kind"].as_str() {
            Some("call") => (
                format!("{name} is not a drawing call"),
                suggest(name.trim_start_matches("g."), &DRAWING_CALLS),
            ),
            _ => (
                format!("there is no event called \"{name}\""),
                suggest(name, &EVENTS),
            ),
        };
        sink.error(Rule::Format, &at, problem, fix);
    }
    for colour in outcome["written"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
    {
        sink.warning(
            Rule::Roles,
            "",
            format!("the colour \"{colour}\" is not a role or one of the theme's own colors"),
            "use a role name, or a name of your own that starts with my- and is under colors",
        );
    }
    for name in outcome["images"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
    {
        if !pictures.contains(name) {
            sink.error(
                Rule::Complete,
                "",
                format!("images/{name} is not in the theme's folder"),
                "add the file, or name another one in images/",
            );
        }
    }
    let drawn = numbers(&outcome["drawn"]);
    let most = drawn.iter().copied().fold(0.0, f64::max) as u64;
    if most > MOST_THINGS {
        sink.warning(
            Rule::Fast,
            "",
            format!("up to {most} things are drawn at once, and about {MOST_THINGS} is what a weak PC keeps up with"),
            "draw fewer, and remove what has faded",
        );
    } else if drawn.len() == FRAMES {
        let (before, after) = (mean(&drawn[45..60]), mean(&drawn[75..90]));
        if after > 30.0 && after > before * 1.5 {
            sink.warning(
                Rule::Fast,
                "",
                format!("what is drawn keeps growing: {before:.0} things at 1.5 seconds, {after:.0} at 2.5"),
                "keep lists short: remove what has faded",
            );
        }
    }
    let changes = outcome["flips"].as_u64().unwrap_or(0) as usize;
    if changes > MOST_CHANGES {
        sink.error(
            Rule::Flash,
            "",
            format!("a quarter of the picture or more turns between light and dark {changes} times in a second, and at most {MOST_CHANGES} (three flashes) is allowed"),
            "fade it, or change a smaller part of the screen",
        );
    }
}
