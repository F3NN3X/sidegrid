//! Turns what the schema validator says into findings a person can act on.
use crate::bundle;
use crate::finding::{Rule, Sink};
use crate::names::{closest, list, nearest};
use jsonschema::error::{ValidationError, ValidationErrorKind};
use jsonschema::paths::{Location, LocationSegment};
use serde_json::Value;

/// A readable path: `view.col[1].row[0]`.
pub fn readable(location: &Location) -> String {
    let mut path = String::new();
    for segment in location {
        match segment {
            LocationSegment::Property(key) => {
                if !path.is_empty() {
                    path.push('.');
                }
                path.push_str(&key);
            }
            LocationSegment::Index(i) => path.push_str(&format!("[{i}]")),
        }
    }
    path
}

pub fn join(at: &str, key: &str) -> String {
    if at.is_empty() {
        key.to_string()
    } else {
        format!("{at}.{key}")
    }
}

/// The keys whose text is a name people read: a line break is not part of one.
const NAMES: [&str; 9] = [
    "title", "label", "about", "hint", "name", "idle", "detail", "button", "letters",
];

/// Characters that turn text round, so what is read is not what is there.
pub(crate) fn turns_text(c: char) -> bool {
    matches!(c, '\u{ad}'
            | '\u{61c}'
            | '\u{200b}'..='\u{200f}'
            | '\u{2028}'..='\u{202e}'
            | '\u{2066}'..='\u{2069}'
            | '\u{feff}')
}

/// Every string of the file, held to this: no control characters and no text-direction characters. Titles and the like are
/// shown to the user by the app, and a package is not trusted to make them say something else than what they hold.
fn odd_characters(value: &Value, at: &str, key: &str, depth: usize, sink: &mut Sink) {
    if depth > 64 {
        return;
    }
    match value {
        Value::String(text) => {
            let name = NAMES.contains(&key);
            let control = |c: char| c.is_control() && (name || c != '\n');
            if text.chars().any(|c| control(c) || turns_text(c)) {
                sink.error(
                    Rule::Format,
                    at,
                    "the text has a control character or a character that turns text round",
                    "take it out: the text is shown as it is written",
                );
            }
        }
        Value::Array(items) => {
            for (i, item) in items.iter().enumerate() {
                odd_characters(item, &format!("{at}[{i}]"), key, depth + 1, sink);
            }
        }
        Value::Object(map) => {
            for (name, item) in map {
                odd_characters(item, &join(at, name), name, depth + 1, sink);
            }
        }
        _ => {}
    }
}

/// Everything the schema has against this document.
pub fn check(title: &str, document: &Value, sink: &mut Sink) {
    if title != "Answer" {
        odd_characters(document, "", "", 0, sink);
    }
    if let Some(needs) = crate::later(title, document) {
        sink.capped = true;
        return sink.error(Rule::Complete, "", needs, "update Sidegrid");
    }
    let Some(validator) = bundle::validator(title) else {
        sink.error(
            Rule::Format,
            "",
            format!("the checker has no format called {title}"),
            "",
        );
        return;
    };
    for error in validator.iter_errors(document) {
        if crate::limit::is_over() {
            break;
        }
        sink.capped |= breaks_cap(&error);
        let before = sink.errors();
        explain(&error, sink);
        // Whatever the schema has against the file is an error, however it is worded.
        if sink.errors() == before {
            sink.error(
                Rule::Format,
                &readable(error.instance_path()),
                error.to_string(),
                "",
            );
        }
    }
}

/// The same for a file that the app saved: of one that a later version saved it says that, as the app does. In a package `savedBy` says
/// nothing.
pub fn check_saved(title: &str, document: &Value, sink: &mut Sink) {
    let is_read = || bundle::validator(title).is_none_or(|known| known.is_valid(document));
    match crate::saved_by_later(document).filter(|_| !is_read()) {
        Some(by) => {
            sink.capped = true;
            sink.error(
                Rule::Complete,
                "",
                crate::cannot_read(&by),
                "update Sidegrid",
            );
        }
        None => check(title, document, sink),
    }
}

fn explain(error: &ValidationError<'_>, sink: &mut Sink) {
    explain_at(error, readable(error.instance_path()), sink);
}

