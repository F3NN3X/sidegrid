//! Shared parts of the user's own: a widget of theirs names one, and what is in it is put there where the widget is read. Whoever comes
//! after that sees a widget as any other. `web/engine/piece.ts` does the same for the studio, and both are held to one file of examples.
use crate::explain;
use crate::finding::{Finding, Rule, Sink};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

pub type Pieces = BTreeMap<String, Value>;
type Object = Map<String, Value>;

/// So many shared parts are filled in in one widget. A small file could say a very large one otherwise.
const MOST: usize = 200;
/// What every element may have, and so the place of a shared part too.
const OF_ANY: [&str; 5] = ["id", "optional", "grow", "if", "drop"];
/// What the parts of an element are called that hold others.
const LISTS: [&str; 2] = ["col", "row"];
const ONES: [&str; 2] = ["as", "middle"];
/// What is drawn once for each item of a list.
const EACH: [&str; 3] = ["repeat", "table", "timeline"];

/// Why one can't be filled in, and where: `view.col[1].piece`.
struct Problem {
    pub at: String,
    pub problem: String,
    pub fix: String,
    /// It is only left over, and changes nothing.
    pub is_left_over: bool,
}

/// The widget with every shared part in it filled in, for whoever draws it. One that can't be says that it is missing.
pub fn filled_in(widget: Value, pieces: &Pieces) -> Value {
    fill(widget, pieces).0
}

/// Whether every shared part that this widget names is there and can be filled in.
pub fn is_whole(widget: &Value, pieces: &Pieces) -> bool {
    let (_, problems) = fill(widget.clone(), pieces);
    problems.iter().all(|own| own.is_left_over)
}

/// The widget to hold to the rules, when it has shared parts. What can't be filled in is said.
pub(crate) fn to_check(widget: &Value, pieces: &Pieces, sink: &mut Sink) -> Option<Value> {
    if !has_any(widget) {
        return None;
    }
    let (filled, problems) = fill(widget.clone(), pieces);
    for own in problems {
        if own.is_left_over {
            sink.warning(Rule::Names, &own.at, own.problem, own.fix);
        } else {
            sink.error(Rule::Names, &own.at, own.problem, own.fix);
        }
    }
    explain::check("Widget", &filled, sink);
    Some(filled)
}

/// Whether anything in it is a shared part.
fn has_any(widget: &Value) -> bool {
    let mut found = false;
    let mut look = widget.clone();
    each(&mut look, &mut |_, _| found = true);
    found
}

fn fill(mut widget: Value, pieces: &Pieces) -> (Value, Vec<Problem>) {
    let (mut problems, mut count) = (Vec::new(), 0);
    each(&mut widget, &mut |element, at| {
        count += 1;
        *element = placed(element, pieces, at, count > MOST, &mut problems);
    });
    (widget, problems)
}

/// Goes to every shared part that a widget names.
fn each(widget: &mut Value, found: &mut dyn FnMut(&mut Value, &str)) {
    if let Some(view) = widget.get_mut("view") {
        walk(view, "view", found);
    }
    let layouts = widget.get_mut("layouts").and_then(Value::as_object_mut);
    for (name, layout) in layouts.into_iter().flatten() {
        walk(layout, &explain::join("layouts", name), found);
    }
    if let Some(view) = widget.pointer_mut("/details/view") {
        walk(view, "details.view", found);
    }
}

fn walk(element: &mut Value, at: &str, found: &mut dyn FnMut(&mut Value, &str)) {
    if element.get("piece").is_some_and(Value::is_string) {
        // Nothing of what came is looked at again: a shared part has no other in it.
        return found(element, at);
    }
    children(element, at, &mut |child, at| walk(child, at, found));
}

fn missing() -> Value {
    json!({ "text": "Missing shared part", "style": "label" })
}

