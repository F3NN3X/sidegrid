//! A page that is tried out on one display: it is shown for a moment, and then the display is where it would be without it.
use super::desk::Desk;
use super::time::Time;
use serde_json::{Value, json};
use sidegrid_formats::types::Severity;
use sidegrid_logic::Text;
use sidegrid_logic::alerts::{Highlight, Look, Shown};
use sidegrid_logic::island::{Show, Source};
use sidegrid_logic::pages::Why;

/// Milliseconds a page is tried out.
const LONG: u64 = 30_000;

pub struct Tried {
    id: String,
    pub page: String,
    title: String,
    began: u64,
    pub until: u64,
}

impl Tried {
    /// What the display says of it, as an alert is shown: somebody can stand before it who isn't at the studio.
    pub fn note(&self) -> Shown {
        Shown {
            id: self.id.clone(),
            alert: "tried".into(),
            title: format!("{} is only tried out", self.title),
            severity: Severity::Info,
            text: Text {
                template: "It goes back by itself, or when you press Seen.".into(),
                values: Vec::new(),
            },
            brief: Text::default(),
            icon: None,
            names: None,
            causes: Vec::new(),
            look: Look {
                style: "card".into(),
                at: "b".into(),
                behind: "nothing".into(),
                size: "S".into(),
                seconds: LONG as f64 / 1000.0,
            },
            highlight: Highlight::None,
            go: None,
            screens: Vec::new(),
            started: self.began,
            expires: None,
            test: true,
            count: 1,
        }
    }
}

impl Desk {
    /// The page that is on it now.
    pub(super) fn page(&self) -> &str {
        let tried = self.tried.as_ref().map(|tried| &tried.page);
        tried.unwrap_or(&self.pages.state().page)
    }

    /// Whether its screen still has the page that is tried out.
    pub(super) fn has_tried(&self) -> bool {
        let mut pages = self.screen.iter().flat_map(|screen| &screen.pages);
        let tried = self.tried.as_ref();
        tried.is_some_and(|tried| pages.any(|page| page.id == tried.page))
    }

    /// One that is dim because nobody was there is lit for it.
    pub(super) fn try_out(&mut self, page: &str, now: u64) {
        let mut pages = self.screen.iter().flat_map(|screen| &screen.pages);
        let Some(found) = pages.find(|one| one.id == page) else {
            return;
        };
        self.tried = Some(Tried {
            id: format!("tried-{now}"),
            page: found.id.clone(),
            title: found.title.clone(),
            began: now,
            until: now + LONG,
        });
        self.touched = now;
    }

    pub(super) fn end_try(&mut self) {
        self.tried = None;
    }

    /// Whether this is what it says of the page that is tried out.
    pub(super) fn is_tried(&self, note: &str) -> bool {
        self.tried.as_ref().is_some_and(|tried| tried.id == note)
    }

    /// What the island says from now on.
    pub(super) fn note_island(&mut self, show: Option<&Show>) {
        let show = show.filter(|_| self.has_island);
        if let Some(show) = show.filter(|show| show.from == Source::Rule) {
            self.said.insert(show.id.clone(), show.since);
        }
        self.says = show.map(|show| (show.from.clone(), show.id.clone()));
    }

    /// How its island and the rules of that stand, as `WireIslandStands`.
    fn island_stands(&self, time: Time) -> Value {
        let stands = self.island.stands();
        let mut rules: Vec<Value> = Vec::new();
        for stand in &stands {
            let mut told = json!({ "id": stand.rule, "done": stand.done });
            if let Some((since, at)) = stand.since {
                told["since"] = time.wall(since).into();
                told["at"] = time.wall(at).into();
            }
            rules.push(told);
        }
        let over = self.said.keys();
        let over = over.filter(|id| !stands.iter().any(|stand| stand.rule == **id));
        rules.extend(over.map(|id| json!({ "id": id, "done": false })));
        for rule in &mut rules {
            if let Some(last) = rule["id"].as_str().and_then(|id| self.said.get(id)) {
                rule["last"] = time.wall(*last).into();
            }
        }
        let mut told = json!({ "on": self.has_island, "hidden": self.hidden, "rules": rules });
        if let Some((from, id)) = &self.says {
            told["shows"] = json!({ "from": from, "id": id });
        }
        told
    }

    /// How the rules of its screen stand here, for the studio. Times are those of the PC's clock.
    pub(super) fn stands(&self, decides: bool, time: Time) -> Value {
        let state = self.pages.state();
        let holding = self.pages.holding();
        let holding: Vec<Value> = holding
            .map(|(id, at)| json!({ "id": id, "at": time.wall(at) }))
            .collect();
        let mut pages = self.screen.iter().flat_map(|screen| &screen.pages);
        let fixed = pages.any(|page| self.display["page"] == *page.id);
        let mut told = json!({
            "id": self.id, "title": self.display["title"], "page": self.page(), "holding": holding, "locked": state.locked,
            "fixed": fixed, "off": self.display["rules"] == false, "starts": !decides,
            "alert": state.why == Why::Alert, "island": self.island_stands(time),
        });
        if let Some(rule) = self.pages.decided() {
            told["rule"] = rule.into();
        }
        if let Some(until) = state.wait_until {
            told["waits"] = time.wall(until).into();
        }
        if let Some(tried) = &self.tried {
            told["tried"] = json!({ "page": tried.page, "until": time.wall(tried.until) });
        }
        told
    }
}
