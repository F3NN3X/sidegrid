//! What a package's widgets reach, as the checker finds it while it resolves their names. The access list is made from this,
//! so it can only say what the checker itself understood.
use crate::names::{Found, PLUGIN};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Default)]
pub struct Used {
    /// Values that ask before a widget of a package may show them: the name they are declared under, and their label.
    pub private: BTreeMap<String, String>,
    /// Commands of Sidegrid's own sources: the command, the source's title and the command's title.
    pub commands: BTreeMap<String, (String, String)>,
    /// Of those, what the widgets of Sidegrid do on the screens of the package. Some of that the package can't do itself.
    pub lent: BTreeSet<String>,
    /// Web pages by id: a short name and a sentence.
    pub webs: BTreeMap<String, (String, String)>,
    /// Every value by the name it is read as. One part of a name that is only known while it runs is a `*`.
    pub names: BTreeSet<String>,
    /// The lists of which single rows are read, with the key of each.
    pub rows: BTreeSet<(String, String)>,
    /// Those of `names` that are read as they are, and not only a row of them.
    pub wholes: BTreeSet<String>,
    /// Every command that is sent, with what it is given.
    pub sent: Vec<Sent>,
    /// The screens that are shown by a touch.
    pub screens: BTreeSet<String>,
    /// What still follows on the same touch, once another screen is there.
    pub follows: Vec<Follow>,
    /// The pictures from the internet that a card gives its widget, as they are written.
    pub pictures: BTreeSet<String>,
    /// The settings of the package's own widgets that whatever is typed in is read from, as `widget/setting`.
    pub typed: BTreeSet<(Typed, String)>,
}

/// What is said of a widget that shows a page from its settings: a preset or a screen can choose one too.
pub(crate) const PAGES: &str = "Shows web pages that you or the package choose.";

/// What a text in a setting is read as.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Typed {
    /// The name of a value.
    Value,
    Picture,
    Screen,
    /// A web page, or the host of one.
    Page,
    /// A part of an address whose host is written out.
    Address,
}

/// A command as it is written in one place.
#[derive(Debug, Clone, PartialEq)]
pub struct Sent {
    pub command: String,
    /// What it is given. What it takes and isn't given there is not in it.
    pub with: BTreeMap<String, Given>,
    /// The card it is sent from, by its id. None: from a key of a rail or the island, or from something else that is no card.
    pub card: Option<String>,
    /// It is sent from a row, which is of one connection when the card shows several.
    pub of_row: bool,
}

/// What is done after a touch did something that can show another screen, in the order it is done.
#[derive(Debug, Clone, PartialEq)]
pub struct Follow {
    pub after: Next,
    pub then: Vec<Next>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Next {
    /// One of these commands is sent. There are several when a card is for several connections.
    Sent(Vec<Sent>),
    /// And another screen is shown.
    Screen(String),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Given {
    /// This and nothing else.
    This(Value),
    /// What a row or a finger says while it runs.
    Any,
}

impl Used {
    /// Takes in what was noted apart, each value and command under the names that `named` gives it.
    pub(crate) fn take_in(&mut self, own: Self, named: impl Fn(&str) -> Vec<String>) {
        for (key, label) in own.private {
            let all = named(&key).into_iter();
            self.private.extend(all.map(|name| (name, label.clone())));
        }
        self.names.extend(own.names.iter().flat_map(|n| named(n)));
        self.wholes.extend(own.wholes.iter().flat_map(|n| named(n)));
        for (list, key) in own.rows {
            let all = named(&list).into_iter();
            self.rows.extend(all.map(|list| (list, key.clone())));
        }
        let all = |sent: &Sent| -> Vec<Sent> {
            let all = named(&sent.command).into_iter();
            all.map(|command| Sent {
                command,
                ..sent.clone()
            })
            .collect()
        };
        self.sent.extend(own.sent.iter().flat_map(&all));
        let next = |next: Next| match next {
            Next::Sent(sent) => Next::Sent(sent.iter().flat_map(&all).collect()),
            screen => screen,
        };
        self.follows
            .extend(own.follows.into_iter().map(|follow| Follow {
                after: next(follow.after),
                then: follow.then.into_iter().map(next).collect(),
            }));
        self.commands.extend(own.commands);
        self.webs.extend(own.webs);
        self.screens.extend(own.screens);
        self.pictures.extend(own.pictures);
        self.typed.extend(own.typed);
    }

    /// A value that was read.
    pub fn value(&mut self, (_, key, def): Found<'_>) {
        if def.get("private") != Some(&Value::Bool(true)) {
            return;
        }
        let label = def.get("label").and_then(Value::as_str).unwrap_or(key);
        self.private.insert(key.to_string(), label.to_string());
    }

    /// A command that was sent. The plugin's own are listed from its file.
    pub fn command(&mut self, (source, key, def): Found<'_>, source_title: &str) {
        if source == PLUGIN {
            return;
        }
        let title = def.get("title").and_then(Value::as_str).unwrap_or(key);
        self.commands.insert(
            key.to_string(),
            (source_title.to_string(), title.to_string()),
        );
    }

    pub fn web(&mut self, id: String, title: String, detail: String) {
        self.webs.insert(id, (title, detail));
    }
}
