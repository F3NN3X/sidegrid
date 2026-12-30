//! One look at a display: what its machines are given, and what the display is told of what they say.
use super::countdowns;
use super::desk::Desk;
use super::most::{Most, field_of};
use super::time::Time;
use super::told::{self, Told};
use crate::store::disk;
use crate::values::known::Known;
use crate::values::pattern::Pattern;
use serde_json::{Value, json};
use sidegrid_logic::Values;
use sidegrid_logic::alerts::{Highlight, Shown};
use sidegrid_logic::island::{self, Source};
use sidegrid_logic::pages::{self, Why};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

/// What is not told to a display of its own settings.
const OURS: [&str; 5] = ["key", "monitor", "path", "panel", "taken"];

/// Milliseconds until it looks again after it changed something that a rule can read.
const AGAIN: u64 = 50;

/// What the machines of one display look at: what is known of every value, and this display's own.
pub(crate) struct View<'a> {
    pub known: &'a Known,
    pub own: BTreeMap<&'static str, Value>,
}

impl Values for View<'_> {
    fn get(&self, name: &str) -> Option<&Value> {
        self.own.get(name).or_else(|| self.known.get(name))
    }

    fn unit(&self, name: &str) -> Option<&str> {
        self.known.unit(name)
    }

    fn top(&self, name: &str) -> Option<&str> {
        self.known.top(name)
    }
}

/// What a look came to.
pub struct Look {
    pub told: Told,
    /// When it wants to be asked again.
    pub next: Option<u64>,
}

fn why(why: &Why) -> (&'static str, Option<&str>) {
    match why {
        Why::Start => ("start", None),
        Why::Rule(id) => ("rule", Some(id)),
        Why::Touch => ("touch", None),
        Why::Key => ("key", None),
        Why::Alert => ("alert", None),
    }
}

impl Desk {
    /// How bright it is, whether that is because nobody touched it, and when that will be.
    fn power(&self, now: u64) -> (f64, bool, Option<u64>) {
        let full = self.brightness.or(self.display["brightness"].as_f64());
        let full = full.unwrap_or(100.0);
        let idle = &self.display["idle"];
        let minutes = idle["minutes"].as_f64();
        let (Some(minutes), Some(dim)) = (minutes, idle["brightness"].as_f64()) else {
            return (full, false, None);
        };
        let at = self.touched.saturating_add((minutes * 60_000.0) as u64);
        if now >= at {
            (full.min(dim), true, None)
        } else {
            (full, false, Some(at))
        }
    }

    /// What only this display knows, and when, on the steady clock, the time alone makes something of it another.
    pub(super) fn own_values(&self, time: Time) -> (BTreeMap<&'static str, Value>, Option<u64>) {
        let state = self.pages.state();
        let brightness = self.brightness.or(self.display["brightness"].as_f64());
        let page = Some(&state.page).filter(|page| !page.is_empty());
        let saved = self.screen.as_ref().and_then(|screen| screen.saved_at());
        let wall = time.wall(time.now);
        let countdowns = self.screen.as_ref().map(|screen| &screen.countdowns[..]);
        let (counted, other) =
            countdowns::now(countdowns.unwrap_or_default(), wall, crate::clock::of_here);
        let mut own = BTreeMap::from([
            ("screen.page", json!(page)),
            ("screen.saved", json!(saved)),
            ("screen.locked", state.locked.into()),
            ("screen.muted", self.is_muted.into()),
            ("screen.paused", state.wait_until.is_some().into()),
            ("screen.brightness", brightness.unwrap_or(100.0).into()),
        ]);
        own.extend(counted);
        (own, other.map(|at| time.now + (at - wall)))
    }