/// What stands in the place of this element.
fn placed(
    element: &Value,
    pieces: &Pieces,
    at: &str,
    is_too_many: bool,
    problems: &mut Vec<Problem>,
) -> Value {
    let mut found = |at: String, problem: String, fix: &str, is_left_over: bool| {
        let fix = fix.to_string();
        problems.push(Problem {
            at,
            problem,
            fix,
            is_left_over,
        });
    };
    let id = element["piece"].as_str().unwrap_or_default();
    let of_piece = format!("{at}.piece");
    let mut say = |at: String, problem: String, fix: &str| found(at, problem, fix, false);
    if is_too_many {
        let problem = format!("more than {MOST} shared parts in one widget");
        say(of_piece, problem, "use fewer of them");
        return missing();
    }
    let Some(piece) = pieces.get(id) else {
        let problem = format!("there is no shared part called \"{id}\"");
        say(of_piece, problem, "choose another one, or remove it");
        return missing();
    };
    let given = element.get("with").and_then(Value::as_object);
    let mut takes = Vec::new();
    for take in list(piece, "takes") {
        let id = take["id"].as_str().unwrap_or_default();
        let own = given
            .and_then(|given| given.get(id))
            .and_then(Value::as_str);
        let Some(is) = own.or_else(|| take["default"].as_str()) else {
            let problem =
                format!("the shared part needs \"{id}\", and has nothing of its own for it");
            say(format!("{at}.with"), problem, "say what it is here");
            return missing();
        };
        takes.push(Taken {
            id,
            is_text: take["type"] == "text",
            is,
        });
    }
    for id in given.into_iter().flat_map(Object::keys) {
        if !takes.iter().any(|take| take.id == id) {
            // The shared part can have had it before. Refused, no widget with it could be saved any more.
            let problem = format!("the shared part takes nothing called \"{id}\"");
            let at = explain::join(&format!("{at}.with"), id);
            found(at, problem, "remove it", true);
        }
    }
    let mut say = |at: String, problem: String, fix: &str| found(at, problem, fix, false);
    let mut view = piece["view"].clone();
    let mut has_other = false;
    walk(&mut view, "", &mut |other, _| {
        *other = missing();
        has_other = true;
    });
    if has_other {
        let problem = format!("the shared part \"{id}\" has another one in it");
        say(of_piece, problem, "put what is in that one there instead");
    }
    put(&mut view, &takes);
    let own = element.as_object().into_iter().flatten();
    let own: Object = own
        .filter(|(key, _)| OF_ANY.contains(&key.as_str()))
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();
    if own.is_empty() {
        return view;
    }
    let mut around = Object::from_iter([("col".to_string(), Value::Array(vec![view]))]);
    around.extend(own);
    Value::Object(around)
}

fn list<'a>(of: &'a Value, key: &str) -> impl Iterator<Item = &'a Value> + use<'a> {
    of.get(key).and_then(Value::as_array).into_iter().flatten()
}

/// What stands for `take.` and this id here.
struct Taken<'a> {
    id: &'a str,
    is_text: bool,
    is: &'a str,
}

