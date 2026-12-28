//! What makes an alert true now, and what it says of that when nobody wrote it a text. Held to the same cases as
//! `web/studio/rules/alerts/cause.ts` (tests/cases/causes.json), so the studio shows what a display will say.
use crate::condition::{holds, names_in};
use crate::text;
use crate::values::{Values, known};
use sidegrid_formats::types::Condition;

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
    /// To be a word, on, or missing. Its name says it.
    State,
}

/// A value that makes a condition true.
#[derive(Debug, Clone, PartialEq)]
pub struct Cause {
    pub name: String,
    asks: Asks,
    /// It only has to be so beside a limit, as in "while a game runs": nothing is wrong with it.
    aside: bool,
}

fn walk(condition: &Condition, counts: &dyn Fn(&Condition) -> bool) -> Vec<Cause> {
    let one = |name: &str, asks| {
        vec![Cause {
            name: name.to_string(),
            asks,
            aside: false,
        }]
    };
    let (parts, is_all) = match condition {
        Condition::ValueName(name) => {
            let name = name.as_str();
            return one(name.strip_prefix('!').unwrap_or(name), Asks::State);
        }
        Condition::Comparison {
            value,
            above,
            below,
            changes,
            ..
        } => {
            let asks = if above.is_some() || below.is_some() {
                Asks::Limit
            } else if *changes == Some(true) {
                Asks::Change
            } else {
                Asks::State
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
            cause.aside |= cause.asks == Asks::State;
        }
    }
    found
}

/// The values that make it true now, in the order of the condition. None while it isn't.
pub fn causes(when: &Condition, now: &dyn Values, before: Option<&dyn Values>) -> Vec<Cause> {
    let counts = |part: &Condition| holds(part, now, before);
    if counts(when) {
        walk(when, &counts)
    } else {
        Vec::new()
    }
}

/// The values it can come for.
pub fn watched(when: &Condition) -> Vec<Cause> {
    walk(when, &|_| true)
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

/// What these are called side by side. Two that are the same by their short names have their long ones, and then a number, which stays
/// the same whatever else is wrong.
fn called(names: &[&str], all: &[Cause], values: &dyn Values) -> Vec<String> {
    let long = |name: &str| values.called(name).label.unwrap_or_else(|| name.into());
    let short = |name: &str| values.called(name).short.unwrap_or_else(|| long(name));
    let is_twice = |of: &dyn Fn(&str) -> String, name: &str| {
        names.iter().filter(|n| of(n) == of(name)).count() > 1
    };
    let one = |name: &&str| {
        if !is_twice(&short, name) {
            return plain(&short(name));
        }
        let label = long(name);
        if !is_twice(&long, name) {
            return plain(&label);
        }
        let mut same = all.iter().filter(|cause| long(&cause.name) == label);
        let at = same.position(|cause| cause.name == *name).unwrap_or(0);
        plain(&format!("{label} ({})", at + 1))
    };
    names.iter().map(one).collect()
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
    let of: Vec<&str> = about.iter().map(|cause| cause.name.as_str()).collect();
    let words = called(&of, &all, values);
    let list = |most: usize, format: Option<&str>| {
        let one = |(cause, word): (&&Cause, &String)| match cause.asks {
            Asks::State => word.clone(),
            _ => format!("{word} {}", piece(&cause.name, format)),
        };
        let mut said: Vec<String> = about.iter().zip(&words).take(most).map(one).collect();
        if about.len() > most {
            said.push(format!("+{}", about.len() - most));
        }
        said.join(BETWEEN)
    };
    let icon = of.first().and_then(|name| icon_of(name, values));
    let with_title = |piece: String| format!("{}{BETWEEN}{piece}", plain(title));

    let own = text.and_then(only);
    let (format, is_usual) = match own {
        Some((VALUE, format)) => (format, true),
        _ => (None, text.is_none()),
    };
    if !is_usual {
        let filled = |most: usize| {
            text::fill(text.unwrap_or_default(), |word, format| match word {
                "alert.title" => Some(title.to_string()),
                VALUE => Some(piece(meant, format)),
                "alert.cause" => Some(list(most, format)),
                _ => None,
            })
        };
        // Only a value, such as 87 °C, says nothing where its title isn't.
        let is_value = own.is_some_and(|(name, _)| !name.starts_with("alert."));
        let text = filled(usize::MAX);
        let brief = if is_value {
            with_title(text.clone())
        } else {
            filled(SHORT)
        };
        return Said {
            text,
            brief,
            icon,
            names: None,
        };
    }
    if all.iter().filter(|cause| !cause.aside).count() > 1 {
        return Said {
            text: list(usize::MAX, format),
            brief: list(SHORT, format),
            icon,
            names: Some(words.join(BETWEEN)),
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
