//! Which page a display shows. One machine per display: the first page rule that has held long enough wins, a touch makes the rules
//! wait, a lock holds until it is undone, and an alert may open a page and give it back.
use crate::condition::{holds, names_in};
use crate::values::{Seen, Values};
use serde::Serialize;
use sidegrid_formats::types::{Condition, Rule};
use std::collections::BTreeMap;

/// Seconds a rule has to hold when it doesn't say.
const HELD: f64 = 3.0;
/// Minutes the rules wait after a touch, when the display doesn't say.
pub const REST: f64 = 5.0;

/// What a display's page comes from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Why {
    /// Nothing is in charge: the first page, a page that is back, or the first page again after the screen changed.
    Start,
    /// A rule, by its id.
    Rule(String),
    /// A finger moved to it.
    Touch,
    /// A key opened it.
    Key,
    /// An alert's `go`.
    Alert,
}

/// What a display's screen says about its pages. `fixed` is `display.page`, `rules_on` is `display.rules`, `rest` is `display.rest`.
#[derive(Debug, Clone)]
pub struct Setup {
    pub pages: Vec<String>,
    pub rules: Vec<Rule>,
    pub fixed: Option<String>,
    pub rules_on: bool,
    pub rest: f64,
}

impl Setup {
    pub fn new(pages: Vec<String>, rules: Vec<Rule>) -> Self {
        Self {
            pages,
            rules,
            fixed: None,
            rules_on: true,
            rest: REST,
        }
    }
}

/// What a display is told: the page, why, and until when the rules wait.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct State {
    pub page: String,
    pub why: Why,
    pub wait_until: Option<u64>,
    pub locked: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Out {
    pub state: State,
    pub changed: bool,
    /// When to be asked again, in milliseconds: when a rule has held long enough, or the wait is over. None: when a value changes.
    pub next: Option<u64>,
}

pub struct Pages {
    setup: Setup,
    state: State,
    /// Since when each rule has held, with the condition it was held for.
    held: BTreeMap<String, (Condition, u64)>,
    last: Seen,
    /// The rule whose page was last put on the display: a rule changes the page only when it becomes another winner.
    applied: Option<String>,
    /// The page before the first rule took over.
    before_rule: Option<String>,
    /// The alerts that have the page, the last on top: the page shown is the top one's.
    open: Vec<Open>,
    /// While an alert has the page: the page and the why that lie under it, which the rules and the finger go on changing.
    under: Option<(String, Why)>,
    /// The rule that applied is not to pull the page away when it ends: an alert that did not give it back left the page here.
    released: bool,
}

#[derive(Debug, Clone)]
struct Open {
    alert: String,
    page: String,
    back: bool,
}

/// Milliseconds a rule has to hold.
fn long_enough(rule: &Rule) -> u64 {
    (rule.for_.unwrap_or(HELD).max(0.0) * 1000.0) as u64
}

impl Pages {
    pub fn new(setup: Setup) -> Self {
        let page = setup
            .fixed
            .clone()
            .or_else(|| setup.pages.first().cloned())
            .unwrap_or_default();
        Self {
            state: State {
                page,
                why: Why::Start,
                wait_until: None,
                locked: false,
            },
            setup,
            held: BTreeMap::new(),
            last: Seen::default(),
            applied: None,
            before_rule: None,
            open: Vec::new(),
            under: None,
            released: false,
        }
    }

    pub fn state(&self) -> &State {
        &self.state
    }

    /// The rules that hold now, each with when it has held long enough.
    pub fn holding(&self) -> impl Iterator<Item = (&str, u64)> {
        self.rules().filter_map(|rule| {
            let (_, since) = self.held.get(rule.id.as_str())?;
            Some((rule.id.as_str(), since + long_enough(rule)))
        })
    }

    /// The rule that put the page there, also while an alert has another one over it. None when it is gone or shows another page by now:
    /// while the rules wait, the page stays as it was.
    pub fn decided(&self) -> Option<&str> {
        let state = (&self.state.page, &self.state.why);
        let (page, why) = self.under.as_ref().map_or(state, |(page, why)| (page, why));
        let Why::Rule(id) = why else { return None };
        let mut rules = self.setup.rules.iter();
        rules
            .any(|rule| rule.id.as_str() == id && rule.page.as_str() == page)
            .then_some(id)
    }

    /// The names the rules read.
    pub fn names(&self) -> Vec<String> {
        let mut names: Vec<String> = Vec::new();
        for rule in self.rules() {
            for name in names_in(&rule.when) {
                if !names.contains(&name) {
                    names.push(name);
                }
            }
        }
        names
    }

    fn rules(&self) -> impl Iterator<Item = &Rule> {
        let on = self.setup.rules_on && self.setup.fixed.is_none();
        self.setup
            .rules
            .iter()
            .filter(move |rule| on && rule.off != Some(true))
    }

    fn has(&self, page: &str) -> bool {
        self.setup.pages.iter().any(|known| known == page)
    }

