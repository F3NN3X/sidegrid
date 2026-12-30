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
    /// The date and the time as they are written: which moment that is, is another one when this PC's time zone changes.
    pub at: String,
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
            clock::of_here(at)?;
            Some(Countdown {
                at: at.to_string(),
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
    now(&of(&shown), clock::millis(), clock::of_here).0.into()
}

/// Its values at this moment of the PC's clock, and when they are others. `here` gives the seconds that a date and a time stand for now.
pub fn now(
    all: &[Countdown],
    wall: u64,
    here: impl Fn(&str) -> Option<u64>,
) -> ([(&'static str, Value); 3], Option<u64>) {
    let all = all.iter();
    let all: Vec<_> = all
        .filter_map(|one| Some((here(&one.at)? * 1000, &one.name)))
        .collect();
    let next = all.iter().filter(|(at, _)| *at > wall);
    let next = next.min_by_key(|(at, _)| *at);
    let over = all.iter().filter(|(at, _)| *at <= wall && wall < at + SAID);
    let over = over.max_by_key(|(at, _)| *at);
    let values = [
        ("countdown.next", json!(next.map(|(_, name)| name))),
        ("countdown.next.at", json!(next.map(|(at, _)| at))),
        ("countdown.over", json!(over.map(|(_, name)| name))),
    ];
    let ends = next.map(|(at, _)| *at).into_iter();
    (values, ends.chain(over.map(|(at, _)| at + SAID)).min())
}

#[test]
fn a_countdown_goes_to_the_same_time_of_day_when_the_zone_changes() {
    let at = "2027-01-01T00:00".to_string();
    let all = [Countdown {
        name: "New Year".into(),
        at,
    }];
    let utc = |text: &str| (text == "2027-01-01T00:00").then_some(1_798_761_600);
    let wall = 1_798_700_000_000;
    let ends = |west: u64| now(&all, wall, |text| Some(utc(text)? + west * 3600)).1;
    assert_eq!(ends(0), Some(1_798_761_600_000));
    assert_eq!(ends(5), Some(1_798_779_600_000));
}
