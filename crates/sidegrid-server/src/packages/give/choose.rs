//! What of a screen goes to everybody only when the user says yes to it: each picture, each web address, each alert, and what a touch does
//! with the PC. To begin with none of it goes.
use super::{Made, Making};
use crate::packages::Not;
use crate::store::{Kind, disk};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sidegrid_formats::private::Open;
use std::collections::{BTreeMap, BTreeSet};

/// What the user said yes to, by the ids that each was told with, and who made it when somebody else did.
pub type Chosen = BTreeMap<String, String>;

struct Choice {
    kind: &'static str,
    /// What it is, as the user knows it.
    say: String,
    places: BTreeSet<String>,
    goes: bool,
    /// Where the studio has the picture from.
    from: Option<String>,
    /// What the picture is called in the package.
    file: Option<String>,
}

/// All there is to say yes to, by ids that stay the same as long as the thing does.
#[derive(Default)]
pub struct Choices(BTreeMap<String, Choice>);

/// The studio can say no longer id than about this.
const LONGEST_ID: usize = 1000;
/// So many places of a text are named.
const MOST_PLACES: usize = 3;

fn all_of(places: &BTreeSet<String>) -> String {
    let named: Vec<&str> = places.iter().map(String::as_str).collect();
    let named: Vec<&str> = named.into_iter().filter(|own| !own.is_empty()).collect();
    let more = named.len().saturating_sub(MOST_PLACES);
    let shown = named[..named.len() - more].join(", ");
    if more > 0 {
        format!("{shown} and {more} more")
    } else {
        shown
    }
}

fn is_video(file: &str) -> bool {
    file.ends_with(".mp4") || file.ends_with(".webm")
}

impl Choices {
    /// These too. What is in both was found in more places.
    pub fn append(&mut self, more: &mut Self) {
        for (id, mut other) in std::mem::take(&mut more.0) {
            match self.0.get_mut(&id) {
                Some(own) => {
                    own.places.append(&mut other.places);
                    own.from = own.from.take().or(other.from);
                    own.file = own.file.take().or(other.file);
                }
                None => _ = self.0.insert(id, other),
            }
        }
    }

    /// Those that the user didn't say yes to.
    pub fn unsaid(&self) -> Vec<String> {
        let all = self.0.iter().filter(|(_, own)| !own.goes);
        all.map(|(id, _)| id.clone()).collect()
    }

    /// Notes it, and says whether it goes.
    fn add(
        &mut self,
        chosen: &Chosen,
        id: String,
        (kind, say): (&'static str, &str),
        at: &str,
    ) -> &mut Choice {
        let goes = chosen.contains_key(&id);
        let own = self.0.entry(id).or_insert_with(|| Choice {
            kind,
            say: say.into(),
            places: BTreeSet::new(),
            goes,
            from: None,
            file: None,
        });
        own.places.insert(at.into());
        own
    }

    pub fn ask(
        &mut self,
        chosen: &Chosen,
        what: Open,
        (name, title): (&str, &str),
        at: &str,
    ) -> bool {
        let kind = match what {
            Open::Web => "web",
            Open::Touch => "touch",
        };
        let id = match name.len() > LONGEST_ID {
            true => disk::hex(&Sha256::digest(name)),
            false => name.to_string(),
        };
        self.add(chosen, format!("{kind} {id}"), (kind, title), at)
            .goes
    }

    pub fn alert(&mut self, chosen: &Chosen, id: &str, title: &str) -> bool {
        self.add(chosen, format!("alert {id}"), ("alert", title), "")
            .goes
    }

    /// The name of who made it, when it goes. `new`: what it is called in the package, and `at`: where it is, when that isn't the screen.
    pub fn picture<'a>(
        &mut self,
        chosen: &'a Chosen,
        (kind, of): (Kind, &str),
        name: &str,
        (new, at): (&str, &str),
    ) -> Option<&'a str> {
        let library = name.strip_prefix("mine/");
        let id = match library {
            Some(_) => format!("picture {name}"),
            None => format!("picture {} {of} {name}", kind.word()),
        };
        let say = name.rsplit('/').next().unwrap_or(name);
        let what = if is_video(new) { "video" } else { "picture" };
        let own = self.add(chosen, id.clone(), (what, say), at);
        own.from = match library {
            Some(own) => Some(format!("/api/library/{own}")),
            None if kind == Kind::Screens => Some(format!("/api/screens/{of}/{name}")),
            None if kind == Kind::Themes => Some(format!("/api/themes/{of}/{name}")),
            None => None,
        };
        own.file = own
            .goes
            .then(|| new.to_string())
            .filter(|_| kind == Kind::Screens);
        chosen.get(&id).map(String::as_str)
    }

    /// Each as `WireSendChoice`.
    pub fn told(self) -> Vec<Value> {
        let one = |(id, own): (String, Choice)| {
            let mut told = json!({ "id": id, "kind": own.kind, "say": own.say, "goes": own.goes });
            let places = all_of(&own.places);
            let more = [
                ("more", Some(places).filter(|places| !places.is_empty())),
                ("from", own.from),
                ("file", own.file),
            ];
            for (key, value) in more {
                if let Some(value) = value {
                    told[key] = value.into();
                }
            }
            told
        };
        self.0.into_iter().map(one).collect()
    }
}

/// The texts, each as `WireMay`.
pub fn lines(all: BTreeMap<String, BTreeSet<String>>) -> Vec<Value> {
    let one = |(text, places): (String, BTreeSet<String>)| {
        let places = all_of(&places);
        match places.is_empty() {
            true => json!({ "say": text }),
            false => json!({ "say": text, "more": places }),
        }
    };
    all.into_iter().map(one).collect()
}

impl Making<'_> {
    /// What came in a file from somebody else is theirs, and only they can give it to everybody.
    pub(super) fn is_all_theirs(&self, made: &Made) -> Result<(), Not> {
        let widgets = made.widgets.keys().map(|name| ("widget", name));
        let themes = made.themes.keys().map(|(name, _)| ("theme", name));
        for (what, name) in widgets.chain(themes) {
            let package = name.split('/').next().unwrap_or_default();
            if let Some(from) = self.shared.get(package) {
                return Err(Not::Say(format!(
                    "It has a {what} from the shared file “{from}” that somebody else gave you, and only they can send that to Themely. Take it out of the screen first."
                )));
            }
        }
        Ok(())
    }
}
