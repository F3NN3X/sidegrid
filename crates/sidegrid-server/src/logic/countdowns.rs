//! What the widgets on a screen count to, so that its island can say it too: the next one, and for a moment the one that is over.
use crate::clock;
use crate::store::Store;
use serde_json::{Value, json};
use sidegrid_formats::screen::{self, Shown};
use std::collections::BTreeMap;

/// Milliseconds for which one that is over is said. An alert that is in front for a moment doesn't hide it for good.
const SAID: u64 = 30_000;

/// The names that these have as values. Each display has its own, as each shows its own screen.
pub const FRONT: &str = "countdown.";

#[derive(Debug, PartialEq)]
pub struct Countdown {
    pub name: String,
    /// In milliseconds since 1970.
    pub at: u64,
}

/// All of a screen: every setting that is a date and a time, on any widget. So those a user made from the one of Sidegrid count too.
pub fn of(shown: &Shown) -> Vec<Countdown> {
    let list = |value: &Value| value.as_array().cloned().unwrap_or_default();
    let doc = &shown.screen;
    let pages = list(&doc["pages"]).into_iter();
    let is_on = |item: &&Value| item["off"] != true;
    // What stands on a rail that is off isn't on the screen either.
    let pinned: Vec<Value> = list(&doc["pinned"]).iter().filter(is_on).cloned().collect();
    let rails = pinned.iter().flat_map(|item| list(&item["rail"]));
    let cards = pages.flat_map(|page| list(&page["cards"])).chain(rails);
    let cards: Vec<Value> = cards.chain(pinned.iter().cloned()).collect();
    let on = cards.iter().filter(is_on);
    on.flat_map(|card| {
        let widget = card["widget"].as_str().and_then(|n| shown.widgets.get(n));
        let settings = widget.map(|widget| list(&widget["settings"]));
        let times = settings.unwrap_or_default().into_iter();
        let times = times.filter(|setting| setting["type"] == "time");
        times.filter_map(move |setting| {
            let own = &card["settings"][setting["id"].as_str()?];
            let at = own.as_str().or(setting["default"].as_str())?;
            let names = [&card["settings"]["name"], &card["title"], &widget?["title"]];
            let mut names = names.into_iter().filter_map(Value::as_str).map(str::trim);
            Some(Countdown {
                at: clock::of_here(at)? * 1000,
                name: names.find(|name| !name.is_empty())?.to_string(),
            })
        })
    })
    .collect()
}

/// Its values now, of a screen as its file has it, whether a display shows it or not. Empty when none of its rules asks for them.
pub fn of_file(store: &Store, doc: &Value) -> BTreeMap<&'static str, Value> {
    let asks = [&doc["rules"], &doc["island"]].map(Value::to_string);
    if !asks.iter().any(|rules| rules.contains(FRONT)) {
        return BTreeMap::new();
    }
    let shown = store.within(|root| screen::shown(root, doc.clone()));
    now(&of(&shown), clock::millis()).0.into()
}

/// Its values at this moment of the PC's clock, and when they are others.
pub fn now(all: &[Countdown], wall: u64) -> ([(&'static str, Value); 3], Option<u64>) {
    let next = all.iter().filter(|one| one.at > wall).min_by_key(|c| c.at);
    let over = all.iter().filter(|one| one.at <= wall);
    let over = over.filter(|one| wall < one.at + SAID).max_by_key(|c| c.at);
    let values = [
        ("countdown.next", json!(next.map(|one| &one.name))),
        ("countdown.next.at", json!(next.map(|one| one.at))),
        ("countdown.over", json!(over.map(|one| &one.name))),
    ];
    let ends = next.map(|one| one.at).into_iter();
    (values, ends.chain(over.map(|one| one.at + SAID)).min())
}
