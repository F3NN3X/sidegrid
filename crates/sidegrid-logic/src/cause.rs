//! What makes an alert true now, and what it says of that when nobody wrote it a text. Held to the same cases as
//! `web/studio/rules/alerts/cause.ts` (tests/cases/causes.json), so the studio shows what a display will say.
use crate::condition::{holds, names_in};
use crate::text;
use crate::values::{Values, known};
use serde_json::Value;
use sidegrid_formats::types::{Condition, ConditionOneOrMore, ConditionScalar};

/// How many causes the island names. Of the others it says how many there are.
const SHORT: usize = 2;
const BETWEEN: &str = " · ";
/// Braces round what stands for itself or for what the alert reads.
const VALUE: &str = "alert.value";

/// What people call a value. All of it empty: nobody has said anything of it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Called {
    pub label: Option<String>,
    /// For where there is little room. None when the user calls the value something else.
    pub short: Option<String>,
    pub icon: Option<String>,
}

/// What of a value an alert asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Asks {
    /// To be over or under a number: that number says something.
    Limit,
    /// To be another one than before.
    Change,
    /// To be on, or a word: its name says it.
    State,
    /// To be off: its name says the opposite.
    Off,
    /// Something else that its name says nothing of, such as to be missing. The alert's title has to.
    Unsaid,
}

impl Asks {
    fn is_state(self) -> bool {
        matches!(self, Self::State | Self::Off | Self::Unsaid)
    }
}

/// What is asked of a value that is held against words, or against nothing.
fn state(is: Option<&ConditionOneOrMore>, not: Option<&ConditionOneOrMore>, missing: bool) -> Asks {
    let every = |items: &ConditionOneOrMore, fits: &dyn Fn(&ConditionScalar) -> bool| match items {
        ConditionOneOrMore::ConditionScalar(one) => fits(one),
        ConditionOneOrMore::Array(all) => all.iter().all(fits),
    };
    let is_bool = |wanted: bool| move |one: &ConditionScalar| matches!(one, ConditionScalar::Boolean(b) if *b == wanted);
    let is_something = |one: &ConditionScalar| match one {
        ConditionScalar::Boolean(on) => *on,
        ConditionScalar::Number(n) => *n != 0.0,
        ConditionScalar::String(text) => !text.is_empty(),
    };
    match (is, not) {
        _ if missing => Asks::Unsaid,
        (Some(is), _) if every(is, &is_bool(false)) => Asks::Off,
        (Some(is), _) if every(is, &is_something) => Asks::State,
        (Some(_), _) => Asks::Unsaid,
        (None, Some(not)) if every(not, &is_bool(true)) => Asks::Off,
        (None, Some(not)) if every(not, &is_bool(false)) => Asks::State,
        (None, Some(_)) => Asks::Unsaid,
        (None, None) => Asks::State,
    }
}

/// A value that makes a condition true.
#[derive(Debug, Clone, PartialEq)]
pub struct Cause {
    pub name: String,
    asks: Asks,
    /// It only has to be so beside a limit, as in "while a game runs": nothing is wrong with it.
    aside: bool,
    /// It asks for off, and it was: that stays so while its value isn't known.
    was_off: bool,
}

fn walk(condition: &Condition, counts: &dyn Fn(&Condition) -> bool) -> Vec<Cause> {
    let one = |name: &str, asks| {
        vec![Cause {
            name: name.to_string(),
            asks,
            aside: false,
            was_off: false,
        }]
    };
    let (parts, is_all) = match condition {
        Condition::ValueName(name) => {
            let name = name.as_str();
            return match name.strip_prefix('!') {
                Some(name) => one(name, Asks::Off),
                None => one(name, Asks::State),
            };
        }
        Condition::Comparison {
            value,
            above,
            below,
            changes,
            is,
            not,
            missing,
            ..
        } => {
            let asks = if above.is_some() || below.is_some() {
                Asks::Limit
            } else if *changes == Some(true) {
                Asks::Change
            } else {
                state(is.as_ref(), not.as_ref(), *missing == Some(true))
            };
            return one(value.as_str(), asks);
        }
        Condition::AllOf { all } => (all, true),
        Condition::AnyOf { any } => (any, false),
    };
    let mut found: Vec<Cause> = Vec::new();
    for cause in parts
        .iter()
        .filter(|part| counts(part))
        .flat_map(|part| walk(part, counts))
    {
        match found.iter_mut().find(|known| known.name == cause.name) {
            Some(known) if cause.asks == Asks::Limit => known.asks = Asks::Limit,
            Some(_) => {}
            None => found.push(cause),
        }
    }
    if is_all && found.iter().any(|cause| cause.asks == Asks::Limit) {
        for cause in &mut found {
            cause.aside |= cause.asks.is_state();
        }
    }
    found
}

