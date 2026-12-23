//! What a page said of its pictures, as findings like those of the check: each kind of mistake once, with where it is.
use super::jobs::{Job, Kind};
use serde::Deserialize;
use serde_json::Value;
use sidegrid_formats::{Finding, Level, Rule, Sink};
use std::collections::{BTreeMap, BTreeSet};

/// So many of one kind are listed for one picture, and so many places of each.
const MOST: usize = 3;
const PLACES: usize = 3;
/// Letters of a text that are shown.
const LONGEST: usize = 60;

/// One thing the page saw, as web/picture has it.
#[derive(Deserialize)]
struct Said {
    what: String,
    of: String,
    seen: Option<f64>,
    picture: Option<usize>,
    card: Option<String>,
}

fn short(text: &str) -> String {
    match text.char_indices().nth(LONGEST) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text.to_string(),
    }
}

/// What it is, or None for what is nothing to say: a card is made to leave something out when there is no room or no value.
fn judged(said: &Said, kind: Kind, usual: bool) -> Option<(Level, Rule, String, &'static str)> {
    let of = short(&said.of);
    // The page a theme is drawn on is ours, so what has no room there says only that the theme writes wide.
    let mine = |level| {
        if kind == Kind::Theme {
            Level::Warning
        } else {
            level
        }
    };
    let room = "give it more room, a larger size.min, or let something else go first with drop";
    Some(match said.what.as_str() {
        "too small" => {
            let problem =
                format!("there is no room for it at {of}: the card only says \"Too small\"");
            (mine(Level::Error), Rule::Visible, problem, room)
        }
        "sticks out" => {
            let text = said
                .of
                .split_once(' ')
                .map_or(said.of.as_str(), |(_, text)| text);
            let problem = format!("\"{}\" sticks out of its card", short(text));
            (mine(Level::Error), Rule::Visible, problem, room)
        }
        "clipped" => {
            let problem = format!("a part of \"{of}\" is hidden");
            (mine(Level::Error), Rule::Visible, problem, room)
        }
        "on top of each other" => {
            let problem = format!("two texts lie on each other: {of}");
            (mine(Level::Error), Rule::Visible, problem, room)
        }
        "cut" if usual => {
            let seen = said.seen.unwrap_or(0.0).max(0.0) * 100.0;
            let problem = format!("\"{of}\" is cut: {seen:.0} % of it can be seen");
            (mine(Level::Error), Rule::Visible, problem, room)
        }
        "hard to read" => {
            let problem = format!("hard to read: {of}");
            let fix = "text needs a contrast of 4.5 to what it stands on and 11 px, and a drawing room to be seen";
            (Level::Error, Rule::Readable, problem, fix)
        }
        "not drawn" => {
            let fix = if said.of.starts_with("This widget's script") {
                "put its view.js right"
            } else if said.of.starts_with("This needs the package") {
                "give its folder with --with"
            } else {
                "leave it out, or wait for a Sidegrid that draws it"
            };
            let problem = if said.of.starts_with("The element ") {
                format!("{} isn't drawn", short(&said.of).replacen("The", "the", 1))
            } else {
                format!("the card isn't drawn: {}", said.of)
            };
            (Level::Error, Rule::Visible, problem, fix)
        }
        "not there" => {
            let problem = format!("it never came, and the picture is without it: {of}");
            let fix = "put the file where the card looks for it, or name another";
            (Level::Warning, Rule::Visible, problem, fix)
        }
        "theme" if said.of.contains(" isn't there.") => {
            let fix = "give the folder of its package with --with";
            (Level::Warning, Rule::Complete, said.of.clone(), fix)
        }
        "theme" => (Level::Warning, Rule::Complete, said.of.clone(), ""),
        "no icon" => {
            let problem = format!("there is no icon called \"{of}\", so its place is empty");
            let fix = "have the value give the name of an icon";
            (Level::Warning, Rule::Visible, problem, fix)
        }
        "effect" if said.of.contains("take too much time") => {
            let fix = "have it draw less: fewer shapes, less glow";
            (Level::Warning, Rule::Fast, said.of.clone(), fix)
        }
        "effect" => {
            let fix = "a script has 2 ms for a frame, and has to come to an end each time";
            (Level::Error, Rule::Stop, said.of.clone(), fix)
        }
        "slow" => {
            let fix = "make it simpler: fewer shapes, masks and patterns";
            (Level::Warning, Rule::Fast, said.of.clone(), fix)
        }
        _ => return None,
    })
}

/// What is only worth a line for all of it together: nothing of it is a mistake.
fn noted(said: &Said, usual: bool) -> Option<&'static str> {
    match said.what.as_str() {
        "dropped" if usual => Some("left out, as there is no room"),
        "later" => Some("not drawn yet by this Sidegrid"),
        "plain" => Some("drawn in a plain way by this Sidegrid"),
        _ => None,
    }
}

/// What the page says of every card: which layout of its widget is on it.
const LAYOUT: &str = "layout";

/// On how many cards of a picture there is something of each kind. What is left out counts too, at the usual values.
pub fn counts(job: &Job, told: &Value) -> BTreeMap<String, usize> {
    let all: Vec<Said> = Vec::deserialize(&told["problems"]).unwrap_or_default();
    let frames: Vec<_> = job.rows.iter().flatten().collect();
    let is_counted = |said: &&Said| {
        let frame = said.picture.and_then(|i| frames.get(i));
        let usual = frame.is_none_or(|frame| frame.sample == "usual");
        judged(said, job.kind, usual).is_some() || (usual && said.what == "dropped")
    };
    let cards: BTreeSet<_> = all
        .iter()
        .filter(is_counted)
        .map(|said| (&said.what, said.picture))
        .collect();
    let mut counts = BTreeMap::new();
    for (what, _) in cards {
        *counts.entry(what.clone()).or_default() += 1;
    }
    counts
}

