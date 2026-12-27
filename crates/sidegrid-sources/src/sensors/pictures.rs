//! The pictures that plugins of Rust Panel give. A reading has only the way to one: a path from another PC, and an address on this PC
//! from this one. Neither is anything that a page could open, so they are fetched here and handed over.
use super::generic::name_of;
use super::programs::{Client, get, is_this_pc};
use super::rust_panel::Api;
use super::wire::Sensor;
use crate::host::Context;
use crate::reading::Reading;
use reqwest::Url;
use serde_json::Value;
use std::collections::HashMap;
use tokio::task::JoinHandle;

/// Where they are, on whichever PC.
const FOLDER: &str = "/api/images/";
/// So many are fetched each time at most.
const MOST: usize = 20;

type Fetched = Vec<(String, Option<Vec<u8>>)>;

#[derive(Default)]
pub(super) struct Pictures {
    /// Nobody waits for them: the readings go out without.
    asked: Option<JoinHandle<Fetched>>,
    /// What is published for each, by the name of the value.
    shown: HashMap<String, String>,
}

/// The way to a picture on the PC that said it. None for any other text.
fn path_in(text: &str) -> Option<&str> {
    let path = match text.starts_with(FOLDER) {
        true => text,
        false => {
            let url = Url::parse(text).ok()?;
            let is_here = url.scheme() == "http" && url.host_str().is_some_and(is_this_pc);
            let rest = text.strip_prefix("http://").filter(|_| is_here)?;
            &rest[rest.find('/')?..]
        }
    };
    // A plugin and one of its pictures, and no way out of there.
    let mut parts = path.strip_prefix(FOLDER)?.split('/');
    let mut is_name = || {
        let part = parts
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase()
            .replace("%2e", ".");
        let is_plain = |c: char| !c.is_control() && !matches!(c, '?' | '#' | '\\');
        !matches!(part.as_str(), "" | "." | "..") && part.chars().all(is_plain)
    };
    (is_name() && is_name() && parts.next().is_none()).then_some(path)
}

impl Pictures {
    /// Hands over those that came. Whether any is another one now.
    pub async fn came(&mut self, context: &Context) -> bool {
        if !self.asked.as_ref().is_some_and(JoinHandle::is_finished) {
            return false;
        }
        let Some(asked) = self.asked.take() else {
            return false;
        };
        let before = self.shown.clone();
        for (name, bytes) in asked.await.unwrap_or_default() {
            match bytes.and_then(|bytes| context.picture(&name, bytes)) {
                Some(address) => _ = self.shown.insert(name, address),
                None => _ = self.shown.remove(&name),
            }
        }
        before != self.shown
    }

    /// Puts what a page can open in the place of each way to one, and has those fetched that somebody looks at.
    pub fn put(
        &mut self,
        sensors: &[Sensor],
        readings: &mut [Reading],
        context: &Context,
        client: &Client,
        api: &Api,
    ) {
        let ways = sensors.iter().filter_map(|sensor| {
            let path = path_in(sensor.text.as_deref()?)?;
            Some((name_of(&sensor.key), path.to_string()))
        });
        let ways: HashMap<String, String> = ways.collect();
        if ways.is_empty() {
            self.shown.clear();
            return;
        }
        let mut wanted = Vec::new();
        for reading in readings.iter_mut() {
            let Some(path) = ways.get(&reading.name) else {
                continue;
            };
            if context.wanted(&reading.name) {
                wanted.push((reading.name.clone(), path.clone()));
            } else {
                self.shown.remove(&reading.name);
            }
            let shown = self.shown.get(&reading.name);
            reading.value = shown.map_or(Value::Null, |address| address.as_str().into());
        }
        wanted.truncate(MOST);
        if wanted.is_empty() || self.asked.is_some() {
            return;
        }
        let (client, api) = (client.clone(), api.clone());
        self.asked = Some(tokio::spawn(async move {
            let one = |(name, path): (String, String)| {
                let (client, api) = (&client, &api);
                async move {
                    let at = format!("{}{path}", api.base);
                    (name, get(client, at, api.key.as_ref()).await.ok())
                }
            };
            futures_util::future::join_all(wanted.into_iter().map(one)).await
        }));
    }
}

#[test]
fn only_a_picture_of_a_plugin_is_fetched() {
    let own = "/api/images/acme/cover";
    assert_eq!(path_in(own), Some(own));
    assert_eq!(
        path_in("http://127.0.0.1:39210/api/images/acme/cover"),
        Some(own)
    );
    for other in [
        "http://pc.example/api/images/acme/cover",
        "http://127.0.0.1:39210@pc.example/api/images/acme/cover",
        "/api/images/../sensors",
        "/api/images/%2e%2e/sensors",
        "/api/images/acme/cover/more",
        "/api/images/acme/cover?key=1",
        "/api/images/acme",
        "Some text",
    ] {
        assert_eq!(path_in(other), None, "{other}");
    }
}
