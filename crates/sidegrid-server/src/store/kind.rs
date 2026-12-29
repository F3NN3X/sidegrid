//! What the store keeps, and where each document lies. A name from outside becomes a path only here.
use super::{Refused, disk};
use serde_json::{Value, json};
use sidegrid_formats::{Place, names};
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Settings,
    Displays,
    Connections,
    Alerts,
    Scenes,
    /// The tags of the files in the library.
    Library,
    Screens,
    Widgets,
    /// A shared part, which widgets of the user's own have in them.
    Pieces,
    Themes,
    /// What the user changed about a theme, a file per theme. Its id is the package and the theme: `sidegrid/classic`.
    Changes,
}

impl Kind {
    pub const ALL: [Self; 11] = [
        Self::Settings,
        Self::Displays,
        Self::Connections,
        Self::Alerts,
        Self::Scenes,
        Self::Library,
        Self::Screens,
        Self::Widgets,
        Self::Pieces,
        Self::Themes,
        Self::Changes,
    ];

    /// What it is called in an address and in the data folder.
    pub fn word(self) -> &'static str {
        match self {
            Self::Settings => "settings",
            Self::Displays => "displays",
            Self::Connections => "connections",
            Self::Alerts => "alerts",
            Self::Scenes => "scenes",
            Self::Library => "library",
            Self::Screens => "screens",
            Self::Widgets => "widgets",
            Self::Pieces => "pieces",
            Self::Themes => "themes",
            Self::Changes => "changes",
        }
    }

    /// What it is to the user, in a sentence.
    pub fn said(self) -> &'static str {
        match self {
            Self::Settings => "the settings",
            Self::Displays => "your displays",
            Self::Connections => "your connections",
            Self::Alerts => "your alerts",
            Self::Scenes => "your scenes",
            Self::Library => "the tags of your library",
            Self::Screens => "this screen",
            Self::Widgets => "this widget",
            Self::Pieces => "this shared part",
            Self::Themes => "this theme",
            Self::Changes => "your changes to this theme",
        }
    }

    /// The format it is held to.
    pub fn format(self) -> &'static str {
        match self {
            Self::Screens => Place::Screen("").title(),
            Self::Widgets => Place::Widget("").title(),
            Self::Pieces => Place::Piece("").title(),
            Self::Themes => Place::Theme("").title(),
            Self::Changes => Place::Changes("", "").title(),
            single => Place::State(single.word()).title(),
        }
    }

    pub fn named(word: &str) -> Result<Self, Refused> {
        let found = Self::ALL.into_iter().find(|k| k.word() == word);
        found.ok_or(Refused::Missing)
    }

    /// Whether another PC that edits may read and change it. Every kind has to be decided here.
    pub fn is_for_editors(self) -> bool {
        match self {
            Self::Screens
            | Self::Widgets
            | Self::Pieces
            | Self::Themes
            | Self::Changes
            | Self::Library => true,
            Self::Settings | Self::Displays | Self::Connections | Self::Alerts | Self::Scenes => {
                false
            }
        }
    }

    /// Whether there are many of it, each with a name.
    pub fn many(self) -> bool {
        self.is_item() || self == Self::Changes
    }

    /// Whether each one is a folder that can be thrown away.
    pub fn is_item(self) -> bool {
        matches!(
            self,
            Self::Screens | Self::Widgets | Self::Pieces | Self::Themes
        )
    }
}

/// Whether a document of this kind can have this id.
fn fits(kind: Kind, id: &str) -> bool {
    let is_name = |name: &str| names::is_id(name) && !names::device(name);
    if kind != Kind::Changes {
        return is_name(id);
    }
    let Some((package, theme)) = id.split_once('/') else {
        return false;
    };
    let is_package = match package.split_once('.') {
        Some((publisher, name)) => is_name(publisher) && is_name(name),
        None => matches!(package, "sidegrid" | "mine"),
    };
    is_package && is_name(theme)
}

/// The documents of a kind whose names are in this folder, before `end`. The changes to the themes of a package have a folder of
/// their own there.
pub fn listed(root: &Path, folder: &Path, kind: Kind, end: &str) -> io::Result<Vec<Doc>> {
    let mut names = disk::names(root, folder)?;
    if kind == Kind::Changes {
        let mut inside = Vec::new();
        for package in names {
            let folder = folder.join(&package);
            if folder.is_dir() && !disk::has_link(root, &folder) {
                let files = disk::names(root, &folder)?.into_iter();
                inside.extend(files.map(|file| format!("{package}/{file}")));
            }
        }
        names = inside;
    }
    let ids = names.iter().filter_map(|name| name.strip_suffix(end));
    Ok(ids.filter_map(|id| Doc::new(kind, Some(id)).ok()).collect())
}