/// The values that make it true now, in the order of the condition. None while it isn't.
pub fn causes(when: &Condition, now: &dyn Values, before: Option<&dyn Values>) -> Vec<Cause> {
    let counts = |part: &Condition| holds(part, now, before);
    if !counts(when) {
        return Vec::new();
    }
    let mut found = walk(when, &counts);
    for cause in &mut found {
        cause.was_off =
            cause.asks == Asks::Off && now.get(&cause.name).is_some_and(Value::is_boolean);
    }
    found
}

/// What was known of the same ones at the last look goes on.
pub fn go_on(causes: &mut [Cause], before: &[Cause]) {
    for cause in causes {
        cause.was_off |= before
            .iter()
            .any(|old| old.was_off && old.name == cause.name);
    }
}

/// The values it can come for.
pub fn watched(when: &Condition) -> Vec<Cause> {
    walk(when, &|_| true)
}

/// Those of the values it can come for that have these names.
pub fn named(when: &Condition, names: &[String]) -> Vec<Cause> {
    let mut found = watched(when);
    found.retain(|cause| names.contains(&cause.name));
    found.iter_mut().for_each(|cause| cause.aside = false);
    found
}

/// Whether there is more than one thing that it can be about: then its title alone says too little.
pub fn is_of_several(when: &Condition) -> bool {
    watched(when).iter().filter(|cause| !cause.aside).count() > 1
}

/// The names of those that something is wrong with.
pub fn names_of(causes: &[Cause]) -> impl Iterator<Item = &str> {
    let wrong = causes.iter().filter(|cause| !cause.aside);
    wrong.map(|cause| cause.name.as_str())
}

/// What an alert says, as templates.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Said {
    /// Under its title.
    pub text: String,
    /// Where its title isn't.
    pub brief: String,
    pub icon: Option<String>,
    /// Without any number, for what can't write one. Only when it is about several values and says itself which.
    pub names: Option<String>,
}

/// Text from somebody else, with nothing in it that is read as a value.
pub(crate) fn plain(text: &str) -> String {
    text.replace('{', "(").replace('}', ")")
}

/// The name of a switch when it is off, as the studio says it: "A game isn't running", "Streaming: no".
fn off(label: &str) -> String {
    let verbs = [(" is ", " isn't "), (" are ", " aren't ")];
    let found = verbs
        .iter()
        .filter_map(|(verb, not)| Some((label.find(verb)?, verb, not)));
    match found.min_by_key(|(at, ..)| *at) {
        Some((_, verb, not)) => label.replacen(verb, not, 1),
        None => format!("{label}: no"),
    }
}

/// What these are called side by side. Two that are the same by their short names have their long ones, and then a number, which stays
/// the same whatever else is wrong. None: its name would say what isn't so.
fn called(about: &[&Cause], all: &[Cause], values: &dyn Values) -> Vec<Option<String>> {
    let is_said = |cause: &Cause| match cause.asks {
        Asks::Unsaid => false,
        Asks::Off => known(values.get(&cause.name)).map_or(cause.was_off, Value::is_boolean),
        _ => true,
    };
    let long = |cause: &Cause| {
        let label = values.called(&cause.name).label;
        let label = label.unwrap_or_else(|| cause.name.clone());
        if cause.asks == Asks::Off {
            off(&label)
        } else {
            label
        }
    };
    let short = |cause: &Cause| {
        let short = values.called(&cause.name).short;
        short
            .filter(|_| cause.asks != Asks::Off)
            .unwrap_or_else(|| long(cause))
    };
    let is_twice = |of: &dyn Fn(&Cause) -> String, cause: &Cause| {
        let same = about
            .iter()
            .filter(|one| is_said(one) && of(one) == of(cause));
        same.count() > 1
    };
    let one = |cause: &&Cause| {
        if !is_twice(&short, cause) {
            return plain(&short(cause));
        }
        let label = long(cause);
        if !is_twice(&long, cause) {
            return plain(&label);
        }
        let mut same = all.iter().filter(|one| long(one) == label);
        let at = same.position(|one| one.name == cause.name).unwrap_or(0);
        plain(&format!("{label} ({})", at + 1))
    };
    let one = |cause: &&Cause| is_said(cause).then(|| one(cause));
    about.iter().map(one).collect()
}