    fn first(&self) -> String {
        self.setup.pages.first().cloned().unwrap_or_default()
    }

    fn rest_ms(&self) -> u64 {
        (self.setup.rest.max(0.0) * 60_000.0) as u64
    }

    fn wait(&self, now: u64) -> bool {
        self.state.wait_until.is_some_and(|until| until > now)
    }

    fn out(&self, before: &State, now: u64) -> Out {
        let mut next = None;
        if !self.state.locked {
            let mut soonest = |at: u64| {
                if at > now {
                    next = Some(next.map_or(at, |known: u64| known.min(at)));
                }
            };
            for rule in self.rules() {
                if let Some((_, since)) = self.held.get(rule.id.as_str()) {
                    soonest(since + long_enough(rule));
                }
            }
            if let Some(until) = self.state.wait_until {
                soonest(until);
            }
        }
        Out {
            changed: self.state != *before,
            state: self.state.clone(),
            next,
        }
    }

    /// Drops the time of every rule that is gone, off, switched off for this display, or whose `when` is another.
    fn keep_held(&mut self) {
        let on = self.setup.rules_on && self.setup.fixed.is_none();
        let rules = &self.setup.rules;
        self.held.retain(|id, (when, _)| {
            on && rules
                .iter()
                .any(|rule| rule.id.as_str() == id && rule.off != Some(true) && rule.when == *when)
        });
    }

    /// The screen was changed or replaced while it runs. A page that is gone becomes the first page, and a rule keeps the time it has
    /// held when its `when` is the same.
    pub fn replace(&mut self, setup: Setup, now: u64) -> Out {
        let before = self.state.clone();
        self.setup = setup;
        self.keep_held();
        let pages = std::mem::take(&mut self.open);
        let fixed = self.setup.fixed.is_some();
        self.open = pages
            .into_iter()
            .filter(|open| !fixed && self.has(&open.page))
            .collect();
        if self.open.is_empty() && self.under.is_some() {
            self.show_under();
        }
        if let Some(fixed) = self.setup.fixed.clone() {
            self.state.page = fixed;
            self.state.why = Why::Start;
            self.under = None;
        } else if let Some((page, why)) = &mut self.under {
            if !self.setup.pages.contains(page) {
                (*page, *why) = (
                    self.setup.pages.first().cloned().unwrap_or_default(),
                    Why::Start,
                );
            }
            if let Some(top) = self.open.last() {
                self.state.page = top.page.clone();
            }
        } else if !self.has(&self.state.page) {
            self.state.page = self.first();
            self.state.why = Why::Start;
        }
        // Keep the previous winner until look can restore the page or hand it to a new winner.
        if fixed {
            self.applied = None;
            self.released = false;
        }
        // The page before a rule is kept as long as the rule that applied is: whatever the why is by now.
        if self.applied.is_none()
            || self
                .before_rule
                .as_ref()
                .is_some_and(|page| !self.has(page))
        {
            self.before_rule = None;
        }
        self.out(&before, now)
    }

    /// The page of the rules and the finger, and why: the one that lies under the alerts that have the page, while there are any.
    fn base(&mut self) -> (&mut String, &mut Why) {
        match &mut self.under {
            Some((page, why)) => (page, why),
            None => (&mut self.state.page, &mut self.state.why),
        }
    }

    /// What the rules say: it changes what lies under the alerts, which keep the page until they are over.
    fn put(&mut self, page: String, why: Why) {
        let base = self.base();
        (*base.0, *base.1) = (page, why);
    }

    /// No alert has the page any more: what lay under comes.
    fn show_under(&mut self) {
        if let Some((page, why)) = self.under.take() {
            self.state.page = page;
            self.state.why = why;
        }
    }

    /// A touch or a chosen page: the alerts that have the page are forgotten, and the page shown stays, as the finger's.
    fn drop_alerts(&mut self) {
        if self.open.is_empty() {
            return;
        }
        self.open.clear();
        self.under = None;
        if self.state.why == Why::Alert {
            self.state.why = Why::Touch;
        }
        self.applied = None;
        self.before_rule = None;
        self.released = false;
    }

