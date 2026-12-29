//! What of the user's own shows, reads or does something with a value, or with anything of a connection. A screen is asked for what its
//! widgets read too, page by page; everything else is looked through for the names it has. Those of packages don't count, as in the library.
use super::library::uses::{Use, apart, title};
use super::{Kind, Refused, Store, text};
use serde_json::Value;
use sidegrid_formats::screen;
use std::cell::RefCell;
use std::collections::BTreeSet;
use std::path::Path;

/// Whether the name of a value or a command is of what is asked about. A part that is only known while it runs is a `*`.
type Is<'a> = &'a dyn Fn(&str) -> bool;

/// What is written in these is for people, or names something else, such as an icon or a page: only what is in its braces is a value.
const TEXTS: [&str; 24] = [
    "about", "align", "apps", "drawing", "font", "format", "has", "hint", "icon", "id", "is",
    "kind", "label", "not", "note", "page", "screen", "severity", "source", "style", "text",
    "title", "type", "unit",
];
/// What is in this has the names of values as its keys.
const BY_NAME: &str = "values";

/// The names in a text that stands at `key`: itself, or those in its braces, as in `{cpu.load:label} of {mem.total}`.
fn names_in<'a>(key: &str, text: &'a str) -> impl Iterator<Item = &'a str> + use<'a> {
    let whole = Some(text).filter(|t| !TEXTS.contains(&key) && !t.contains(['{', ' ']));
    let parts = text.split('{').skip(1);
    let parts = parts.filter_map(|part| Some(part.split_once('}')?.0));
    let parts = parts.flat_map(|part| part.split(" of "));
    whole.into_iter().chain(parts).map(bare)
}

/// Without how it is written, and which of its readings it is: `cpu.load@max`.
fn bare(name: &str) -> &str {
    let name = name.split(':').next().unwrap_or_default();
    name.split('@').next().unwrap_or_default()
}

/// Whether anything in it names one. `source` is what `this` stands for in a widget.
fn has(value: &Value, source: Option<&str>, is: Is<'_>) -> bool {
    has_at("", value, source, is)
}

fn has_at(at: &str, value: &Value, source: Option<&str>, is: Is<'_>) -> bool {
    match value {
        Value::String(text) => names_in(at, text).any(|name| match name.strip_prefix("this.") {
            Some(own) => source.is_some_and(|source| {
                is(&format!("{source}.{own}")) || is(&format!("{source}.*.{own}"))
            }),
            None => is(name),
        }),
        Value::Array(all) => all.iter().any(|v| has_at(at, v, source, is)),
        Value::Object(map) => map
            .iter()
            .any(|(key, v)| (at == BY_NAME && is(bare(key))) || has_at(key, v, source, is)),
        _ => false,
    }
}

/// Whether an alert that came with a screen asks about one, or says it.
pub fn names(alert: &Value, is: Is<'_>) -> bool {
    ["when", "until", "text"]
        .iter()
        .any(|key| has_at(key, &alert[*key], None, is))
}

/// Whether what a display with this screen is given or may do has one.
fn shows(root: &Path, doc: Value, is: Is<'_>) -> bool {
    let uses = screen::shown(root, doc).uses;
    let commands = uses.commands.iter().map(|sent| sent.command.as_str());
    let values = uses.values.iter().map(|name| bare(name));
    values.chain(commands).any(is)
}

fn screen(root: &Path, own: Use, doc: &Value, is: Is<'_>) -> Option<Use> {
    let of_island = doc["island"]["rules"].as_array().into_iter().flatten();
    let rules = has(&doc["rules"], None, is) || of_island.into_iter().any(|r| has(r, None, is));
    let is_shown = shows(root, doc.clone(), is);
    if !rules && !is_shown {
        return None;
    }
    let (pages, rest) = apart(doc, "pages");
    let with = |page: &Value| {
        // Its size, and what it wears, but nothing that is on every page.
        let mut one = rest.clone();
        for key in ["pinned", "island", "background", "rules"] {
            one.as_object_mut().map(|one| one.remove(key));
        }
        one["pages"] = Value::Array(vec![page.clone()]);
        shows(root, one, is)
    };
    let on = pages.iter().filter(|page| is_shown && with(page));
    Some(Use {
        pages: on.filter_map(called).collect(),
        everywhere: is_shown && shows(root, rest, is),
        rules,
        template: doc["template"] == true,
        ..own
    })
}

/// What people call a page.
fn called(page: &Value) -> Option<String> {
    title(page).or_else(|| Some(page["id"].as_str()?.to_string()))
}

/// Whether any text or any name of a field in it is one.
fn any(value: &Value, is: &dyn Fn(&str) -> bool) -> bool {
    match value {
        Value::String(text) => is(text),
        Value::Array(all) => all.iter().any(|v| any(v, is)),
        Value::Object(map) => map.iter().any(|(key, v)| is(key) || any(v, is)),
        _ => false,
    }
}

