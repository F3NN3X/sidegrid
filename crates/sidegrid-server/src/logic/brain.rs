//! All that decides, in one place: the alerts of this PC and a desk for every display. It is given what is known and what somebody
//! did, and says what each display is told and when it wants to look again. It waits for nothing and reads no file.
use super::carried::{Carried, Was};
use super::countdowns;
use super::desk::Desk;
use super::files::Found;
use super::locks::Locks;
use super::most::Most;
use super::time::Time;
use super::told::{self, Told};
use crate::values::known::Known;
use serde_json::{Map, Value, json};
use sidegrid_logic::alerts::{Clock, Event, Machine, Notice, Out, Shown, Stand};
use sidegrid_logic::pages::{Pages, Setup, Why};
use sidegrid_logic::{Called, Values, island, names_in, text};
use std::collections::BTreeSet;
use std::sync::Arc;

/// Muted without an end: this long, in milliseconds.
const ALWAYS: u64 = 10 * 365 * 86_400_000;
/// The most minutes that somebody can mute for, as `control.schema.json` has it.
pub const MOST_MUTED: f64 = 10_080.0;

/// What somebody did, on a display or from somewhere else.
#[derive(Debug, Clone, PartialEq)]
pub enum Act {
    /// A finger, and nothing more.
    Touch,
    /// A page was chosen, by a key or by a finger.
    Page {
        page: String,
        key: bool,
    },
    /// Another screen; None: its own.
    Screen(Option<String>),
    EndWait,
    /// Shows a page of this screen for a moment, whatever the rules say. When the display has another screen by now, nothing is done.
    Try {
        screen: String,
        page: String,
    },
    EndTry,
    /// What the display shows while its touch is set up. It is over by itself when it isn't said again.
    Setup(Option<Value>),
    /// Locks the page or unlocks it; None: the other way than it is.
    Lock(Option<bool>),
    Next,
    Back,
    Dim(f64),
    /// Shown or hidden; None: the other way than it is.
    Island(Option<bool>),
    /// For so many minutes, or without an end.
    Mute(Option<f64>),
    Unmute,
    /// The other way than it is.
    TurnMute(Option<f64>),
    Seen(String),
    /// Everything that the display shows, or without one everything that is open. There can be nothing.
    SeenAll,
    Test(String),
}

impl Act {
    /// Whether it is about displays, and not about the alerts of all of them.
    fn is_on_desk(&self) -> bool {
        !matches!(
            self,
            Self::Mute(_)
                | Self::Unmute
                | Self::TurnMute(_)
                | Self::Seen(_)
                | Self::SeenAll
                | Self::Test(_)
        )
    }
}

/// Why something was not done.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum No {
    /// There is no such display, page, screen or alert.
    Missing,
    /// The page is locked, so nobody turns it.
    Locked,
    /// The display is set to show one page only.
    Fixed,
    /// There is no island where this one is to be shown or hidden.
    Island,
    /// It can't be asked now.
    Busy,
}

struct Seen<'a>(&'a Known);

impl Values for Seen<'_> {
    fn get(&self, name: &str) -> Option<&Value> {
        self.0.get(name)
    }

    fn unit(&self, name: &str) -> Option<&str> {
        self.0.unit(name)
    }

    fn top(&self, name: &str) -> Option<&str> {
        self.0.top(name)
    }

    fn called(&self, name: &str) -> Called {
        self.0.called(name)
    }
}

/// What one look came to.
pub struct Looked {
    pub told: Vec<(String, Told)>,
    /// When to look again, on the steady clock.
    pub next: Option<u64>,
    /// The alerts of before the logic broke that turned out to be over.
    pub over: Vec<String>,
}

pub struct Brain {
    alerts: Machine,
    desks: Vec<Desk>,
    found: Found,
    muted: Option<u64>,
    /// Whether the values are there to decide by. Until then every display shows its first page, and nothing else happens.
    pub decides: bool,
    pub carried: Carried,
    /// Of displays that aren't there: the file with them may be one that can't be read now.
    locks: Locks,
    most: Most,
}

/// Every name that a rule, an alert or an island in these files reads or says. Also of the screens that no display shows now: one that
/// is shown later is decided about at once.
pub fn names_of(found: &Found) -> Vec<String> {
    let mut names = decided_by(found);
    let screens = found.screens.values();
    let shown = screens.filter_map(|screen| screen.island.as_ref());
    let shown = shown.flat_map(|island| &island.rules);
    names.extend(ours_apart(
        shown.flat_map(|rule| text::names_of(&rule.show)),
    ));
    names.into_iter().collect()
}