fn put(value: &mut Value, takes: &[Taken<'_>]) {
    match value {
        Value::String(text) => {
            if text.contains("take.") {
                *text = written(text, takes);
            }
        }
        Value::Array(all) => all.iter_mut().for_each(|one| put(one, takes)),
        Value::Object(map) => map.values_mut().for_each(|one| put(one, takes)),
        _ => {}
    }
}

/// The text with what the takes are. They count where the name of a value stands: as the whole text, or in braces. A text take only as the
/// whole of what is in braces: nothing can be said of how words are written.
fn written(text: &str, takes: &[Taken<'_>]) -> String {
    let is_name = !text.contains(char::is_whitespace) && !text.contains('{');
    let mut new = String::with_capacity(text.len());
    let (mut rest, mut depth) = (text, 0_usize);
    while let Some(next) = rest.chars().next() {
        let is_start = match depth {
            0 => is_name && matches!(new.as_str(), "" | "!"),
            _ => new.ends_with('{') || new.ends_with(" of "),
        };
        let found = rest.strip_prefix("take.").filter(|_| is_start);
        let found = found.and_then(|after| {
            let is_of_id = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
            let end = after.find(|c| !is_of_id(c)).unwrap_or(after.len());
            let take = takes.iter().find(|take| take.id == &after[..end])?;
            Some((take, &after[end..]))
        });
        match found {
            Some((take, after)) if !take.is_text => {
                new.push_str(take.is);
                rest = after;
                continue;
            }
            Some((take, after)) if new.ends_with('{') && after.starts_with('}') => {
                new.pop();
                new.push_str(take.is);
                depth -= 1;
                rest = &after[1..];
                continue;
            }
            _ => {}
        }
        match next {
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            _ => {}
        }
        new.push(next);
        rest = &rest[next.len_utf8()..];
    }
    new
}

/// What is wrong with a shared part itself. `check` holds it to what any widget is: as one that uses it and says nothing, with something
/// made up for what each widget has to say itself, once with each kind of value.
pub(crate) fn check(piece: &Value, sink: &mut Sink, check: &mut dyn FnMut(&Value, &mut Sink)) {
    let mut seen = Vec::new();
    for (i, take) in list(piece, "takes").enumerate() {
        let id = take["id"].as_str().unwrap_or_default();
        if seen.contains(&id) {
            sink.error(
                Rule::Names,
                &format!("takes[{i}].id"),
                format!("\"{id}\" is there twice"),
                "give each its own id",
            );
        }
        seen.push(id);
    }
    let before = sink.findings.len();
    let mut view = piece["view"].clone();
    walk(&mut view, "view", &mut |_, at| {
        sink.error(
            Rule::Inside,
            &format!("{at}.piece"),
            "a shared part can't have another one in it",
            "put what is in that one here instead",
        );
    });
    named(&piece["view"], "view", sink);
    let mut texts = Vec::new();
    texts_of(&piece["view"], &mut texts);
    for id in seen {
        if !texts.iter().any(|text| names(text, id)) {
            sink.warning(
                Rule::Meaning,
                "takes",
                format!("\"{id}\" is never used"),
                format!("read it as take.{id}, or remove it"),
            );
        }
    }
    if sink.findings[before..].iter().any(is_error) {
        return;
    }
    let pieces = Pieces::from([("itself".to_string(), piece.clone())]);
    let mut kept: Option<Vec<Finding>> = None;
    for at in 0..VALUES.len() {
        let element = json!({ "piece": "itself", "with": made_up(piece, at) });
        let view = placed(&element, &pieces, "view", false, &mut Vec::new());
        let alone = json!({ "format": 1, "title": piece["title"], "view": view });
        // A list of its own each time: one takes only so many, and what it left out would be missing in the next.
        let mut said = Sink::new(sink.file.clone());
        check(&alone, &mut said);
        sink.capped |= said.capped;
        kept = Some(match kept {
            None => said.findings,
            Some(mut kept) => {
                kept.retain(|own| said.findings.iter().any(|other| is_same(own, other)));
                kept
            }
        });
    }
    let kept = kept.into_iter().flatten();
    for own in kept.filter(|own| !is_of_an_item(piece, own)) {
        sink.add(own.level, own.rule, &own.at, own.problem, own.fix);
    }
}

/// What stands for a value that each widget has to say: one of each kind. What is wrong with the shared part itself is wrong with all of
/// them, and what is wrong with only some comes from those.
const VALUES: [&str; 5] = [
    "cpu.load",
    "media.title",
    "media.playing",
    "media.cover",
    "drives",
];
/// For one that something is drawn for each item of: what is inside that is looked at only with a list.
const VALUES_OF_MANY: [&str; 2] = ["drives", "pc.sensors"];
/// The same for a text, which can be a name of something too.
const TEXTS: [&str; 5] = ["Text", "cpu", "1", "", "Another text"];

fn made_up(piece: &Value, at: usize) -> Object {
    let mut many = Vec::new();
    lists_of(&piece["view"], &mut many);
    let all = list(piece, "takes").filter(|take| !take["default"].is_string());
    let one = |take: &Value| {
        let id = take["id"].as_str()?;
        let is = if take["type"] == "text" {
            TEXTS[at]
        } else if many.iter().any(|text| names(text, id)) {
            VALUES_OF_MANY[at % VALUES_OF_MANY.len()]
        } else {
            VALUES[at]
        };
        Some((id.to_string(), Value::from(is)))
    };
    all.filter_map(one).collect()
}

/// The lists that something is drawn for each item of.
fn lists_of<'a>(value: &'a Value, all: &mut Vec<&'a str>) {
    match value {
        Value::Array(list) => list.iter().for_each(|one| lists_of(one, all)),
        Value::Object(map) => {
            let own = EACH.iter().filter_map(|key| map.get(*key)?.as_str());
            all.extend(own);
            map.values().for_each(|one| lists_of(one, all));
        }
        _ => {}
    }
}

fn is_same(one: &Finding, other: &Finding) -> bool {
    (one.level, one.rule, &one.at, &one.problem)
        == (other.level, other.rule, &other.at, &other.problem)
}

/// Whether it is about a field of an item of a list that each widget has to say. Nobody knows here which fields those have.
fn is_of_an_item(piece: &Value, found: &Finding) -> bool {
    let takes: Vec<&str> = list(piece, "takes")
        .filter(|take| !take["default"].is_string())
        .filter_map(|take| take["id"].as_str())
        .collect();
    let reads = |value: &Value| {
        let text = value.as_str().unwrap_or_default();
        takes.iter().any(|id| names(text, id))
    };
    let mut now = piece;
    let steps = found.at.split(['.', '[', ']']);
    for step in steps.filter(|step| !step.is_empty()) {
        if EACH.iter().any(|key| reads(&now[key])) {
            return found.problem.contains("item.");
        }
        now = match step.parse::<usize>() {
            Ok(i) if now.is_array() => &now[i],
            _ => &now[step],
        };
    }
    false
}

/// Whether this text reads the take with this id.
fn names(text: &str, id: &str) -> bool {
    let mut after = text.split("take.").skip(1);
    after.any(|after| {
        let rest = after.strip_prefix(id);
        rest.is_some_and(|rest| !rest.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '-'))
    })
}

