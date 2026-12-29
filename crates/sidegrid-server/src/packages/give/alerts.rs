//! The alerts that go with a screen or a page. One says when it comes and what it says. Which programs may be read for it, and what is
//! allowed on this PC, is of this PC and stays here.
use super::super::wrap::named;
use super::{Line, Made, Making, text};
use crate::packages::Not;
use crate::store::{Doc, Kind};
use serde_json::{Value, json};
use std::collections::BTreeSet;

/// Which ones the user gives with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Which {
    /// Those that name the screen, or a page or a card in the file.
    Own,
    All,
}

/// What is in the file, by the ids that are used here.
struct Here<'a> {
    screen: &'a str,
    /// Only a page of it goes.
    is_page: bool,
    pages: BTreeSet<&'a str>,
    cards: BTreeSet<&'a str>,
}

fn ids<'a>(all: impl Iterator<Item = &'a Value>) -> BTreeSet<&'a str> {
    all.filter_map(|one| one["id"].as_str()).collect()
}

fn list<'a>(of: &'a Value, key: &str) -> &'a [Value] {
    of[key].as_array().map_or(&[], Vec::as_slice)
}

impl<'a> Here<'a> {
    fn new(screen: &'a str, is_page: bool, doc: &'a Value) -> Self {
        let cards = list(doc, "pages").iter().flat_map(|p| list(p, "cards"));
        Self {
            screen,
            is_page,
            pages: ids(list(doc, "pages").iter()),
            cards: ids(cards.chain(list(doc, "pinned"))),
        }
    }

    /// Whether it can come on this screen.
    fn is_for(&self, alert: &Value) -> bool {
        let screens = list(alert, "screens");
        screens.is_empty() || screens.iter().any(|name| name == self.screen)
    }

    /// Whether the page it goes to is in the file.
    fn goes(&self, alert: &Value) -> bool {
        let go = &alert["go"];
        let is_it = match go["screen"].as_str() {
            Some(screen) => screen == self.screen,
            None => self.is_for(alert),
        };
        is_it && go["page"].as_str().is_some_and(|p| self.pages.contains(p))
    }

    fn lights(&self, alert: &Value) -> bool {
        let mut cards = list(alert, "highlight").iter().filter_map(Value::as_str);
        self.is_for(alert) && cards.any(|card| self.cards.contains(card))
    }

    fn is_own(&self, alert: &Value) -> bool {
        let is_named = !self.is_page && !list(alert, "screens").is_empty() && self.is_for(alert);
        is_named || self.goes(alert) || self.lights(alert)
    }

    /// Takes out what is not in the file, and the programs. Without those it is off: nobody said yet whose notifications it shows.
    fn fit(&self, alert: &mut Value) {
        let (goes, lights) = (self.goes(alert), self.lights(alert));
        let Some(own) = alert.as_object_mut() else {
            return;
        };
        if !goes {
            own.remove("go");
        }
        if let Some(Value::Array(cards)) = own.get_mut("highlight") {
            cards.retain(|card| lights && card.as_str().is_some_and(|c| self.cards.contains(c)));
            if cards.is_empty() {
                own.remove("highlight");
            }
        }
        if own.contains_key("screens") {
            own.insert("screens".into(), json!([self.screen]));
        }
        let notice = own.get_mut("notice").and_then(Value::as_object_mut);
        let had = notice.is_some_and(|notice| {
            let gone = ["apps", "without"].map(|key| notice.remove(key));
            gone.iter().flatten().any(|names| *names != json!([]))
        });
        if had {
            own.insert("off".into(), true.into());
        }
    }
}

impl Making<'_> {
    /// Puts them in the screen, with the ids that are used here still.
    pub(super) fn bring_alerts(&self, made: &mut Made, doc: &mut Value) -> Result<(), Not> {
        doc.as_object_mut().map(|doc| doc.remove("alerts"));
        let Some(which) = self.wanted.alerts else {
            return Ok(());
        };
        let mut all = self.parsed(&Doc::new(Kind::Alerts, None)?)?;
        let here = Here::new(&self.wanted.name, self.wanted.page.is_some(), doc);
        let mut own: Vec<Value> = match all["alerts"].take() {
            Value::Array(all) => all,
            _ => Vec::new(),
        };
        own.retain(|alert| which == Which::All || here.is_own(alert));
        if let Some(chosen) = &self.wanted.chosen {
            own.retain(|alert| {
                let title = text(alert, "title").unwrap_or_default();
                made.choices
                    .alert(chosen, text(alert, "id").unwrap_or_default(), title)
            });
        }
        for (at, alert) in own.iter_mut().enumerate() {
            here.fit(alert);
            // What somebody called it can be in it.
            alert["id"] = format!("alert-{}", at + 1).into();
        }
        if !own.is_empty() {
            doc["alerts"] = own.into();
        }
        Ok(())
    }

    /// Says which ones are in it, once all else is, and calls the screen `new` in them.
    pub(super) fn tell_alerts(&self, made: &mut Made, doc: &mut Value, new: &str) {
        let Some(Value::Array(mut all)) = doc.as_object_mut().and_then(|d| d.remove("alerts"))
        else {
            return;
        };
        // Whoever opens the file needs every package it names, and an alert is no reason for one more.
        let mut there = BTreeSet::new();
        made.all.docs.values().for_each(|d| named(d, &mut there));
        named(doc, &mut there);
        all.retain(|alert| {
            let mut needs = BTreeSet::new();
            named(alert, &mut needs);
            let stays = needs.is_subset(&there);
            if !stays {
                let title = text(alert, "title").unwrap_or_default();
                let why = "It is about a package that nothing on the screen needs.";
                made.say(format!("The alert “{title}”"), why);
            }
            stays
        });
        for alert in &mut all {
            if alert.get("screens").is_some() {
                alert["screens"] = json!([new]);
            }
            if alert["go"].get("screen").is_some() {
                alert["go"]["screen"] = new.into();
            }
            let title = text(alert, "title").unwrap_or_default();
            let where_ = match alert.get("screens") {
                Some(_) => "On this screen.",
                None => "On all the recipient's screens.",
            };
            let more = match alert.get("notice") {
                Some(notice) => {
                    let has = text(notice, "has").map(|has| format!(" It looks for “{has}”."));
                    let has = has.unwrap_or_default();
                    format!("{where_}{has} Of which programs isn't in it: they choose that.")
                }
                None => where_.to_string(),
            };
            let line = Line(format!("The alert “{title}”"), Some(more));
            made.inside.push(line);
        }
        if !all.is_empty() {
            doc["alerts"] = all.into();
        }
    }
}