impl Store {
    /// The names of all values that the user's own uses and that begin like one of these, each once.
    pub fn values_below(
        &self,
        fronts: &'static [&'static str],
    ) -> Result<BTreeSet<String>, Refused> {
        let found = RefCell::new(BTreeSet::new());
        // None is ever the one, so all of them are looked at.
        self.value_uses(&|name| {
            if fronts.iter().any(|front| name.starts_with(front)) {
                found.borrow_mut().insert(name.to_string());
            }
            false
        })?;
        Ok(found.into_inner())
    }

    /// What uses it, and what can't be read now, so nobody knows.
    pub fn value_uses(&self, is: Is<'_>) -> Result<(Vec<Use>, Vec<Use>), Refused> {
        self.uses_of(&|kind, own, found| match kind {
            Kind::Screens => screen(&self.root, own, found, is),
            Kind::Displays => has(&found["gestures"], None, is).then_some(own),
            _ => has(found, found["source"].as_str(), is).then_some(own),
        })
    }

    /// What has a widget, a theme or a screen of this package, or anything of its plugin. Also what is switched off, or the package gone.
    pub fn package_uses(&self, id: &str) -> Result<(Vec<Use>, Vec<Use>), Refused> {
        let (part, name) = (format!("{id}/"), format!("pkg.{id}"));
        let is_of_it = |text: &str| {
            let mut after = text
                .match_indices(&name)
                .map(|(at, own)| &text[at + own.len()..]);
            text.starts_with(&part) || after.any(|rest| rest.is_empty() || rest.starts_with('.'))
        };
        self.uses_of(&|kind, own, found| {
            let found = match kind {
                Kind::Displays => &found["gestures"],
                _ => found,
            };
            if !any(found, &is_of_it) {
                return None;
            }
            if kind != Kind::Screens {
                return Some(own);
            }
            let (pages, rest) = apart(found, "pages");
            let on = pages.iter().filter(|page| any(page, &is_of_it));
            Some(Use {
                pages: on.filter_map(called).collect(),
                everywhere: any(&rest, &is_of_it),
                template: found["template"] == true,
                ..own
            })
        })
    }

    /// Looks through all that is the user's own with `is_one`, an alert and a display at a time.
    fn uses_of(
        &self,
        is_one: &dyn Fn(Kind, Use, &Value) -> Option<Use>,
    ) -> Result<(Vec<Use>, Vec<Use>), Refused> {
        let (mut uses, mut unsure) = (Vec::new(), Vec::new());
        let _inside = self.enter();
        for kind in [
            Kind::Screens,
            Kind::Widgets,
            Kind::Pieces,
            Kind::Themes,
            Kind::Changes,
            Kind::Alerts,
            Kind::Displays,
            Kind::Scenes,
        ] {
            for (doc, bytes) in self.each(kind)? {
                let own = Use {
                    kind: kind.word(),
                    id: Some(doc.id().to_string()).filter(|id| !id.is_empty()),
                    ..Use::default()
                };
                let found = bytes.and_then(|b| text::usable(&b, doc.format()).ok());
                let Some(found) = found else {
                    unsure.push(own);
                    continue;
                };
                let titled = |of: &Value| Use {
                    title: title(of),
                    ..own.clone()
                };
                match kind {
                    Kind::Alerts | Kind::Displays | Kind::Scenes => {
                        let (all, _) = apart(&found, kind.word());
                        uses.extend(all.iter().filter_map(|one| {
                            let own = Use {
                                id: one["id"].as_str().map(str::to_string),
                                ..titled(one)
                            };
                            is_one(kind, own, one)
                        }));
                    }
                    _ => uses.extend(is_one(kind, titled(&found), &found)),
                }
            }
        }
        Ok((uses, unsure))
    }
}

#[test]
fn the_names_in_a_text() {
    let all = |text| names_in("value", text).collect::<Vec<_>>();
    assert_eq!(all("cpu.load@max"), ["cpu.load"]);
    assert_eq!(
        all("{mem.used of mem.total:short}, {cpu.name:label}"),
        ["mem.used", "mem.total", "cpu.name"]
    );
    assert_eq!(all("Two words"), Vec::<&str>::new());

    let has = |doc: Value| has(&doc, None, &|name| name == "calendar");
    assert!(!has(
        serde_json::json!({ "icon": "calendar", "tap": [{ "page": "calendar" }], "calendar": {} })
    ));
    for doc in [
        serde_json::json!({ "icon": "{calendar}" }),
        serde_json::json!({ "repeat": "calendar" }),
        serde_json::json!({ "values": { "calendar": {} } }),
    ] {
        assert!(has(doc.clone()), "{doc}");
    }
}