/// One document. Its id is checked when this is made, so its path stays in the data folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Doc {
    pub kind: Kind,
    id: Option<String>,
}

impl Doc {
    pub fn new(kind: Kind, id: Option<&str>) -> Result<Self, Refused> {
        match id {
            Some(_) if !kind.many() => return Err(Refused::Missing),
            Some(id) if !fits(kind, id) => return Err(Refused::Name),
            None if kind.many() => return Err(Refused::Name),
            _ => {}
        }
        let id = id.map(str::to_string);
        Ok(Self { kind, id })
    }

    /// The document whose file this is, by its path from the data folder down in small letters.
    pub fn at(path: &str) -> Option<Self> {
        let parts: Vec<&str> = path.split('/').collect();
        let doc = match parts.as_slice() {
            ["state", file] => {
                let kind = Kind::named(file.strip_suffix(".json")?).ok()?;
                Self::new(kind, None)
            }
            ["mine", "changes", package, file] => {
                let id = format!("{package}/{}", file.strip_suffix(".json")?);
                Self::new(Kind::Changes, Some(&id))
            }
            ["mine", kind, id, _] => Self::new(Kind::named(kind).ok()?, Some(id)),
            _ => return None,
        };
        doc.ok().filter(|doc| doc.place().file() == path)
    }

    /// Its kind and its id as one name for a file.
    pub fn name(&self) -> String {
        match &self.id {
            Some(id) => format!("{}+{}", self.kind.word(), id.replace('/', "+")),
            None => self.kind.word().to_string(),
        }
    }

    /// The document with this name.
    pub fn named(name: &str) -> Option<Self> {
        let (kind, id) = match name.split_once('+') {
            Some((kind, id)) => (kind, Some(id.replacen('+', "/", 1))),
            None => (name, None),
        };
        Self::new(Kind::named(kind).ok()?, id.as_deref()).ok()
    }

    /// Its id, or nothing for the kinds there is one of.
    pub fn id(&self) -> &str {
        self.id.as_deref().unwrap_or_default()
    }

    /// The place the checker knows it by.
    pub fn place(&self) -> Place<'_> {
        match self.kind {
            Kind::Screens => Place::Screen(self.id()),
            Kind::Widgets => Place::Widget(self.id()),
            Kind::Pieces => Place::Piece(self.id()),
            Kind::Themes => Place::Theme(self.id()),
            Kind::Changes => {
                let (package, theme) = self.id().split_once('/').unwrap_or_default();
                Place::Changes(package, theme)
            }
            single => Place::State(single.word()),
        }
    }

    /// The format it is held to.
    pub fn format(&self) -> &'static str {
        self.kind.format()
    }

    pub fn file(&self, root: &Path) -> PathBuf {
        root.join(self.place().file())
    }

    /// What is moved when it is thrown away or put aside: the folder of a screen, and otherwise the file.
    pub fn whole(&self, root: &Path) -> PathBuf {
        let file = self.file(root);
        match file.parent() {
            Some(folder) if self.kind.is_item() => folder.to_path_buf(),
            _ => file,
        }
    }

    /// What the user changed in it, when it is a theme of theirs: that goes and comes back with it.
    pub fn changes(&self) -> Option<Self> {
        let is_theme = self.kind == Kind::Themes;
        let id = is_theme.then(|| format!("mine/{}", self.id()))?;
        Self::new(Kind::Changes, Some(&id)).ok()
    }

    /// Whether it says what was changed in a theme of the user's that isn't there.
    pub fn is_of_no_theme(&self, root: &Path) -> bool {
        let theme = self.id().strip_prefix("mine/");
        let theme = theme.filter(|_| self.kind == Kind::Changes);
        let theme = theme.and_then(|id| Self::new(Kind::Themes, Some(id)).ok());
        theme.is_some_and(|theme| disk::is_missing(&theme.whole(root)))
    }

    /// What is used when there is no file.
    pub fn default(&self) -> Option<Value> {
        match self.kind {
            Kind::Settings => Some(json!({ "format": 1 })),
            Kind::Displays => Some(json!({ "format": 1, "displays": [] })),
            Kind::Connections => Some(json!({ "format": 1, "connections": [] })),
            Kind::Alerts => Some(json!({ "format": 1, "alerts": [] })),
            Kind::Scenes => Some(json!({ "format": 1, "scenes": [] })),
            Kind::Library => Some(json!({ "format": 1, "files": [] })),
            _ => None,
        }
    }
}
