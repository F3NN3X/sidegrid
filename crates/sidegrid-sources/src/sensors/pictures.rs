//! The pictures that plugins of Rust Panel give. A reading has only the way to one: a path from another PC, and an address on this PC
//! from this one. Neither is anything that a page could open, so they are fetched here and handed over.
use super::generic::{Front, below, name_of};
use super::programs::{Client, Miss, is_this_pc, picture};
use super::rust_panel::Api;
use super::wire::Sensor;
use crate::host::{Context, PICTURE_TOO_LARGE};
use crate::reading::Reading;
use reqwest::Url;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};
use tokio::task::JoinHandle;

/// Where they are, on whichever PC.
const FOLDER: &str = "/api/images/";
/// So many are fetched each time at most.
const MOST: usize = 20;
/// So many are held at once at most, and so many bytes of them: a list of values asks for whatever a program says it has.
const HELD: usize = 50;
/// One that no page asks for any more stays for this long, so that it is there at once when somebody comes back to the page.
const STAY: Duration = Duration::from_secs(30);
const LARGEST_TOGETHER: usize = 64 * 1024 * 1024;
const TOO_MUCH: &str = "the pictures of this program are too large together";
/// One can be another picture at the same path, and nobody says so.
const AGAIN: Duration = Duration::from_secs(5);

type Fetched = Vec<(String, Result<Vec<u8>, Miss>)>;

#[derive(Default)]
pub(super) struct Pictures {
    /// Nobody waits for them: the readings go out without.
    asked: Option<JoinHandle<Fetched>>,
    /// What is published for each, by the name of the value.
    shown: HashMap<String, String>,
    /// For tests: how long one stays after the last who asked. None: as long as it does.
    pub stay: Option<Duration>,
    /// When each was asked for last.
    used: HashMap<String, Instant>,
    /// The log has that not all can be shown.
    has_said: bool,
    /// How large each is that was handed over and not let go.
    held: HashMap<String, usize>,
    /// Which path each was fetched from the last time, and when.
    last: HashMap<String, (String, Instant)>,
    /// When the next one has to be fetched.
    next: Option<Instant>,
    /// Those of which the log has that they can't be shown.
    logged: HashSet<String>,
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

/// Lets go of all of a program that isn't read any more.
pub(super) fn leave_all(context: &Context, front: Front<'_>) {
    context.leave_pictures(&below(front), &HashSet::new());
}

impl Pictures {
    /// Of one that isn't read any more: nothing is left, but what the log has isn't said again.
    pub fn rested(&self) -> Self {
        Self {
            has_said: self.has_said,
            ..Self::default()
        }
    }