    /// One look at everything. `showing` and `open` are what the machine for the alerts has, and `most` the
    /// programs that are named for them. Unless it `decides`, the page stays and the
    /// island says nothing.
    pub fn look(
        &mut self,
        known: &Known,
        (showing, open, most): (&[Shown], &[String], &Most),
        decides: bool,
        time: Time,
    ) -> Look {
        let now = time.now;
        let (own, counts) = self.own_values(time);
        let view = View { known, own };
        let pages = if decides {
            self.pages.look(now, &view)
        } else {
            pages::Out {
                state: self.pages.state().clone(),
                changed: false,
                next: None,
            }
        };
        self.tried = self.tried.take().filter(|tried| tried.until > now);
        self.setup = self.setup.take().filter(|(_, until)| *until > now);
        self.stand();
        self.note_lock();
        let stage = self.stage.update(now, showing, open);
        let island = if decides {
            self.island.look(now, &view, &stage.island)
        } else {
            island::Out {
                show: None,
                changed: false,
                next: None,
            }
        };
        self.note_island(island.show.as_ref());
        let (brightness, idle, dims) = self.power(now);
        let tried = self.tried.as_ref().map(|tried| tried.until);
        let ends = self.setup.as_ref().map(|(_, until)| *until);
        let mut next = [
            pages.next,
            stage.next,
            island.next,
            dims,
            tried,
            ends,
            counts,
        ]
        .into_iter()
        .flatten()
        .min();
        let (own, _) = self.own_values(time);
        if own != view.own {
            // A rule can read what the display itself just did. Not at once, or two of them could take turns without an end.
            next = Some(next.map_or(now + AGAIN, |next| next.min(now + AGAIN)));
        }
        let card = stage.card.as_ref();
        // An alert is more than the note that a page is only tried out.
        let note = self.tried.as_ref().filter(|_| card.is_none());
        let note = note.map(|tried| (tried.note(), tried.until));
        let shown = card.iter().map(|staged| staged.alert.id.clone());
        let shown = shown.chain(note.iter().map(|(note, _)| note.id.clone()));
        self.shown = shown
            .chain(stage.island.iter().map(|a| a.id.clone()))
            .collect();

        let screen = self.screen.as_ref();
        let may = Arc::clone(&self.may);
        let lit = showing.iter().filter(|alert| self.is_for(alert));
        let lit: Vec<Value> = lit
            .filter_map(|alert| match &alert.highlight {
                Highlight::None => None,
                Highlight::Auto(names) => {
                    // Not even the name of a value that its screen doesn't have.
                    let names = names.iter().map(|name| Pattern::Name(name.clone()));
                    let names = names.filter(|name| may.ask(name));
                    let names = names.filter_map(|name| match name {
                        Pattern::Name(name) => Some(name),
                        _ => None,
                    });
                    let names: Vec<_> = names.collect();
                    Some(json!({ "severity": alert.severity, "values": names }))
                }
                Highlight::Cards(cards) => {
                    Some(json!({ "severity": alert.severity, "cards": cards }))
                }
            })
            .collect();
        let mut alert = json!({ "lit": lit });
        let named = card.filter(|staged| field_of(&staged.alert).is_some());
        self.asks_programs = named.is_some();
        if let Some(staged) = card {
            alert["show"] = told::shown(
                &staged.alert,
                time.wall(staged.alert.started),
                staged.waiting,
            );
        }
        if let Some(line) = named.and_then(|staged| most.line(&staged.alert.id)) {
            alert["show"]["most"] = line;
        }
        if let Some((note, _)) = &note {
            alert["show"] = told::shown(note, time.wall(note.started), 0);
        }
        let mut says = json!({ "hidden": self.hidden });
        if let Some(show) = &island.show {
            says["show"] = json!({
                "from": show.from, "id": show.id, "text": told::text(&show.text), "since": time.wall(show.since),
            });
            if let Some(severity) = show.severity {
                says["show"]["severity"] = json!(severity);
            }
            if let Some(icon) = &show.icon {
                says["show"]["icon"] = icon.clone().into();
            }
            let alert = stage.island.first();
            if let Some(alert) = alert.filter(|a| show.from == Source::Alert && a.id == show.id) {
                told::many(&mut says["show"], alert, stage.island.len() - 1);
            }
        }
        let setup = self.setup.as_ref();
        let setup = setup.map_or_else(|| json!({}), |(show, _)| json!({ "show": show }));
        let state = pages.state;
        let (by, rule) = why(&state.why);
        let mut page = json!({ "page": state.page, "why": by, "locked": state.locked });
        if let Some(rule) = rule {
            page["rule"] = rule.into();
        }
        let mut own = own;
        if let Some(tried) = &self.tried {
            page = json!({ "page": tried.page, "why": "key", "locked": state.locked });
            own.insert("screen.page", tried.page.clone().into());
        }
        if let Some(until) = state.wait_until {
            page["waits"] = time.wall(until).into();
        }
        let display = self.public();
        let mut is_screen = json!({ "version": "none" });
        if let Some(screen) = screen {
            let gestures = self.gestures.as_ref().map(|own| &own.version);
            let all = format!("{} {display} {:?} {gestures:?}", screen.version, self.gone);
            let version = disk::version(all.as_bytes());
            is_screen = json!({ "name": screen.name, "version": version });
        }
        let pages = screen.iter().flat_map(|s| &s.pages);
        let pages: Vec<Value> = pages
            .map(|p| json!({ "id": p.id, "title": p.title }))
            .collect();
        let mut about = json!({
            "id": self.id, "title": self.display["title"], "paired": self.display["key"].is_string(), "connections": 0,
            "page": page["page"], "pages": pages, "locked": state.locked, "brightness": brightness, "island": self.has_island,
        });
        for (key, from) in [("screen", &is_screen["name"]), ("waits", &page["waits"])] {
            if !from.is_null() {
                about[key] = from.clone();
            }
        }
        let version = is_screen["version"]
            .as_str()
            .unwrap_or_default()
            .to_string();
        let told = Told {
            events: vec![
                ("screen", is_screen),
                ("page", page),
                ("power", json!({ "brightness": brightness, "idle": idle })),
                ("setup", setup),
                ("alert", alert),
                ("island", says),
            ],
            ends: card
                .and_then(|staged| staged.left)
                .or(note.map(|(_, until)| until.saturating_sub(now)))
                .map(|left| time.at + Duration::from_millis(left)),
            may,
            screen: self.screen.clone(),
            gestures: self.gestures.clone(),
            version,
            gone: self.gone.clone(),
            display,
            own: own.into_iter().collect(),
            alerts: self.shown.clone(),
            about,
        };
        Look { told, next }
    }

    /// Its settings, without what is only this PC's.
    fn public(&self) -> Value {
        let mut display = self.display.clone();
        if let Some(display) = display.as_object_mut() {
            let has_panel = display.contains_key("panel");
            OURS.iter().for_each(|key| _ = display.remove(*key));
            if has_panel {
                // That is all its page needs to know, to ask for the fingers on it.
                display.insert("panel".into(), true.into());
            }
        }
        display
    }
}