fn explain_at(error: &ValidationError<'_>, at: String, sink: &mut Sink) {
    let path = error.schema_path().as_str();
    let instance = error.instance().as_ref();
    let node = parent(path);
    let thing = noun(path);
    let a_thing = with_article(&thing);
    let described = describe(path);
    let fix_with_description = |fix: String| {
        if described.is_empty() {
            fix
        } else {
            format!("{fix} {described}")
        }
    };
    match error.kind() {
        ValidationErrorKind::OneOfNotValid { context } | ValidationErrorKind::AnyOf { context } => {
            alternatives(error, context, &at, sink);
        }
        ValidationErrorKind::OneOfMultipleValid { .. } => {
            sink.error(
                Rule::Format,
                &at,
                format!("this fits more than one form of {thing}"),
                described,
            );
        }
        ValidationErrorKind::AdditionalProperties { unexpected } => {
            let allowed = keys(node.and_then(|n| n.get("properties")));
            for name in unexpected {
                sink.error(
                    Rule::Format,
                    &join(&at, name),
                    format!("{a_thing} has no \"{name}\""),
                    suggest(name, &allowed),
                );
            }
        }
        ValidationErrorKind::Enum { options } => {
            let words: Vec<&str> = options
                .as_array()
                .map(|a| a.iter().filter_map(Value::as_str).collect())
                .unwrap_or_default();
            let found = show(instance);
            sink.error(
                Rule::Format,
                &at,
                format!("{found} is not one of the allowed words"),
                match instance.as_str() {
                    Some(word) => suggest(word, &words),
                    None => format!("use one of: {}", list(words.iter().copied())),
                },
            );
        }
        ValidationErrorKind::Constant { expected_value } => {
            sink.error(
                Rule::Format,
                &at,
                format!("{} has to be exactly {expected_value}", show(instance)),
                described,
            );
        }
        ValidationErrorKind::Type { .. } => {
            let expected = node
                .and_then(|n| n.get("type"))
                .map(type_words)
                .unwrap_or_default();
            sink.error(
                Rule::Format,
                &at,
                format!("expected {expected}, found {}", kind_of(instance)),
                described,
            );
        }
        ValidationErrorKind::Required { property } => {
            let name = property.as_str().unwrap_or_default();
            let about = node
                .and_then(|n| n.pointer(&format!("/properties/{name}/description")))
                .and_then(Value::as_str)
                .unwrap_or_default();
            sink.error(
                Rule::Complete,
                &at,
                format!("{a_thing} needs \"{name}\""),
                format!("add \"{name}\". {about}").trim().to_string(),
            );
        }
        ValidationErrorKind::Minimum { limit } => {
            let fix = fix_with_description(format!("use {limit} or more."));
            sink.error(
                Rule::Format,
                &at,
                format!("{} is below the lowest allowed, {limit}", show(instance)),
                fix,
            );
        }
        ValidationErrorKind::Maximum { limit } => {
            let fix = fix_with_description(format!("use {limit} or less."));
            sink.error(
                Rule::Format,
                &at,
                format!("{} is above the highest allowed, {limit}", show(instance)),
                fix,
            );
        }
        ValidationErrorKind::ExclusiveMinimum { limit } => {
            sink.error(
                Rule::Format,
                &at,
                format!("{} has to be above {limit}", show(instance)),
                described,
            );
        }
        ValidationErrorKind::ExclusiveMaximum { limit } => {
            sink.error(
                Rule::Format,
                &at,
                format!("{} has to be below {limit}", show(instance)),
                described,
            );
        }
        ValidationErrorKind::MinLength { limit } => {
            sink.error(
                Rule::Format,
                &at,
                format!(
                    "{} is shorter than the {limit} letters it needs",
                    show(instance)
                ),
                described,
            );
        }
        ValidationErrorKind::MaxLength { limit } => {
            let letters = instance.as_str().map_or(0, |s| s.chars().count());
            sink.error(
                Rule::Format,
                &at,
                format!("this has {letters} letters, and at most {limit} are allowed"),
                described,
            );
        }
        ValidationErrorKind::MinItems { limit } => {
            sink.error(
                Rule::Format,
                &at,
                format!("this list needs at least {limit} items"),
                described,
            );
        }
        ValidationErrorKind::MaxItems { limit } => {
            let items = instance.as_array().map_or(0, Vec::len);
            sink.error(
                Rule::Format,
                &at,
                format!("this list has {items} items, and at most {limit} are allowed"),
                described,
            );
        }
        ValidationErrorKind::MinProperties { limit } => {
            sink.error(
                Rule::Format,
                &at,
                format!("this needs at least {limit} entries"),
                described,
            );
        }
        ValidationErrorKind::MaxProperties { limit } => {
            sink.error(
                Rule::Format,
                &at,
                format!("this has more than the {limit} entries allowed"),
                described,
            );
        }
        ValidationErrorKind::UniqueItems => {
            sink.error(
                Rule::Format,
                &at,
                "the same item is listed twice",
                described,
            );
        }
        ValidationErrorKind::Pattern { .. } => {
            sink.error(
                Rule::Format,
                &at,
                format!("{} is not written the way it needs to be", show(instance)),
                described,
            );
        }
        ValidationErrorKind::PropertyNames { error: inner } => {
            let name = inner.instance().as_str().unwrap_or_default().to_string();
            explain_at(inner, join(&at, &name), sink);
        }
        _ => sink.error(Rule::Format, &at, error.to_string(), described),
    }
}