    /// Whether so many bytes more find room. For one that a page shows, those go that only a list asks for or that wait for a page.
    fn has_room(&mut self, name: &str, size: usize, context: &Context) -> bool {
        // One that isn't shown any more goes with the next readings.
        let shown = self.shown.keys().filter(|own| *own != name);
        let all: Vec<_> = shown
            .filter_map(|own| Some((own.clone(), *self.held.get(own)?)))
            .collect();
        let mut together = size + all.iter().map(|(_, size)| size).sum::<usize>();
        if together <= LARGEST_TOGETHER {
            return true;
        }
        let (on_pages, mut others): (Vec<_>, Vec<_>) =
            all.into_iter().partition(|(own, _)| context.seen(own));
        let least = size + on_pages.iter().map(|(_, size)| size).sum::<usize>();
        // None goes for one that doesn't fit after that either.
        if !context.seen(name) || least > LARGEST_TOGETHER {
            return false;
        }
        // First those that wait for their page.
        others.sort_by_cached_key(|(own, _)| (context.wanted(own), own.clone()));
        for (own, size) in others {
            if together <= LARGEST_TOGETHER {
                break;
            }
            self.shown.remove(&own);
            together -= size;
        }
        true
    }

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
            let taken = match bytes {
                Ok(bytes) if !self.has_room(&name, bytes.len(), context) => Err(TOO_MUCH),
                Ok(bytes) => {
                    let size = bytes.len();
                    let taken = context.try_picture(&name, bytes);
                    if matches!(taken, Ok(Some(_))) {
                        self.held.insert(name.clone(), size);
                    }
                    taken
                }
                Err(Miss::Large) => Err(PICTURE_TOO_LARGE),
                Err(_) => Ok(None),
            };
            if let Err(why) = taken
                && self.logged.insert(name.clone())
            {
                context.log(&format!("{name}: {why}"));
            }
            match taken {
                Ok(Some(address)) => _ = self.shown.insert(name, address),
                _ => _ = self.shown.remove(&name),
            }
        }
        before != self.shown
    }

    /// Whether one has to be fetched now, though the readings are the same.
    pub fn is_due(&self) -> bool {
        self.asked.is_none() && self.next.is_some_and(|next| next <= Instant::now())
    }

    /// When this one has to be fetched. None: now.
    fn due(&self, name: &str, path: &str) -> Option<Instant> {
        let (_, at) = self.last.get(name).filter(|(last, _)| last == path)?;
        Some(*at + AGAIN)
    }

    /// Those whose turn it is, the longest waiting first.
    fn turn(&mut self, wanted: &[(String, String)]) -> Vec<(String, String)> {
        let now = Instant::now();
        self.last
            .retain(|name, _| wanted.iter().any(|(own, _)| own == name));
        let due = wanted
            .iter()
            .filter(|(name, path)| self.due(name, path).is_none_or(|due| due <= now));
        let mut due: Vec<_> = due.cloned().collect();
        due.sort_by_key(|(name, _)| self.last.get(name).map(|(_, at)| *at));
        due.truncate(MOST);
        for (name, path) in &due {
            self.last.insert(name.clone(), (path.clone(), now));
        }
        let next = wanted.iter();
        let next = next.map(|(name, path)| self.due(name, path).unwrap_or(now));
        self.next = next.min();
        due
    }

    /// Lets go of those that aren't shown any more.
    fn leave(&mut self, front: Front<'_>, context: &Context) {
        let before = self.held.len();
        self.held.retain(|name, _| self.shown.contains_key(name));
        if self.held.len() < before {
            let kept = self.held.keys().cloned().collect();
            context.leave_pictures(&below(front), &kept);
        }
    }

    /// `front`: what the names of the readings begin with. Puts what a page can open in the place of each way to one, and has those fetched that somebody looks at.
    pub fn put(
        &mut self,
        front: Front<'_>,
        sensors: &[Sensor],
        readings: &mut [Reading],
        context: &Context,
        client: &Client,
        api: &Api,
    ) {
        let ways = sensors.iter().filter_map(|sensor| {
            let path = path_in(sensor.text.as_deref()?)?;
            Some((name_of(front, &sensor.key), path.to_string()))
        });
        let ways: Vec<(String, String)> = ways.collect();
        let (now, stay) = (Instant::now(), self.stay.unwrap_or(STAY));
        let mut wanted = HashSet::new();
        for (name, _) in ways.iter().filter(|(name, _)| context.wanted(name)) {
            self.used.insert(name.clone(), now);
            wanted.insert(name.clone());
        }
        // First what a page shows, then what only a list asks for, and at last what waits for its page. Of each, those that are there.
        let rank = |name: &str| {
            let is_seen = context.seen(name);
            (
                !is_seen,
                !wanted.contains(name),
                !self.shown.contains_key(name),
            )
        };
        let of_use = |(name, _): &&(String, String)| {
            let is_waiting = self.shown.contains_key(name)
                && (self.used.get(name)).is_some_and(|at| now.duration_since(*at) < stay);
            wanted.contains(name) || is_waiting
        };
        let mut kept: Vec<_> = ways.iter().filter(of_use).cloned().collect();
        kept.sort_by_cached_key(|(name, _)| rank(name));
        if wanted.len() > HELD && !std::mem::replace(&mut self.has_said, true) {
            let of = below(front);
            context.log(&format!(
                "{of}: more than {HELD} pictures are asked for. The others stay empty."
            ));
        }
        kept.truncate(HELD);
        let names: HashSet<&String> = kept.iter().map(|(name, _)| name).collect();
        self.shown.retain(|name, _| names.contains(name));
        self.used.retain(|name, _| names.contains(name));
        self.logged.retain(|name| names.contains(name));
        self.leave(front, context);
        let ways: HashSet<&String> = ways.iter().map(|(name, _)| name).collect();
        for reading in readings.iter_mut() {
            if ways.contains(&reading.name) {
                let shown = self.shown.get(&reading.name);
                reading.value = shown.map_or(Value::Null, |address| address.as_str().into());
            }
        }
        if self.asked.is_some() {
            return;
        }
        // One that waits for its page isn't fetched again.
        let (asked, waits): (Vec<_>, Vec<_>) =
            (kept.iter().cloned()).partition(|(name, _)| wanted.contains(name));
        let wanted = self.turn(&asked);
        let ends = waits.iter().filter_map(|(name, _)| self.used.get(name));
        self.next = self.next.into_iter().chain(ends.map(|at| *at + stay)).min();
        if wanted.is_empty() {
            return;
        }
        let (client, api) = (client.clone(), api.clone());
        self.asked = Some(tokio::spawn(async move {
            let one = |(name, path): (String, String)| {
                let (client, api) = (&client, &api);
                async move {
                    let at = format!("{}{path}", api.base);
                    (name, picture(client, at, api.key.as_ref()).await)
                }
            };
            futures_util::future::join_all(wanted.into_iter().map(one)).await
        }));
    }
}

