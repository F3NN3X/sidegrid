//! The `view.js` of the user's own widgets. Nobody else writes in somebody's program, so what it calls by a name from before is only said.
use crate::store::disk;
use std::path::Path;

/// In what has the first word, the second is called the third now.
const NAMES: [(&str, &str, &str); 7] = [
    ("meter", "hold", "linger"),
    ("meter", "scale", "axis"),
    ("spectrum", "hold", "linger"),
    ("web", "every", "minutes"),
    ("share", "by", "of"),
    ("clock", "seconds", "showSeconds"),
    ("set", "set", "remember"),
];

/// What to say of the script of a widget, by the folder it is in. None when it has none, or nothing old in it.
pub fn say(root: &Path, folder: &Path, name: &str) -> Option<String> {
    let script = disk::read(root, &folder.join("view.js")).ok()??;
    let old = old_in(&String::from_utf8(script).ok()?);
    let each = old.iter().map(|(old, now)| format!("{old} is {now} now"));
    let each: Vec<_> = each.collect();
    (!each.is_empty()).then(|| {
        let names = each.join(", ");
        format!(
            "the view.js of {name} has old names, and shows nothing until they are changed: {names}"
        )
    })
}

/// What is written as an object, with the names in it. It is no parser of programs: a name is what stands before a colon.
fn old_in(script: &str) -> Vec<(&'static str, &'static str)> {
    let mut found = Vec::new();
    let mut open: Vec<Vec<(&str, bool)>> = Vec::new();
    let mut rest = script;
    while let Some(c) = rest.chars().next() {
        let long = match c {
            '"' | '\'' | '`' => text(rest, c),
            '/' if rest.starts_with("//") => rest.find('\n').unwrap_or(rest.len()),
            '/' if rest.starts_with("/*") => rest.find("*/").map_or(rest.len(), |end| end + 2),
            _ => word(rest),
        };
        let (name, after) = rest.split_at(long.max(c.len_utf8()));
        rest = after;
        match c {
            '{' => open.push(Vec::new()),
            '}' => found.extend(open.pop().iter().flat_map(|names| old_of(names))),
            _ => {}
        }
        let value = after.trim_start().strip_prefix(':').map(str::trim_start);
        if let (Some(value), Some(names)) = (value, open.last_mut()) {
            names.push((name.trim_matches(['"', '\'', '`']), value.starts_with('{')));
        }
    }
    found.sort_unstable();
    found.dedup();
    found
}

fn text(script: &str, mark: char) -> usize {
    let mut is_escaped = false;
    let end = script.char_indices().skip(1).find(|(_, c)| {
        let is_end = *c == mark && !is_escaped;
        is_escaped = *c == '\\' && !is_escaped;
        is_end
    });
    end.map_or(script.len(), |(at, _)| at + mark.len_utf8())
}

fn word(script: &str) -> usize {
    let is_other = |c: char| !c.is_alphanumeric() && c != '_' && c != '$';
    script.find(is_other).unwrap_or(script.len())
}

fn old_of(names: &[(&str, bool)]) -> Vec<(&'static str, &'static str)> {
    let has = |word: &str| names.iter().any(|(name, _)| *name == word);
    let is_old = |of: &str, old: &str| match of {
        // As an action it is alone, and what is remembered is in it.
        "set" => matches!(names, [("set", true)]),
        _ => has(of) && has(old),
    };
    let old = NAMES.iter().filter(|(of, old, _)| is_old(of, old));
    old.map(|(_, old, now)| (*old, *now)).collect()
}

#[test]
fn a_name_from_before_is_found_where_it_is_one_and_nowhere_else() {
    let old = r#"
        // { meter: 1, hold: 2 }
        export function view(w) {
          const hold = { hold: 2, note: "{ meter: 1, hold: 2 }" };
          return { col: [
            { "meter": `a.${w.set.a}`, hold: 1, 'scale': true },
            { text: "x", tap: { set: { picked: "a" } } },
          ] };
        }"#;
    let found = [("hold", "linger"), ("scale", "axis"), ("set", "remember")];
    assert_eq!(old_in(old), found);
    let now = r#"const a = { set: 1 }, b = { set: { c: 1 }, meter: 2 };
        export const view = (w) => ({ col: [{ meter: "a", linger: 1 }, { text: "b", hold: { page: "c" } }] });"#;
    assert_eq!(old_in(now), []);
}
