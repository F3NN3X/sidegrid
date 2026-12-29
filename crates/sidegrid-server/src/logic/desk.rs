//! One display as the logic knows it: the screen it shows, its page, its alerts, its island and how bright it is. It decides nothing
//! itself: the machines do, and this gives them what they ask for.
use super::SETUP_LASTS;
use super::brain::{Act, No};
use super::files::{Found, Gestures, Screen};
use super::locks::Pages as Locked;
use super::look::View;
use super::time::Time;
use super::tried::Tried;
use crate::displays::may::May;
use crate::values::known::Known;
use serde_json::{Value, json};
use sidegrid_formats::installed::Use;
use sidegrid_formats::types::Island;
use sidegrid_logic::alerts::Shown;
use sidegrid_logic::pages::{Pages, REST, Setup, Why};
use sidegrid_logic::{island, stage::Stage};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// An alert that shows another screen, with the page it opens there.
struct Open {
    alert: String,
    screen: String,
    page: String,
    back: bool,
}

/// While an alert shows another screen: the pages of the one that lies under it.
struct Away {
    under: Pages,
    open: Vec<Open>,
}

pub struct Desk {
    pub id: String,
    pub(super) display: Value,
    /// The screen it is given, when it has one of its own, and the one somebody chose since.
    own: Option<String>,
    chosen: Option<String>,
    /// Why it doesn't show its own screen: the name of that, its package, and whether that can be used.
    pub(super) gone: Option<(String, String, Use)>,
    away: Option<Away>,
    pub(super) screen: Option<Arc<Screen>>,
    pub(super) gestures: Option<Arc<Gestures>>,
    /// What it may see and do by the screen it shows, and with what fingers do on it.
    by_screen: Arc<May>,
    pub(super) may: Arc<May>,
    pub pages: Pages,
    /// A page that is only tried out. It lies over all that decides, and changes nothing of it.
    pub(super) tried: Option<Tried>,
    /// What it shows while its touch is set up, and until when.
    pub(super) setup: Option<(Value, u64)>,
    pub stage: Stage,
    pub(super) island: island::Machine,
    /// Its screen has an island on the page that is shown.
    pub(super) has_island: bool,
    /// What the island says now, and when each of its rules was last put on this display.
    pub(super) says: Option<(island::Source, String)>,
    pub(super) said: BTreeMap<String, u64>,
    /// The page that is locked on each of the screens it had.
    pub(super) locks: Locked,
    pub(super) hidden: bool,
    /// The alerts are muted, here as on every display.
    pub(super) is_muted: bool,
    pub(super) brightness: Option<f64>,
    pub(super) touched: u64,
    /// The alerts it shows now.
    pub(super) shown: Vec<String>,
    /// It shows one, not on its island, that a program can be named for.
    pub(super) asks_programs: bool,
}

/// What a display shows, as far as what is asked of it has got.
pub struct At {
    screen: Option<Arc<Screen>>,
    page: String,
}

/// The page after this one, or before it, all the way round.
fn beside(screen: &Screen, page: &str, on: bool) -> Option<String> {
    let count = screen.pages.len();
    let at = screen.pages.iter().position(|p| p.id == page).unwrap_or(0);
    let to = if on { at + 1 } else { at + count.max(1) - 1 };
    Some(screen.pages.get(to % count.max(1))?.id.clone())
}

fn no_island() -> Island {
    serde_json::from_value(json!({ "off": true })).expect("an island that is off has its shape")
}

impl Desk {
    pub fn new(id: &str, locks: Locked, now: u64) -> Self {
        Self {
            id: id.to_string(),
            display: Value::Null,
            own: None,
            chosen: None,
            gone: None,
            away: None,
            screen: None,
            gestures: None,
            by_screen: Arc::default(),
            may: Arc::default(),
            pages: Pages::new(Setup::new(Vec::new(), Vec::new())),
            tried: None,
            setup: None,
            stage: Stage::new("", false),
            island: island::Machine::new(no_island()),
            has_island: false,
            says: None,
            said: BTreeMap::new(),
            locks,
            hidden: false,
            is_muted: false,
            brightness: None,
            touched: now,
            shown: Vec::new(),
            asks_programs: false,
        }
    }

    /// The name of the screen it shows. Empty when there is none.
    pub(super) fn name(&self) -> &str {
        self.screen.as_ref().map_or("", |screen| &screen.name)
    }

