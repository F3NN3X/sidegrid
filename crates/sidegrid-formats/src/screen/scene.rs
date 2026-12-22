//! Where a screen is read: the packages it may name, and its own pages.
use crate::explain::suggest;
use crate::finding::Level;
use crate::known::Known;
use crate::names::is_id;
use std::cell::RefCell;
use std::collections::BTreeSet;

/// The same for every screen of one package.
pub(crate) struct Around<'a> {
    /// The package being checked first, then Sidegrid's own, then the ones given.
    pub packages: Vec<&'a Known>,
    /// What the package being checked is called in a screen: `sidegrid`, `mine` or `publisher.name`.
    pub own: &'a str,
    pub in_package: bool,
    /// What a package says it needs. Only for a package.
    pub needs: Option<&'a BTreeSet<String>>,
    /// What isn't in `packages` can't be used at all, and nothing of it is known or told.
    pub is_all: bool,
}

/// One screen: its pages, and which packages it names.
pub(crate) struct Scene<'a> {
    pub around: &'a Around<'a>,
    pub pages: Vec<String>,
    used: RefCell<BTreeSet<String>>,
}

impl Around<'_> {
    /// A package, or Sidegrid's own files: neither can use what is the user's own.
    pub fn closed(&self) -> bool {
        self.in_package || self.own == "sidegrid"
    }

    /// How bad it is that a theme isn't there, or hasn't what was chosen of it. It can go or change after the user chose it: their
    /// screens can still be saved, and are drawn with what there is.
    pub fn without_theme(&self) -> Level {
        if self.closed() {
            Level::Error
        } else {
            Level::Warning
        }
    }
}

impl<'a> Scene<'a> {
    pub fn new(around: &'a Around<'a>, pages: Vec<String>) -> Self {
        Self {
            around,
            pages,
            used: RefCell::default(),
        }
    }

    /// A package the screen names. Gives it when it is known; a package that is not given is not checked.
    pub fn uses(&self, id: &str) -> Option<&'a Known> {
        if id != self.around.own && id != "sidegrid" {
            self.used.borrow_mut().insert(id.to_string());
        }
        self.around.packages.iter().find(|k| k.id == id).copied()
    }

    /// The same for one that the screen doesn't name itself: a widget on it was made from that.
    pub fn behind(&self, id: &str) -> Option<&'a Known> {
        self.around.packages.iter().find(|k| k.id == id).copied()
    }

    /// The packages named so far that are not the package itself or Sidegrid.
    pub fn used(&self) -> Vec<String> {
        self.used.borrow().iter().cloned().collect()
    }

    /// Whether this is a page of the screen.
    pub fn page(&self, id: &str) -> Result<(), (String, String)> {
        if self.pages.iter().any(|p| p == id) {
            return Ok(());
        }
        let all: Vec<&str> = self.pages.iter().map(String::as_str).collect();
        Err((
            format!("the screen has no page called \"{id}\""),
            suggest(id, &all),
        ))
    }

    /// How bad it is that this screen isn't there. The user can delete one that others of theirs open: those can still be saved, and
    /// such a touch does nothing.
    pub fn without(&self, screen: &str) -> Level {
        let own = screen.strip_prefix("mine/").filter(|part| is_id(part));
        match own.filter(|_| !self.around.closed()) {
            Some(_) => Level::Warning,
            None => Level::Error,
        }
    }

    /// Whether this is the name of a screen: in the form of a part's name, and there when the package is known.
    pub fn screen(&self, name: &str) -> Result<(), (String, String)> {
        let Some((package, part)) = name.split_once('/') else {
            return Err(form(name));
        };
        let fits = match package.split_once('.') {
            Some((publisher, short)) => is_id(publisher) && is_id(short),
            None => matches!(package, "sidegrid" | "mine"),
        };
        if !fits || !is_id(part) {
            return Err(form(name));
        }
        match self.uses(package) {
            Some(known) if !known.screens.contains_key(part) => {
                let all: Vec<&str> = known.screens.keys().map(String::as_str).collect();
                Err((
                    format!("{package} has no screen called \"{part}\""),
                    suggest(part, &all),
                ))
            }
            _ => Ok(()),
        }
    }
}

fn form(name: &str) -> (String, String) {
    (
        format!("\"{name}\" is not the name of a screen"),
        "write it as package/screen, such as sidegrid/starter".to_string(),
    )
}