/// An error with a list of forms it could have been. Say what is wrong with the one meant, not that none fit.
fn alternatives(
    error: &ValidationError<'_>,
    context: &[Vec<ValidationError<'static>>],
    at: &str,
    sink: &mut Sink,
) {
    let path = error.schema_path().as_str();
    let instance = error.instance().as_ref();
    let thing = noun(path);
    let a_thing = with_article(&thing);
    let described = describe(path);
    let here = error.instance_path().as_str();
    let forms = forms(error, context);
    if tagged(&forms, instance, &thing, at, sink) {
        return;
    }
    let meant: Vec<&Form> = forms.iter().filter(|f| !f.unmeant).collect();

    if meant.is_empty() {
        let keys = words(forms.iter());
        // What every kind may have says nothing about which kind this is.
        let common: Vec<&str> = forms.first().map_or(Vec::new(), |first| {
            first
                .props
                .iter()
                .copied()
                .filter(|p| forms.iter().all(|f| f.props.contains(p)))
                .collect()
        });
        match instance.as_object() {
            Some(object) => {
                let unknown: Vec<&str> = object
                    .keys()
                    .map(String::as_str)
                    .filter(|k| !keys.contains(k) && !common.contains(k))
                    .collect();
                // Two letters off says more about a long word than about a short one.
                let word = unknown
                    .iter()
                    .copied()
                    .filter_map(|k| {
                        closest(k, keys.iter().copied())
                            .map(|(far, _)| (far * 100 / k.len().max(1), k))
                    })
                    .min_by_key(|(far, _)| *far)
                    .map(|(_, k)| k)
                    .or_else(|| unknown.first().copied());
                match word {
                    Some(word) => sink.error(
                        Rule::Format,
                        &join(at, word),
                        format!("no {thing} called \"{word}\""),
                        suggest(word, &keys),
                    ),
                    None => sink.error(
                        Rule::Complete,
                        at,
                        format!("this {thing} does not say which kind it is"),
                        format!("start it with one of: {}", list(keys.iter().copied())),
                    ),
                }
            }
            None => {
                let kinds: Vec<String> = forms
                    .iter()
                    .map(|f| {
                        if f.about.is_empty() {
                            f.title.clone()
                        } else {
                            format!("{} ({})", f.title, f.about)
                        }
                    })
                    .collect();
                sink.error(
                    Rule::Format,
                    at,
                    format!(
                        "this is {}, and {a_thing} is one of: {}",
                        kind_of(instance),
                        kinds.join("; ")
                    ),
                    described,
                );
            }
        }
        return;
    }

    let mut named = words(meant.iter().copied());
    named.retain(|k| instance.get(*k).is_some());
    if named.len() > 1 {
        let words = named
            .iter()
            .map(|k| format!("\"{k}\""))
            .collect::<Vec<_>>()
            .join(" and ");
        sink.error(
            Rule::Format,
            at,
            format!("this {thing} has both {words}, and it can only be one kind"),
            "keep one of them",
        );
        return;
    }

    // Several plain forms of one value: the errors are all about the value itself, so none of them says more than the others.
    if meant.len() > 1
        && !instance.is_object()
        && meant
            .iter()
            .all(|f| f.errors.iter().all(|e| e.instance_path().as_str() == here))
    {
        sink.error(
            Rule::Format,
            at,
            format!("{} does not fit", show(instance)),
            described,
        );
        return;
    }

    let strange = |form: &Form| {
        let fields = instance.as_object().into_iter().flat_map(|o| o.keys());
        fields.filter(|k| !form.props.contains(&k.as_str())).count()
    };
    if let Some(form) = meant.iter().min_by_key(|f| (strange(f), f.errors.len())) {
        for e in form.errors {
            explain(e, sink);
        }
    }
}

/// The words that forms start with, each once: the keys and the widgets of a rail start with the same.
fn words<'a>(forms: impl Iterator<Item = &'a Form<'a>>) -> Vec<&'a str> {
    let mut all: Vec<&str> = Vec::new();
    for word in forms.filter_map(|f| f.key.as_deref()) {
        if !all.contains(&word) {
            all.push(word);
        }
    }
    all
}

/// Forms told apart by a constant `type`, as settings are: an unknown type gets the nearest, and a known one only its own errors.
fn tagged(forms: &[Form<'_>], instance: &Value, thing: &str, at: &str, sink: &mut Sink) -> bool {
    let tags: Vec<&str> = forms.iter().filter_map(|f| f.tag.as_deref()).collect();
    if forms.is_empty() || tags.len() != forms.len() {
        return false;
    }
    let Some(object) = instance.as_object() else {
        sink.error(
            Rule::Format,
            at,
            format!(
                "this is {}, and a {thing} is an object with a \"type\"",
                kind_of(instance)
            ),
            format!("use one of: {}", list(tags.iter().copied())),
        );
        return true;
    };
    match object.get("type") {
        None => sink.error(
            Rule::Complete,
            at,
            format!("this {thing} does not say which type it is"),
            format!("add \"type\": one of {}", list(tags.iter().copied())),
        ),
        Some(Value::String(word)) => match forms.iter().find(|f| f.tag.as_deref() == Some(word)) {
            Some(form) => {
                for e in form.errors {
                    explain(e, sink);
                }
            }
            None => sink.error(
                Rule::Format,
                &join(at, "type"),
                format!("no {thing} of type \"{word}\""),
                suggest(word, &tags),
            ),
        },
        Some(_) => sink.error(
            Rule::Format,
            &join(at, "type"),
            format!("the type of a {thing} is a word"),
            format!("use one of: {}", list(tags.iter().copied())),
        ),
    }
    true
}

/// One of the forms a value could have had.
struct Form<'a> {
    /// The constant `type` that names the form, when one does.
    tag: Option<String>,
    title: String,
    about: String,
    /// The word that names the form, when one does.
    key: Option<String>,
    props: Vec<&'static str>,
    errors: &'a [ValidationError<'static>],
    /// Whether the value was never meant to be this form.
    unmeant: bool,
}