    /// The screen it is to show: what an alert opened, what somebody chose, its own, or the usual one, whichever of them is there.
    fn find(&self, found: &Found) -> Option<Arc<Screen>> {
        let away = self.away.as_ref().and_then(|away| away.open.last());
        let away = away.map(|open| &open.screen);
        let mut names = away.into_iter().chain(&self.chosen).chain(&self.own);
        let is_there = names.find_map(|name| found.screens.get(name));
        is_there
            .or_else(|| found.screens.get(&found.usual))
            .cloned()
    }

    /// The screens it needs beside the one it is given.
    pub fn needs(&self, names: &mut BTreeSet<String>) {
        names.extend(self.chosen.clone());
        let away = self.away.iter().flat_map(|away| &away.open);
        names.extend(away.map(|open| open.screen.clone()));
    }

    fn setup(&self) -> Setup {
        let Some(screen) = &self.screen else {
            return Setup::new(Vec::new(), Vec::new());
        };
        let pages: Vec<String> = screen.pages.iter().map(|p| p.id.clone()).collect();
        let fixed = self.display["page"].as_str().map(str::to_string);
        Setup {
            fixed: fixed.filter(|page| pages.contains(page)),
            rules_on: self.display["rules"] != false,
            rest: self.display["rest"].as_f64().unwrap_or(REST),
            ..Setup::new(pages, screen.rules.clone())
        }
    }

    /// The files are others: the display as it is set now, and the screens there are.
    pub fn set(&mut self, display: &Value, found: &Found, now: u64) {
        let own = display["screen"].as_str();
        if self.own.as_deref() != own {
            // It was given another one, and that is what it shows.
            self.own = own.map(str::to_string);
            self.chosen = None;
        }
        if self.display != *display {
            // How bright it was made for now ends when the user sets it.
            if self.display["brightness"] != display["brightness"] {
                self.brightness = None;
            }
            // Another key alone is nothing to look at.
            self.display = display.clone();
        }
        let gone = own.and_then(|own| found.gone.get_key_value(own));
        self.gone = gone.map(|(name, (package, why))| (name.clone(), package.clone(), *why));
        self.fit(found, now, false);
    }

    /// Shows the screen it is to show, as that is now. `new`: from its start, also when it is the same.
    fn fit(&mut self, found: &Found, now: u64, new: bool) {
        let screen = self.find(found);
        self.allow(screen.as_ref(), found.gestures.get(&self.id));
        let name = |s: &Option<Arc<Screen>>| s.as_ref().map(|s| s.name.clone());
        let is_other = name(&screen) != name(&self.screen);
        self.screen = screen;
        if new || is_other || !self.has_tried() {
            self.tried = None;
        }
        if new || is_other {
            self.pages = Pages::new(self.setup());
            if let Some(page) = self.locks.get(self.name()) {
                self.pages.lock_again(page);
            }
        } else {
            self.pages.replace(self.setup(), now);
        }
        let island = self.screen.as_ref().and_then(|s| s.island.clone());
        let island = island.unwrap_or_else(no_island);
        if is_other {
            // Another screen's island has seen nothing yet, so what differs between the two is no change.
            self.island = island::Machine::new(island);
            self.said.clear();
        } else {
            self.island.set(island);
        }
        self.stand();
    }

    /// The same object as before as long as nothing of it is another: whoever hears the display goes by that.
    fn allow(&mut self, screen: Option<&Arc<Screen>>, gestures: Option<&Arc<Gestures>>) {
        let by_screen = screen.map(|s| Arc::clone(&s.may)).unwrap_or_default();
        let is_same = match (gestures, &self.gestures) {
            (Some(new), Some(old)) => Arc::ptr_eq(new, old),
            (new, old) => new.is_none() && old.is_none(),
        };
        if is_same && Arc::ptr_eq(&by_screen, &self.by_screen) {
            return;
        }
        self.gestures = gestures.cloned();
        self.may = match gestures {
            Some(gestures) => Arc::new(by_screen.and(&gestures.may)),
            None => Arc::clone(&by_screen),
        };
        self.by_screen = by_screen;
    }

    /// The stage knows which screen it is on, and whether that has an island on this page.
    pub(super) fn stand(&mut self) {
        let has_island = !self.hidden && self.can_have_island(self.screen.as_deref(), self.page());
        self.has_island = has_island;
        let name = self.name().to_string();
        self.stage.set(&name, has_island);
    }