    /// One look at the values: the rules that hold are timed, and the winner puts its page on the display.
    pub fn look(&mut self, now: u64, values: &dyn Values) -> Out {
        let before = self.state.clone();
        let mut held = std::mem::take(&mut self.held);
        for rule in self.rules() {
            if holds(&rule.when, values, Some(&self.last as &dyn Values)) {
                let entry = held
                    .entry(rule.id.to_string())
                    .or_insert_with(|| (rule.when.clone(), now));
                if entry.0 != rule.when {
                    *entry = (rule.when.clone(), now);
                }
            } else {
                held.remove(rule.id.as_str());
            }
        }
        self.held = held;
        self.keep_held();
        self.last = Seen::of(&self.names(), values);

        if self.state.wait_until.is_some_and(|until| until <= now) {
            self.state.wait_until = None;
        }
        if self.state.locked || self.wait(now) {
            return self.out(&before, now);
        }
        let winner = self
            .rules()
            .filter(|rule| self.has(rule.page.as_str()))
            .find(|rule| {
                self.held
                    .get(rule.id.as_str())
                    .is_some_and(|(_, since)| now >= since + long_enough(rule))
            })
            .map(|rule| (rule.id.to_string(), rule.page.to_string()));
        match winner {
            Some((id, page)) => {
                if self.applied.as_deref() != Some(id.as_str())
                    || (!self.released && *self.base().0 != page)
                {
                    if self.applied.is_none() {
                        self.before_rule = Some(self.base().0.clone());
                    }
                    self.applied = Some(id.clone());
                    self.released = false;
                    self.put(page, Why::Rule(id));
                }
            }
            None => {
                if self.applied.take().is_some() {
                    // The rule that applied is over: back to the page before it, whatever the why is by now. Not when an alert
                    // left the page where it is.
                    let back = self.before_rule.take().filter(|page| self.has(page));
                    if !std::mem::take(&mut self.released) {
                        let page = back.unwrap_or_else(|| self.first());
                        self.put(page, Why::Start);
                    }
                } else {
                    self.before_rule = None;
                    if matches!(self.base().1, Why::Rule(_)) {
                        *self.base().1 = Why::Start;
                    }
                }
            }
        }
        self.out(&before, now)
    }

    /// A touch: the rules wait, each touch anew, and an alert's page is not given back.
    pub fn touch(&mut self, now: u64) -> Out {
        let before = self.state.clone();
        if self.setup.fixed.is_none() {
            self.state.wait_until = Some(now + self.rest_ms());
            self.drop_alerts();
        }
        self.out(&before, now)
    }

    /// A page chosen by hand, by a finger (`Why::Touch`) or a key (`Why::Key`). Nothing happens on a page that is locked, fixed, or not
    /// in the screen.
    pub fn choose(&mut self, now: u64, page: &str, why: Why) -> Out {
        let before = self.state.clone();
        if self.state.locked || self.setup.fixed.is_some() || !self.has(page) {
            return self.out(&before, now);
        }
        self.drop_alerts();
        self.state.page = page.to_string();
        self.state.why = if matches!(why, Why::Key) {
            Why::Key
        } else {
            Why::Touch
        };
        self.before_rule = None;
        self.applied = None;
        self.touch(now);
        self.out(&before, now)
    }

    /// A tap on the mark: the rules don't wait any more, and what holds now takes over.
    pub fn end_wait(&mut self, now: u64, values: &dyn Values) -> Out {
        let before = self.state.clone();
        self.state.wait_until = None;
        let out = self.look(now, values);
        Out {
            changed: self.state != before,
            ..out
        }
    }

    /// The page that is locked: under an alert's, when one has the page.
    pub fn locked(&self) -> Option<&str> {
        let own = self.under.as_ref().map_or(&self.state.page, |(p, _)| p);
        self.state.locked.then_some(own)
    }

    /// Locked as it was before: on this page, when there is one.
    pub fn lock_again(&mut self, page: &str) {
        if self.setup.fixed.is_none() && self.has(page) {
            self.state.page = page.to_string();
        }
        self.state.locked = true;
    }

    /// The page stays as it is, over the rules and over a finger, until it is undone. Only an alert's `go` is stronger.
    pub fn lock(&mut self, now: u64, on: bool) -> Out {
        let before = self.state.clone();
        self.state.locked = on;
        self.out(&before, now)
    }

    /// An alert with a `go` came: its page goes on top of the alerts that have the page, with `back` or not. The last one that is
    /// still open is shown, and while one is open the rules change only what lies under it.
    pub fn alert_go(&mut self, now: u64, alert: &str, page: &str, back: bool) -> Out {
        let before = self.state.clone();
        if self.setup.fixed.is_some() || !self.has(page) {
            return self.out(&before, now);
        }
        if self.under.is_none() {
            self.under = Some((self.state.page.clone(), self.state.why.clone()));
        }
        self.open.retain(|open| open.alert != alert);
        self.open.push(Open {
            alert: alert.to_string(),
            page: page.to_string(),
            back,
        });
        self.state.page = page.to_string();
        self.state.why = Why::Alert;
        self.out(&before, now)
    }

    /// An alert is over, or has been seen, in any order. When the last one is over: with `back` what lay under it comes; without, its
    /// page stays, as if a key had chosen it, the rules don't wait, and the page before a rule is forgotten.
    pub fn alert_over(&mut self, now: u64, alert: &str) -> Out {
        let before = self.state.clone();
        let Some(at) = self.open.iter().position(|open| open.alert == alert) else {
            return self.out(&before, now);
        };
        let gone = self.open.remove(at);
        if let Some(top) = self.open.last() {
            self.state.page = top.page.clone();
        } else if gone.back {
            self.show_under();
        } else {
            self.under = None;
            self.state.page = gone.page;
            self.state.why = Why::Key;
            self.before_rule = None;
            self.released = self.applied.is_some();
        }
        self.out(&before, now)
    }
}