fn forms<'a>(
    error: &ValidationError<'_>,
    context: &'a [Vec<ValidationError<'static>>],
) -> Vec<Form<'a>> {
    let branches: &[Value] = bundle::at(error.schema_path().as_str())
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice);
    let here = error.instance_path().as_str();
    context
        .iter()
        .enumerate()
        .map(|(i, errors)| {
            let node = branches.get(i).map(resolve);
            let key = node
                .and_then(|n| n.get("required"))
                .and_then(Value::as_array)
                .and_then(|r| r.first())
                .and_then(Value::as_str)
                .map(str::to_string);
            // A form was not meant when the value is of another kind, lacks the word that names the form, or
            // fits none of the forms inside that form either.
            let unmeant = errors.iter().any(|e| {
                e.instance_path().as_str() == here
                    && match e.kind() {
                        ValidationErrorKind::Type { .. } => true,
                        ValidationErrorKind::Required { property } => {
                            property.as_str() == key.as_deref()
                        }
                        ValidationErrorKind::OneOfNotValid { context }
                        | ValidationErrorKind::AnyOf { context } => {
                            let inner = forms(e, context);
                            !inner.is_empty() && inner.iter().all(|f| f.unmeant)
                        }
                        _ => false,
                    }
            });
            let tag = node
                .and_then(|n| n.pointer("/properties/type/const"))
                .and_then(Value::as_str)
                .map(str::to_string);
            Form {
                tag,
                title: branches.get(i).map(title_of).unwrap_or_default(),
                about: node
                    .and_then(|n| n.get("description"))
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string(),
                key,
                props: node
                    .and_then(|n| n.get("properties"))
                    .and_then(Value::as_object)
                    .map(|o| o.keys().map(String::as_str).collect())
                    .unwrap_or_default(),
                errors,
                unmeant,
            }
        })
        .collect()
}