    /// Whether there is an island on this page, unless somebody hid it.
    fn can_have_island(&self, screen: Option<&Screen>, page: &str) -> bool {
        self.display["island"] != false
            && screen.is_some_and(|screen| {
                let page = screen.pages.iter().find(|p| p.id == page);
                screen.island.as_ref().is_some_and(|i| i.off != Some(true))
                    && page.is_none_or(|p| p.island)
            })
    }

    pub(super) fn is_for(&self, alert: &Shown) -> bool {
        alert.screens.is_empty() || alert.screens.iter().any(|s| s == self.name())
    }

    /// An alert began: when it opens a page, this display goes there.
    pub fn began(&mut self, alert: &Shown, found: &Found, now: u64) {
        let Some(go) = alert.go.as_ref().filter(|_| self.is_for(alert)) else {
            return;
        };
        let is_fixed = self.display["page"].is_string();
        self.tried = None;
        match go.screen.as_ref().filter(|s| *s != self.name()) {
            Some(screen) if !is_fixed && found.screens.contains_key(screen) => {
                let open = Open {
                    alert: alert.id.clone(),
                    screen: screen.clone(),
                    page: go.page.clone(),
                    back: go.back,
                };
                let new = Pages::new(self.setup());
                let under = std::mem::replace(&mut self.pages, new);
                match &mut self.away {
                    Some(away) => away.open.push(open),
                    None => {
                        self.away = Some(Away {
                            under,
                            open: vec![open],
                        });
                    }
                }
                self.fit(found, now, true);
                self.pages.alert_go(now, &alert.id, &go.page, go.back);
            }
            Some(_) => {}
            None => _ = self.pages.alert_go(now, &alert.id, &go.page, go.back),
        }
    }

    /// An alert is over, or somebody has seen it.
    pub fn over(&mut self, alert: &str, found: &Found, now: u64) {
        self.pages.alert_over(now, alert);
        let Some(away) = &mut self.away else {
            return;
        };
        away.under.alert_over(now, alert);
        let Some(at) = away.open.iter().position(|open| open.alert == alert) else {
            return;
        };
        let was_last = at + 1 == away.open.len();
        let gone = away.open.remove(at);
        if !was_last {
            return;
        }
        if let Some(open) = away.open.last() {
            let (alert, page, back) = (open.alert.clone(), open.page.clone(), open.back);
            self.fit(found, now, true);
            self.pages.alert_go(now, &alert, &page, back);
        } else if gone.back {
            let away = self.away.take().map(|away| away.under);
            self.screen = self.find(found);
            self.pages = away.unwrap_or_else(|| Pages::new(self.setup()));
            self.fit(found, now, false);
        } else {
            self.chosen = Some(gone.screen);
            self.away = None;
        }
    }

    /// Somebody touched it: what an alert shows stays, as if it had been chosen.
    fn stay(&mut self, now: u64) {
        self.touched = now;
        if let Some(open) = self.away.take().and_then(|mut away| away.open.pop()) {
            self.chosen = Some(open.screen);
        }
    }

    /// Whoever touches a display that was made all dark wants it lit: as bright as it is set to, or in full when that is dark too.
    pub fn touch(&mut self, now: u64) {
        self.stay(now);
        let own = self.display["brightness"].as_f64();
        if self.brightness.or(own) == Some(0.0) {
            self.brightness = (own == Some(0.0)).then_some(100.0);
        }
        // Whoever tries a page out may touch it: the rules don't wait for that.
        if self.tried.is_none() {
            self.pages.touch(now);
        }
    }

    /// One that is dim because nobody was there is lit for it.
    pub fn set_up(&mut self, show: Option<Value>, now: u64) {
        self.touched = now;
        self.setup = show.map(|show| (show, now + SETUP_LASTS.as_millis() as u64));
    }

    pub fn at(&self) -> At {
        At {
            screen: self.screen.clone(),
            page: self.page().to_string(),
        }
    }

    /// The page this screen begins with when it takes the place of what is shown.
    fn first(&self, at: &At) -> String {
        let Some(screen) = at.screen.as_ref().filter(|s| s.name != self.name()) else {
            return at.page.clone();
        };
        let set = self.display["page"].as_str();
        let set = set.or(self.locks.get(&screen.name).map(String::as_str));
        let set = set.filter(|page| screen.pages.iter().any(|p| p.id == *page));
        let first = screen.pages.first().map(|page| page.id.as_str());
        set.or(first).unwrap_or_default().to_string()
    }