fn is_error(finding: &Finding) -> bool {
    finding.level == crate::finding::Level::Error
}

/// Two of the same in one widget would have the same names.
fn named(element: &Value, at: &str, sink: &mut Sink) {
    let mut copy = element.clone();
    for key in ["id", "optional"] {
        if element.get(key).is_some_and(Value::is_string) {
            sink.error(
                Rule::Inside,
                &format!("{at}.{key}"),
                format!("\"{key}\" can't be used in a shared part"),
                "remove it: the place where it is used can have one",
            );
        }
    }
    children(&mut copy, at, &mut |child, at| named(child, at, sink));
}

fn children(element: &mut Value, at: &str, found: &mut dyn FnMut(&mut Value, &str)) {
    for key in LISTS {
        let all = element.get_mut(key).and_then(Value::as_array_mut);
        for (i, child) in all.into_iter().flatten().enumerate() {
            found(child, &format!("{at}.{key}[{i}]"));
        }
    }
    for key in ONES {
        if let Some(child) = element.get_mut(key).filter(|child| child.is_object()) {
            found(child, &format!("{at}.{key}"));
        }
    }
    let columns = element.get_mut("columns").and_then(Value::as_array_mut);
    for (i, column) in columns.into_iter().flatten().enumerate() {
        if let Some(cell) = column.get_mut("cell") {
            found(cell, &format!("{at}.columns[{i}].cell"));
        }
    }
}

fn texts_of<'a>(value: &'a Value, all: &mut Vec<&'a str>) {
    match value {
        Value::String(text) => all.push(text),
        Value::Array(list) => list.iter().for_each(|one| texts_of(one, all)),
        Value::Object(map) => map.values().for_each(|one| texts_of(one, all)),
        _ => {}
    }
}
