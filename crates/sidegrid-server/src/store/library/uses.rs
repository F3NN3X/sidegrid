//! What uses the files of the library: every document of the user's own is looked through for their names. One that names a file in a
//! place where it is never shown counts too. Those of packages don't: they never get a file of the user's.
use crate::store::{Doc, Kind};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// Something that uses a file. For a screen also where.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct Use {
    pub kind: &'static str,
    pub id: Option<String>,
    pub title: Option<String>,
    pub pages: Vec<String>,
    pub everywhere: bool,
    pub template: bool,
    /// Its rules ask for it. Said of a value only.
    pub rules: bool,
}

#[derive(Default)]
pub struct Uses {
    /// By the file's name in small letters: Windows makes no difference.
    by: BTreeMap<String, Vec<Use>>,
    /// The documents nobody can read now.
    pub unsure: Vec<Use>,
}

impl Uses {
    pub fn of(&self, file: &str) -> &[Use] {
        self.by.get(&file.to_lowercase()).map_or(&[], Vec::as_slice)
    }

    /// Notes what this document names. None: it can't be read.
    pub fn look(&mut self, doc: &Doc, found: Option<&Value>) {
        // Its own names for the files are no use of them, so it doesn't matter either when it can't be read.
        if doc.kind == Kind::Library {
            return;
        }
        let own = Use {
            kind: doc.kind.word(),
            id: Some(doc.id().to_string()).filter(|id| !id.is_empty()),
            ..Use::default()
        };
        let Some(found) = found else {
            self.unsure.push(own);
            return;
        };
        let own = Use {
            title: title(found),
            template: doc.kind == Kind::Screens && found["template"] == true,
            ..own
        };
        // In a theme of the user's own it is one that lies in the theme.
        let has_fonts = matches!(doc.kind, Kind::Screens | Kind::Changes);
        match doc.kind {
            Kind::Screens => self.screen(own, found),
            Kind::Alerts => {
                let (alerts, rest) = apart(found, "alerts");
                self.note(&names(&rest, false), &own);
                for alert in alerts {
                    let one = Use {
                        id: alert["id"].as_str().map(str::to_string),
                        title: title(alert),
                        ..own.clone()
                    };
                    self.note(&names(alert, false), &one);
                }
            }
            _ => self.note(&names(found, has_fonts), &own),
        }
    }

    fn screen(&mut self, own: Use, found: &Value) {
        let (pages, rest) = apart(found, "pages");
        let everywhere = names(&rest, true);
        let mut all: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for page in pages {
            let called = title(page).or_else(|| page["id"].as_str().map(str::to_string));
            for name in names(page, true) {
                let on = all.entry(name).or_default();
                on.extend(called.clone());
            }
        }
        for name in &everywhere {
            all.entry(name.clone()).or_default();
        }
        for (name, pages) in all {
            let everywhere = everywhere.contains(&name);
            let one = Use {
                pages,
                everywhere,
                ..own.clone()
            };
            self.by.entry(name).or_default().push(one);
        }
    }

    fn note(&mut self, names: &BTreeSet<String>, own: &Use) {
        for name in names {
            let all = self.by.entry(name.clone()).or_default();
            all.push(own.clone());
        }
    }

    /// Every name that is in use, also of a file that isn't there.
    pub fn names(&self) -> impl Iterator<Item = &String> {
        self.by.keys()
    }
}

pub(in crate::store) fn title(value: &Value) -> Option<String> {
    let title = value["title"].as_str().filter(|title| !title.is_empty());
    title.map(str::to_string)
}

/// What is in this list, and the document without it.
pub(in crate::store) fn apart<'a>(doc: &'a Value, list: &str) -> (&'a [Value], Value) {
    let mut rest = doc.clone();
    if let Some(rest) = rest.as_object_mut() {
        rest.remove(list);
    }
    let all = doc[list].as_array().map_or(&[][..], Vec::as_slice);
    (all, rest)
}

/// The files that are named anywhere in it, in small letters.
fn names(value: &Value, has_fonts: bool) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    gather(value, has_fonts, &mut found);
    found
}

fn gather(value: &Value, has_fonts: bool, found: &mut BTreeSet<String>) {
    match value {
        Value::String(text) => {
            // A widget or a theme of the user's is called like this too, and no file has such a name: it has an ending.
            found.extend(text.strip_prefix("mine/").map(str::to_lowercase));
        }
        Value::Array(all) => all.iter().for_each(|v| gather(v, has_fonts, found)),
        Value::Object(map) => {
            for (key, item) in map {
                if let Some(font) = item.as_str().filter(|_| has_fonts && key == "font") {
                    let font = font.strip_prefix("mine/").unwrap_or(font);
                    found.insert(format!("{}.woff2", font.to_lowercase()));
                }
                gather(item, has_fonts, found);
            }
        }
        _ => {}
    }
}