    /// Whether it can do this while it shows this. What is chosen takes the place of that.
    pub fn can(&self, act: &Act, at: &mut At, found: &Found) -> Result<(), No> {
        let screen = &mut at.screen;
        let has = |page: &str| {
            let mut pages = screen.iter().flat_map(|s| &s.pages);
            pages.any(|p| p.id == page)
        };
        match act {
            Act::Screen(Some(name)) => {
                *screen = Some(Arc::clone(found.screens.get(name).ok_or(No::Missing)?));
                at.page = self.first(at);
            }
            Act::Screen(None) => {
                let own = self.own.as_ref().and_then(|own| found.screens.get(own));
                *screen = own.or_else(|| found.screens.get(&found.usual)).cloned();
                at.page = self.first(at);
            }
            Act::Island(_) if !self.can_have_island(screen.as_deref(), &at.page) => {
                return Err(No::Island);
            }
            Act::Try { screen: of, page } => {
                if screen.as_ref().is_none_or(|s| s.name != *of) || !has(page) {
                    return Err(No::Missing);
                }
            }
            Act::Page { .. } | Act::Next | Act::Back => {
                if matches!(act, Act::Page { page, .. } if !has(page)) {
                    return Err(No::Missing);
                }
                if self.display["page"].as_str().is_some_and(has) {
                    return Err(No::Fixed);
                }
                // Each screen has a lock of its own.
                if screen.as_ref().is_some_and(|s| self.is_locked(&s.name)) {
                    return Err(No::Locked);
                }
                at.page = match act {
                    Act::Page { page, .. } => page.clone(),
                    _ => {
                        let on = matches!(act, Act::Next);
                        let next = screen.as_ref().and_then(|s| beside(s, &at.page, on));
                        next.unwrap_or_default()
                    }
                };
            }
            _ => {}
        }
        Ok(())
    }

    pub fn choose(&mut self, page: &str, by: Why, now: u64) {
        self.stay(now);
        self.tried = None;
        self.pages.choose(now, page, by);
    }

    /// The page after this one, or before it, all the way round.
    pub fn turn(&mut self, on: bool, now: u64) {
        let screen = self.screen.as_ref();
        if let Some(page) = screen.and_then(|screen| beside(screen, self.page(), on)) {
            self.choose(&page, Why::Key, now);
        }
    }

    /// Shows another screen; None: its own again.
    pub fn show(&mut self, screen: Option<&str>, found: &Found, now: u64) {
        self.touched = now;
        self.away = None;
        self.tried = None;
        let other = screen.filter(|s| self.own.as_deref() != Some(*s));
        self.chosen = other.map(str::to_string);
        self.fit(found, now, false);
    }

    /// `known`: its rules count from now on, whatever they waited for.
    pub fn end_wait(&mut self, known: &Known, time: Time) {
        self.touched = time.now;
        let (own, _) = self.own_values(time);
        self.pages.end_wait(time.now, &View { known, own });
    }

    pub fn lock(&mut self, now: u64) {
        self.touched = now;
        self.pages.lock(now, !self.is_locked_now());
        self.note_lock();
    }

    pub fn is_locked_now(&self) -> bool {
        self.pages.state().locked
    }

    fn is_locked(&self, screen: &str) -> bool {
        match self.name() == screen {
            true => self.is_locked_now(),
            false => self.locks.contains_key(screen),
        }
    }

    /// Keeps which page of this screen is locked, for when it is shown again.
    pub(super) fn note_lock(&mut self) {
        let Some(screen) = &self.screen else {
            return;
        };
        match self.pages.locked() {
            Some(page) => _ = self.locks.insert(screen.name.clone(), page.to_string()),
            None => _ = self.locks.remove(&screen.name),
        }
    }

    pub fn dim(&mut self, brightness: f64, now: u64) {
        self.touched = now;
        self.brightness = Some(brightness.clamp(0.0, 100.0));
    }

    /// Shows or hides the island; None: the other way than it is.
    pub fn island(&mut self, on: Option<bool>) {
        self.hidden = !on.unwrap_or(self.hidden);
        self.stand();
    }

    /// Whether it shows this alert now.
    pub fn shows(&self, alert: &str) -> bool {
        self.shown.iter().any(|id| id == alert)
    }
}