/// Whether the error, or one inside it, is about a size the schema caps.
fn breaks_cap(error: &ValidationError<'_>) -> bool {
    match error.kind() {
        ValidationErrorKind::MaxItems { .. }
        | ValidationErrorKind::MaxProperties { .. }
        | ValidationErrorKind::MaxLength { .. } => true,
        ValidationErrorKind::OneOfNotValid { context } | ValidationErrorKind::AnyOf { context } => {
            context.iter().flatten().any(breaks_cap)
        }
        ValidationErrorKind::PropertyNames { error } => breaks_cap(error),
        _ => false,
    }
}

/// The definition a branch points to, or the branch itself.
fn resolve(branch: &'static Value) -> &'static Value {
    let reference = branch.get("$ref").and_then(Value::as_str);
    reference
        .and_then(|r| bundle::at(r.trim_start_matches('#')))
        .unwrap_or(branch)
}

fn title_of(branch: &'static Value) -> String {
    let node = resolve(branch);
    match node.get("title").and_then(Value::as_str) {
        Some(title) => title.to_string(),
        None => node
            .get("type")
            .map(type_words)
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| "something else".to_string()),
    }
}

/// The schema node a keyword belongs to: `/$defs/Gauge/required` gives Gauge.
fn parent(path: &str) -> Option<&'static Value> {
    let (head, _) = path.rsplit_once('/')?;
    bundle::at(head)
}

/// What the thing is called in words: `gauge`, `fill layer`.
fn noun(path: &str) -> String {
    let title = parent(path)
        .and_then(|n| n.get("title"))
        .and_then(Value::as_str)
        .or_else(|| {
            let mut parts = path.split('/').rev().skip(1);
            parts.find(|p| {
                !matches!(
                    *p,
                    "properties" | "items" | "additionalProperties" | "oneOf" | "anyOf"
                ) && !p.chars().all(|c| c.is_ascii_digit())
            })
        });
    let title = title
        .or_else(|| {
            path.strip_prefix("/$defs/")
                .and_then(|p| p.split('/').next())
        })
        .unwrap_or("value");
    let mut words = String::new();
    for c in title.chars() {
        if c.is_uppercase() && !words.is_empty() {
            words.push(' ');
        }
        words.extend(c.to_lowercase());
    }
    words
}

fn with_article(noun: &str) -> String {
    let article = if noun.starts_with(['a', 'e', 'i', 'o', 'u']) {
        "an"
    } else {
        "a"
    };
    format!("{article} {noun}")
}

/// The nearest description at or above the keyword, which says in words what is allowed.
fn describe(path: &str) -> String {
    let mut head = path;
    while let Some((above, _)) = head.rsplit_once('/') {
        if let Some(text) = bundle::at(above)
            .and_then(|n| n.get("description"))
            .and_then(Value::as_str)
        {
            return text.to_string();
        }
        head = above;
        if !head.contains("/$defs/") {
            break;
        }
    }
    String::new()
}

fn keys(node: Option<&Value>) -> Vec<&str> {
    node.and_then(Value::as_object)
        .map(|o| o.keys().map(String::as_str).collect())
        .unwrap_or_default()
}

/// The fix for a word that is not allowed: the nearest allowed one, or all of them.
pub fn suggest(word: &str, allowed: &[&str]) -> String {
    match nearest(word, allowed.iter().copied()) {
        Some(near) => format!("did you mean \"{near}\"?"),
        None => format!("use one of: {}", list(allowed.iter().copied())),
    }
}

fn show(value: &Value) -> String {
    match value {
        Value::String(s) if s.chars().count() > 40 => {
            format!("\"{}...\"", s.chars().take(40).collect::<String>())
        }
        Value::Array(_) | Value::Object(_) => "this".to_string(),
        other => other.to_string(),
    }
}

pub(crate) fn kind_of(value: &Value) -> &'static str {
    match value {
        Value::Null => "nothing (null)",
        Value::Bool(_) => "true or false",
        Value::Number(_) => "a number",
        Value::String(_) => "text",
        Value::Array(_) => "a list",
        Value::Object(_) => "an object",
    }
}

fn type_words(types: &Value) -> String {
    let word = |t: &str| match t {
        "string" => "text",
        "number" => "a number",
        "integer" => "a whole number",
        "boolean" => "true or false",
        "array" => "a list",
        "object" => "an object",
        "null" => "null",
        _ => "something else",
    };
    match types {
        Value::String(t) => word(t).to_string(),
        Value::Array(many) => many
            .iter()
            .filter_map(Value::as_str)
            .map(word)
            .collect::<Vec<_>>()
            .join(" or "),
        _ => String::new(),
    }
}
