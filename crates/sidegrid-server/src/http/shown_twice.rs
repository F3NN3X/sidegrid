//! `GET /api/shown-twice`: the monitors that show Sidegrid twice, in a window of its own and in Rust Panel. One of the two is behind the other
//! then, and nobody sees it.
use super::Shared;
use super::answer::{Answer, Wrong, json};
use crate::displays::keys;
use crate::pc::rust_panel::Shown;
use axum::extract::State;
use axum::http::StatusCode;
use serde_json::{Value, json as value};
use std::sync::Arc;

pub async fn all(State(shared): State<Arc<Shared>>) -> Answer {
    let own = Arc::clone(&shared);
    let shown = tokio::task::spawn_blocking(move || own.rust_panel.shown()).await;
    let shown = shown.map_err(|_| Wrong::failed())?;
    let is_open = |id: &str| {
        let connections = &shared.values.connections;
        // What is only open on a tablet isn't on a monitor here.
        connections.of(id) > 0 && !connections.is_far(id)
    };
    let displays = shared.displays.all();
    let twice = twice(&displays, &shown, shared.here.port(), is_open);
    let one = |(window, page): (&str, &str)| value!({ "window": window, "page": page });
    let twice: Vec<_> = twice.into_iter().map(one).collect();
    Ok(json(StatusCode::OK, &value!({ "twice": twice })))
}

/// The ids of each two displays that are open on one monitor: the one that is a window, and the one whose page Rust Panel shows.
fn twice<'a>(
    displays: &'a [Value],
    shown: &[Shown],
    port: u16,
    is_open: impl Fn(&str) -> bool,
) -> Vec<(&'a str, &'a str)> {
    let open = |is_it: &dyn Fn(&Value) -> bool| {
        let mut all = displays.iter().filter(|d| is_it(d));
        all.find_map(|d| d["id"].as_str().filter(|id| is_open(id)))
    };
    let mut twice = Vec::new();
    for one in shown.iter().filter(|one| one.port == port) {
        let has_key = |d: &Value| d["key"].as_str().is_some_and(|k| keys::same(k, &one.key));
        let is_there = |d: &Value| {
            let path = d["path"].as_str();
            d["kind"] == "window" && path.is_some_and(|p| p.eq_ignore_ascii_case(&one.monitor))
        };
        let page = open(&|d| d["kind"] != "window" && has_key(d));
        if let Some(pair) = open(&is_there).zip(page)
            && !twice.contains(&pair)
        {
            twice.push(pair);
        }
    }
    twice
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_are_only_on_one_monitor_when_both_are_open_there() {
        let page = |id: &str| value!({ "id": id, "kind": "page", "key": keys::hash(id) });
        let window = |id: &str, path: &str| value!({ "id": id, "kind": "window", "path": path, "key": keys::hash(id) });
        // Of two that have one monitor only one has a window.
        let displays = [
            window("spare", "Bar"),
            window("bar", "BAR"),
            window("wall", "wall"),
            page("other"),
            page("panel"),
        ];
        let shown = |monitor: &str, port, key: &str| Shown {
            monitor: monitor.into(),
            port,
            key: keys::hash(key),
        };
        let all = ["bar", "wall", "other", "panel"];
        let found = |one: Shown, open: &[&str]| {
            let found = twice(&displays, &[one.clone(), one], 3922, |id| {
                open.contains(&id)
            });
            found
                .into_iter()
                .map(|(a, b)| format!("{a} {b}"))
                .collect::<Vec<_>>()
        };
        assert_eq!(found(shown("bar", 3922, "panel"), &all), ["bar panel"]);
        for (one, open, why) in [
            (shown("bar", 3932, "panel"), &all[..], "another port"),
            (shown("desk", 3922, "panel"), &all, "another monitor"),
            (shown("bar", 3922, "gone"), &all, "a key of nobody"),
            (shown("bar", 3922, "wall"), &all, "no page"),
            (shown("bar", 3922, "panel"), &["bar"], "no page is open"),
            (shown("bar", 3922, "panel"), &["panel"], "no window is open"),
        ] {
            assert!(found(one, open).is_empty(), "{why}");
        }
    }
}