/// Those that something is decided by, and what an alert says, which is written down as it is then. What an island says can come later.
pub fn decided_by(found: &Found) -> BTreeSet<String> {
    let alerts = &*found.alerts;
    let said = alerts.alerts.iter().filter(|a| a.off != Some(true));
    let said = said.filter_map(|a| a.text.as_ref());
    let said = said.flat_map(|t| text::names_of(t));
    let of_screens = found.screens.values().flat_map(|screen| {
        let rules = Setup::new(Vec::new(), screen.rules.clone());
        let mut names = Pages::new(rules).names();
        if let Some(island) = &screen.island {
            names.extend(island::Machine::new(island.clone()).names());
        }
        names
    });
    let read = Machine::new(alerts.clone()).names().into_iter();
    ours_apart(read.chain(said).chain(of_screens)).collect()
}

/// Those of them of which is said how much is left: what they go to is read too.
pub fn left_in(found: &Found) -> Vec<String> {
    let mut names = BTreeSet::new();
    let on = found.alerts.alerts.iter().filter(|a| a.off != Some(true));
    for alert in on {
        for name in alert.text.iter().flat_map(|text| text::left_in(text)) {
            match &alert.when {
                // It says the value that is wrong, which can be any of them.
                Some(when) if name.starts_with("alert.") => names.extend(names_in(when)),
                _ => {
                    names.insert(name.to_string());
                }
            }
        }
    }
    let islands = found.screens.values().filter_map(|s| s.island.as_ref());
    let shown = islands.flat_map(|island| &island.rules);
    names.extend(shown.flat_map(|rule| text::left_in(&rule.show).map(str::to_string)));
    names.into_iter().collect()
}

/// Without those that no source gives.
fn ours_apart(names: impl Iterator<Item = String>) -> impl Iterator<Item = String> {
    let ours = ["screen.", "alert.", "notice.", countdowns::FRONT];
    names.filter(move |name| !ours.iter().any(|front| name.starts_with(front)))
}

impl Brain {
    pub fn new(found: Found, locks: Locks, time: Time) -> Self {
        let mut brain = Self {
            alerts: Machine::new((*found.alerts).clone()),
            desks: Vec::new(),
            found: Found::default(),
            muted: None,
            decides: true,
            carried: Carried::default(),
            locks,
            most: Most::default(),
        };
        brain.found.alerts = Arc::clone(&found.alerts);
        brain.set(found, &Known::default(), time);
        brain
    }

    pub fn is_from(&self, found: &Found) -> bool {
        self.found.is(found)
    }

    /// The screens it needs beside those the displays are given.
    pub fn needs(&self) -> BTreeSet<String> {
        let mut names = BTreeSet::new();
        self.desks.iter().for_each(|desk| desk.needs(&mut names));
        names
    }

    /// The files are others.
    pub fn set(&mut self, found: Found, known: &Known, time: Time) {
        let new_alerts = !Arc::ptr_eq(&found.alerts, &self.found.alerts);
        self.found = found;
        let mut desks = std::mem::take(&mut self.desks);
        for display in self.found.displays.iter() {
            let id = display["id"].as_str().unwrap_or_default();
            let at = desks.iter().position(|desk| desk.id == id);
            let desk = at.map(|at| desks.swap_remove(at));
            let mut desk = desk.unwrap_or_else(|| {
                let locks = self.locks.remove(id).unwrap_or_default();
                Desk::new(id, locks, time.now)
            });
            desk.set(display, &self.found, time.now);
            self.desks.push(desk);
        }
        if new_alerts {
            let alerts = (*self.found.alerts).clone();
            let out = self.alerts.set(alerts, clock(time), &Seen(known));
            self.happened(out, time);
        }
    }

    /// What the alerts' machine said happens on the displays too.
    fn happened(&mut self, out: Out, time: Time) {
        for event in out.events {
            for desk in &mut self.desks {
                match &event {
                    Event::Began(alert) => desk.began(alert, &self.found, time.now),
                    Event::Changed(_) => {}
                    Event::Ended { id, .. } | Event::Seen { id, .. } => {
                        desk.over(id, &self.found, time.now);
                    }
                }
            }
        }
    }

    pub fn has(&self, display: &str) -> bool {
        self.desks.iter().any(|desk| desk.id == display)
    }

    /// Does what somebody asked, on one display or, without one, on all of them. Nothing is done when one of these can't be.
    pub fn act(
        &mut self,
        display: Option<&str>,
        acts: &[Act],
        known: &Known,
        time: Time,
    ) -> Result<(), No> {
        self.can(display, acts)?;
        acts.iter()
            .try_for_each(|act| self.one(display, act, known, time))
    }