/// The kinds, each with its number of cards, and the pictures with the most first.
pub fn summary(all: &[(String, BTreeMap<String, usize>)]) -> String {
    let mut kinds: BTreeMap<&str, usize> = BTreeMap::new();
    for (what, count) in all.iter().flat_map(|(_, counts)| counts) {
        *kinds.entry(what).or_default() += count;
    }
    let mut text = format!(
        "{} pictures. Cards with something of each kind:\n",
        all.len()
    );
    for (what, count) in &kinds {
        text.push_str(&format!("  {count:>4}  {what}\n"));
    }
    let sum = |counts: &BTreeMap<String, usize>| counts.values().sum::<usize>();
    let mut worst: Vec<_> = all.iter().filter(|(_, counts)| sum(counts) > 0).collect();
    worst.sort_by_key(|(_, counts)| std::cmp::Reverse(sum(counts)));
    text.push_str("By picture, the most first:\n");
    for (file, counts) in worst {
        let each = counts.iter().map(|(what, count)| format!("{what} {count}"));
        let each: Vec<String> = each.collect();
        text.push_str(&format!(
            "  {:>4}  {file}: {}\n",
            sum(counts),
            each.join(", ")
        ));
    }
    text
}

struct Group {
    what: String,
    of: String,
    level: Level,
    rule: Rule,
    problem: String,
    fix: &'static str,
    places: Vec<String>,
}

/// The findings of one picture. The worst come first.
pub fn findings(job: &Job, told: &Value) -> Vec<Finding> {
    let all: Vec<Said> = Vec::deserialize(&told["problems"]).unwrap_or_default();
    let frames: Vec<_> = job.rows.iter().flatten().collect();
    let mut groups: Vec<Group> = Vec::new();
    let mut notes: Vec<(&str, String, Vec<&str>)> = Vec::new();
    for said in &all {
        let frame = said.picture.and_then(|i| frames.get(i));
        let usual = frame.is_none_or(|frame| frame.sample == "usual");
        let card = said.card.as_ref().filter(|_| job.kind != Kind::Widget);
        let place = match (frame, card) {
            (Some(frame), Some(card)) => format!("{}, card {card}", frame.title),
            (Some(frame), None) => frame.title.clone(),
            _ => String::new(),
        };
        if let Some(note) = noted(said, usual) {
            match notes
                .iter_mut()
                .find(|(n, at, _)| *n == note && *at == place)
            {
                Some((_, _, of)) => of.push(&said.of),
                None => notes.push((note, place, vec![&said.of])),
            }
            continue;
        }
        let Some((level, rule, problem, fix)) = judged(said, job.kind, usual) else {
            continue;
        };
        let found = groups.iter_mut();
        match found
            .into_iter()
            .find(|g| g.what == said.what && g.of == said.of)
        {
            Some(group) if group.places.contains(&place) => {}
            Some(group) => group.places.push(place),
            None => groups.push(Group {
                what: said.what.clone(),
                of: said.of.clone(),
                level,
                rule,
                problem,
                fix,
                places: vec![place],
            }),
        }
    }
    let mut sink = Sink::new(job.place());
    let mut seen: Vec<(&str, usize)> = Vec::new();
    for group in &groups {
        let count = match seen.iter_mut().find(|(what, _)| *what == group.what) {
            Some((_, count)) => {
                *count += 1;
                *count
            }
            None => {
                seen.push((&group.what, 1));
                1
            }
        };
        if count > MOST {
            continue;
        }
        let mut at = group.places[..group.places.len().min(PLACES)].join("; ");
        if group.places.len() > PLACES {
            at = format!("{at}; and {} more", group.places.len() - PLACES);
        }
        sink.add(group.level, group.rule, &at, &group.problem, group.fix);
    }
    for (what, count) in seen.iter().filter(|(_, count)| *count > MOST) {
        let of = groups.iter().find(|g| g.what == *what);
        let level = of.map_or(Level::Note, |g| g.level);
        let rule = of.map_or(Rule::Visible, |g| g.rule);
        let problem = format!("and {} more like this: {what}", count - MOST);
        sink.add(level, rule, "", problem, "look at the picture");
    }
    let seen: Vec<&str> = all
        .iter()
        .filter(|said| said.what == LAYOUT)
        .map(|said| said.of.as_str())
        .collect();
    for layout in job
        .layouts
        .iter()
        .filter(|one| !seen.contains(&one.as_str()))
    {
        let problem = format!("the layout \"{layout}\" is on none of these pictures");
        let fix = "add a preset with the settings that pick it; one that a small card picks needs a smaller size.min";
        sink.add(Level::Warning, Rule::Complete, "", problem, fix);
    }
    for (note, at, of) in notes {
        let problem = format!("{note}: {}", of.join(", "));
        sink.add(Level::Note, Rule::Visible, &at, problem, "");
    }
    let mut found = sink.findings;
    found.sort_by_key(|f| match f.level {
        Level::Error => 0,
        Level::Warning => 1,
        Level::Note => 2,
    });
    found
}

/// What there is to say when there is no picture.
pub fn without(job: &Job, problem: &str, fix: &str) -> Finding {
    Finding {
        rule: Rule::Stop,
        level: Level::Error,
        file: job.place(),
        at: String::new(),
        problem: problem.to_string(),
        fix: fix.to_string(),
    }
}