/// The sign of a value: its own, or what its unit is about.
fn icon_of(name: &str, values: &dyn Values) -> Option<String> {
    let of_unit = || match values.unit(name)? {
        "°C" => Some("heat"),
        "rpm" => Some("fan"),
        "W" => Some("bolt"),
        _ => None,
    };
    let own = values.called(name).icon;
    own.or_else(|| of_unit().map(str::to_string))
}

fn piece(name: &str, format: Option<&str>) -> String {
    format.map_or_else(|| format!("{{{name}}}"), |f| format!("{{{name}:{f}}}"))
}

/// The name and the format when a text is one value and nothing else.
fn only(text: &str) -> Option<(&str, Option<&str>)> {
    let inside = text.trim().strip_prefix('{')?.strip_suffix('}')?;
    if inside.contains(['{', '}', ' ']) {
        return None;
    }
    let (name, format) = inside
        .split_once(':')
        .map_or((inside, None), |(n, f)| (n, Some(f)));
    Some((name, format))
}

/// What an alert about values says. `now` are its causes; without any it speaks of the value it would read first, as a try-out does.
pub fn say(
    (title, text): (&str, Option<&str>),
    when: &Condition,
    now: &[Cause],
    values: &dyn Values,
) -> Said {
    let all = watched(when);
    let is_number = |name: &str| known(values.get(name)).is_some_and(|value| value.is_number());
    let wrong = names_of(now).find(|name| is_number(name));
    let mut numbers = now.iter().map(|cause| cause.name.as_str());
    let read = names_in(when);
    let mut names = read.iter().map(String::as_str);
    let meant = wrong
        .or_else(|| numbers.find(|name| is_number(name)))
        .or_else(|| names.clone().find(|name| is_number(name)))
        .or_else(|| names.clone().find(|name| known(values.get(name)).is_some()))
        .or_else(|| names.next())
        .unwrap_or_default();
    let mut about: Vec<&Cause> = now.iter().filter(|cause| !cause.aside).collect();
    if about.is_empty() {
        about.extend(all.iter().find(|cause| cause.name == meant));
    }
    let words = called(&about, &all, values);
    // One that has no words of its own is what the title is for. That isn't said twice, nor under itself.
    let list = |most: usize, format: Option<&str>, is_brief: bool| {
        let mut said: Vec<String> = Vec::new();
        let mut has_title = false;
        for (cause, word) in about.iter().zip(&words) {
            match word {
                Some(word) if cause.asks.is_state() => said.push(word.clone()),
                Some(word) => said.push(format!("{word} {}", piece(&cause.name, format))),
                None if is_brief && !has_title => {
                    said.push(plain(title));
                    has_title = true;
                }
                None => {}
            }
        }
        if said.is_empty() {
            return title.to_string();
        }
        if said.len() > most {
            let more = said.len() - most;
            said.truncate(most);
            said.push(format!("+{more}"));
        }
        said.join(BETWEEN)
    };
    let icon = about.first().and_then(|cause| icon_of(&cause.name, values));
    let with_title = |piece: String| format!("{}{BETWEEN}{piece}", plain(title));

    let own = text.and_then(only);
    let (format, is_usual) = match own {
        Some((VALUE, format)) => (format, true),
        _ => (None, text.is_none()),
    };
    if !is_usual {
        let filled = |most: usize, is_brief: bool| {
            text::fill(text.unwrap_or_default(), |word, format| match word {
                "alert.title" => Some(title.to_string()),
                VALUE => Some(piece(meant, format)),
                "alert.cause" => Some(list(most, format, is_brief)),
                _ => None,
            })
        };
        // Only a value, such as 87 °C, says nothing where its title isn't.
        let is_value = own.is_some_and(|(name, _)| !name.starts_with("alert."));
        let text = filled(usize::MAX, false);
        let brief = if is_value {
            with_title(text.clone())
        } else {
            filled(SHORT, true)
        };
        return Said {
            text,
            brief,
            icon,
            names: None,
        };
    }
    if all.iter().filter(|cause| !cause.aside).count() > 1 {
        let said: Vec<String> = words.iter().flatten().cloned().collect();
        return Said {
            text: list(usize::MAX, format, false),
            brief: list(SHORT, format, true),
            icon,
            names: (!said.is_empty()).then(|| said.join(BETWEEN)),
        };
    }
    let asks = about.first().map_or(Asks::State, |cause| cause.asks);
    let value = piece(meant, format);
    let is_said = text.is_some();
    Said {
        text: if is_said || asks == Asks::Limit {
            value.clone()
        } else {
            title.to_string()
        },
        brief: match asks {
            Asks::Limit => with_title(value),
            Asks::Change if is_said => with_title(value),
            _ => title.to_string(),
        },
        icon,
        names: None,
    }
}