    /// Whether all of it can be done, each on the screen and the page that the ones before it leave there. Asked of all displays, it is enough that
    /// one of them can.
    fn can(&self, display: Option<&str>, acts: &[Act]) -> Result<(), No> {
        let desks = self.desks.iter();
        let desks = desks.filter(|desk| display.is_none_or(|id| desk.id == id));
        let mut desks: Vec<_> = desks.map(|desk| (desk, desk.at())).collect();
        if desks.is_empty() && display.is_some() {
            return Err(No::Missing);
        }
        let alerts = &self.found.alerts.alerts;
        let has = |id: &String| alerts.iter().any(|alert| alert.id.as_str() == id);
        if acts
            .iter()
            .any(|act| matches!(act, Act::Test(id) if !has(id)))
        {
            return Err(No::Missing);
        }
        for act in acts.iter().filter(|act| act.is_on_desk()) {
            let mut done = Err(No::Missing);
            for (desk, at) in &mut desks {
                match desk.can(act, at, &self.found) {
                    Ok(()) => done = Ok(()),
                    Err(why) if done.is_err() => done = Err(why),
                    Err(_) => {}
                }
            }
            done?;
        }
        Ok(())
    }

    fn one(
        &mut self,
        display: Option<&str>,
        act: &Act,
        known: &Known,
        time: Time,
    ) -> Result<(), No> {
        let now = time.now;
        let out = match act {
            Act::Mute(minutes) => self.mute(true, *minutes, now),
            Act::Unmute => self.mute(false, None, now),
            Act::TurnMute(minutes) => {
                let is_muted = self.muted.is_some_and(|until| until > now);
                self.mute(!is_muted || minutes.is_some(), *minutes, now)
            }
            Act::Test(alert) => {
                let out = self.alerts.test(clock(time), alert, &Seen(known));
                if out.events.is_empty() {
                    return Err(No::Missing);
                }
                out
            }
            Act::Seen(alert) => {
                let is_it = |desk: &&mut Desk| display.is_none_or(|id| desk.id == id);
                let tries = self.desks.iter_mut().filter(is_it);
                if let Some(desk) = tries.into_iter().find(|desk| desk.is_tried(alert)) {
                    desk.end_try();
                    return Ok(());
                }
                let desk = display.map(|id| self.desks.iter().find(|desk| desk.id == id));
                if desk.is_some_and(|desk| desk.is_none_or(|desk| !desk.shows(alert))) {
                    return Err(No::Missing);
                }
                let out = self.alerts.seen(now, alert);
                if out.events.is_empty() {
                    return Err(No::Missing);
                }
                out
            }
            Act::SeenAll => {
                let of_it = |id: &str| {
                    let desk = self.desks.iter().find(|desk| desk.id == id);
                    desk.map(|desk| desk.shown.clone()).unwrap_or_default()
                };
                let open = || self.alerts.showing().iter().map(|a| a.id.clone());
                for id in display.map_or_else(|| open().collect(), of_it) {
                    // One can be over by now.
                    let _ = self.one(display, &Act::Seen(id), known, time);
                }
                return Ok(());
            }
            act => {
                self.on_desks(display, act, known, time);
                return Ok(());
            }
        };
        self.happened(out, time);
        Ok(())
    }

    fn mute(&mut self, on: bool, minutes: Option<f64>, now: u64) -> Out {
        let long = minutes.map_or(ALWAYS, |m| (m.clamp(0.0, MOST_MUTED) * 60_000.0) as u64);
        self.muted = on.then(|| now.saturating_add(long));
        self.alerts.mute(now, self.muted)
    }

    fn on_desks(&mut self, display: Option<&str>, act: &Act, known: &Known, time: Time) {
        let now = time.now;
        let is_it = |desk: &&mut Desk| display.is_none_or(|id| desk.id == id);
        for desk in self.desks.iter_mut().filter(is_it) {
            if desk.can(act, &mut desk.at(), &self.found).is_err() {
                continue;
            }
            match act {
                Act::Touch => desk.touch(now),
                Act::Page { page, key } => {
                    let by = if *key { Why::Key } else { Why::Touch };
                    desk.choose(page, by, now);
                }
                Act::Screen(screen) => desk.show(screen.as_deref(), &self.found, now),
                Act::EndWait if self.decides => desk.end_wait(known, time),
                Act::Try { page, .. } => desk.try_out(page, now),
                Act::EndTry => desk.end_try(),
                Act::Setup(show) => desk.set_up(show.clone(), now),
                Act::Lock(on) if *on != Some(desk.is_locked_now()) => desk.lock(now),
                Act::Next => desk.turn(true, now),
                Act::Back => desk.turn(false, now),
                Act::Dim(brightness) => desk.dim(*brightness, now),
                Act::Island(on) => desk.island(*on),
                _ => {}
            }
        }
    }

    /// How the rules of this screen stand on each display that shows it now.
    pub fn rules(&self, screen: &str, time: Time) -> Vec<Value> {
        let its = self.desks.iter().filter(|desk| desk.name() == screen);
        its.map(|desk| desk.stands(self.decides, time)).collect()
    }