#[cfg(test)]
impl Pictures {
    /// These come now, each of so many megabytes. What is shown then.
    async fn come(&mut self, context: &Context, all: &[(String, usize)]) -> Vec<String> {
        let one = |(name, size): &(String, usize)| {
            let mut bytes = b"\x89PNG\r\n\x1a\n".to_vec();
            bytes.resize(size << 20, 0);
            (name.clone(), Ok(bytes))
        };
        let all: Fetched = all.iter().map(one).collect();
        self.asked = Some(tokio::spawn(async { all }));
        while !self.asked.as_ref().is_some_and(JoinHandle::is_finished) {
            tokio::task::yield_now().await;
        }
        self.came(context).await;
        let mut shown: Vec<_> = self.shown.keys().cloned().collect();
        shown.sort();
        shown
    }
}

/// Whatever a list of values asks for, what a page shows has room.
#[tokio::test]
async fn pictures_that_are_too_large_together_make_room_for_one_on_a_page() {
    let host = std::sync::Arc::new(crate::recorder::Recorder::new());
    let (_stop, stopped) = tokio::sync::watch::channel(false);
    let (_commands, asked) = tokio::sync::mpsc::channel(1);
    let context = Context::new(&super::SensorApi::default(), host.clone(), stopped, asked);
    let some = |of: &str, all: std::ops::Range<usize>, size| -> Vec<(String, usize)> {
        all.map(|n| (format!("sensors.{of}.{n:02}"), size))
            .collect()
    };
    let mut pictures = Pictures::default();
    host.want_only(&["sensors.list.*"]);
    let shown = pictures.come(&context, &some("list", 0..20, 4)).await;
    assert_eq!(shown.len(), 16);
    // One more on pages than fit.
    let on_pages = some("page", 0..17, 4);
    let names: Vec<_> = on_pages.iter().map(|(name, _)| name.as_str()).collect();
    host.want_only(&[&names[..], &["sensors.list.*"]].concat());
    assert_eq!(pictures.come(&context, &on_pages).await, names[..16]);
    let is_said = |line: &&String| line.contains("together");
    assert_eq!(host.log().iter().filter(is_said).count(), 5);

    // The one that waits for its page goes before one in a list.
    let mut pictures = Pictures::default();
    let first = [
        some("page", 0..14, 4),
        some("list", 0..1, 3),
        some("waits", 0..1, 4),
    ]
    .concat();
    host.want_only(&[&names[..], &["sensors.list.*"]].concat());
    assert_eq!(pictures.come(&context, &first).await.len(), 16);
    let has = |shown: &[String], name: &str| shown.iter().any(|own| own == name);
    let shown = pictures.come(&context, &some("page", 14..15, 4)).await;
    assert!(has(&shown, "sensors.page.14") && has(&shown, "sensors.list.00"));
    assert!(!has(&shown, "sensors.waits.00"));
    // One that doesn't fit beside those on pages takes no place.
    let shown = pictures.come(&context, &some("page", 15..16, 1)).await;
    let after = pictures.come(&context, &some("page", 16..17, 4)).await;
    assert!(has(&after, "sensors.list.00") && after == shown);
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