    /// How each alert stands, as `WireAlertStands` without what only its values say.
    pub fn stands(&self, time: Time) -> Vec<Value> {
        let one = |stand: Stand| {
            let mut told = json!({ "id": stand.alert, "on": stand.on, "seen": stand.seen });
            for (key, at) in [("since", stand.since), ("waits", stand.waits)] {
                if let Some(at) = at {
                    told[key] = time.wall(at).into();
                }
            }
            if let Some(quiet) = stand.quiet {
                told["quiet"] = json!(quiet);
            }
            told
        };
        let stands = self.alerts.stands(clock(time));
        stands.into_iter().map(one).collect()
    }

    /// The pages that are locked now.
    pub fn locks(&self) -> Locks {
        let own = self.desks.iter().filter(|desk| !desk.locks.is_empty());
        let own = own.map(|desk| (desk.id.clone(), desk.locks.clone()));
        self.locks.clone().into_iter().chain(own).collect()
    }

    /// A Windows notification came.
    pub fn notice(&mut self, notice: &Notice, known: &Known, time: Time) {
        let out = self.alerts.notice(clock(time), notice, &Seen(known));
        self.happened(out, time);
    }

    /// One look at everything.
    pub fn look(&mut self, known: &Known, time: Time) -> Looked {
        let waiting = self.desks.iter().flat_map(|desk| desk.stage.waiting());
        self.alerts.waiting(waiting.cloned().collect::<Vec<_>>());
        let (mut out, mut over, mut again) = (Out::default(), Vec::new(), None);
        if self.decides {
            (over, again) = (self.carried).over(&self.found.alerts, &Seen(known), time.now);
            out = self.alerts.look(clock(time), &Seen(known));
            self.keep_away(&mut out, time.now);
        }
        // That a mute is over is told, also when no alert waits for it.
        let muted = self.muted.filter(|until| *until > time.now);
        let mut next = out.next.into_iter().chain(again).chain(muted).min();
        self.happened(out, time);
        let (showing, open) = (self.alerts.showing(), self.alerts.open());
        self.most.look(showing, known, time.now);
        let most = &self.most;
        let mut told = Vec::new();
        for desk in &mut self.desks {
            desk.is_muted = muted.is_some();
            let look = desk.look(known, (showing, &open, most), self.decides, time);
            next = next.into_iter().chain(look.next).min();
            told.push((desk.id.clone(), look.told));
        }
        Looked { told, next, over }
    }

    /// One that somebody had seen before the logic broke is seen at once when it is there again, and no display hears of it.
    fn keep_away(&mut self, out: &mut Out, now: u64) {
        let mut seen = Vec::new();
        out.events.retain(|event| match event {
            Event::Began(alert) if !alert.test => {
                let was_seen = self.carried.take(&alert.alert) == Some(Was::Seen);
                if was_seen {
                    seen.push(alert.id.clone());
                }
                !was_seen
            }
            _ => true,
        });
        for id in seen {
            out.next = self.alerts.seen(now, &id).next;
        }
    }

    /// Whether a display shows an alert that the programs are read for.
    pub fn asks_programs(&self) -> bool {
        self.desks.iter().any(|desk| desk.asks_programs)
    }

    pub fn history(&self) -> &[sidegrid_logic::alerts::Row] {
        self.alerts.history()
    }

    /// Until when the alerts are muted.
    pub fn muted(&self, time: Time) -> Option<u64> {
        let until = self.muted.filter(|until| *until > time.now);
        until.map(|until| time.wall(until))
    }

    /// The alerts that are open, as rows of the value `alerts`. The page writes numbers, and a row can't say how, so of a text that names
    /// values there is only what is wrong, when the alert is about several.
    pub fn rows(&self, time: Time) -> Vec<Value> {
        let row = |alert: &Shown| {
            let mut row = Map::new();
            row.insert("id".into(), alert.id.clone().into());
            row.insert("name".into(), alert.title.clone().into());
            row.insert("state".into(), json!(alert.severity));
            row.insert("since".into(), time.wall(alert.started).into());
            let is_plain =
                !text::has_values(&alert.text.template) && alert.text.template != alert.title;
            let plain = is_plain.then_some(&alert.text.template);
            if let Some(text) = alert.names.as_ref().or(plain) {
                row.insert("text".into(), text.clone().into());
            }
            Value::Object(row)
        };
        self.alerts.showing().iter().map(row).collect()
    }

    pub fn open(&self, time: Time) -> Vec<Value> {
        let showing = self.alerts.showing().iter();
        showing
            .map(|alert| told::open(alert, time.wall(alert.started)))
            .collect()
    }
}

fn clock(time: Time) -> Clock {
    Clock::new(time.now, time.minute)
}
