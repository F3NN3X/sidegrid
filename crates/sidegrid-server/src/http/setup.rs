//! `/api/displays/{id}/setup`: the touch of a display is set up in the studio. The display shows what it is told and tells what was touched,
//! and a touchscreen can be read for it that no file names. It is only in memory, and over when the studio says nothing for a while.
use super::answer::{Answer, Wrong, json};
use super::panel::{Panel, panel_from, reads as reads_any};
use super::{Shared, asked, said};
use crate::displays::Caller;
use crate::logic::{Act, SETUP_LASTS};
use axum::body::Bytes;
use axum::extract::{Extension, Path, State};
use axum::http::{StatusCode, Uri};
use axum::response::IntoResponse;
use serde_json::{Value, json as value};
use sidegrid_formats::types::{WireSetupSaid, WireTouchSetup};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

type App = State<Arc<Shared>>;

/// The most touches that wait until the studio asks.
const MOST: usize = 20;
/// How often it is looked which of several touchscreens are free.
const LOOKS: Duration = Duration::from_secs(2);
/// The most that are read at once.
const MOST_AT_ONCE: usize = 16;

struct Setup {
    /// Which page of the studio does it. No other one can meanwhile, unless it takes it over.
    by: String,
    step: Value,
    panel: Option<Panel>,
    /// Those it can be, as the studio says, and when it was looked which of them are free.
    ports: Vec<String>,
    looked: Instant,
    /// A little sooner than the display hears that it is over: by then its own panel counts again.
    until: Instant,
    touches: Vec<Value>,
}

/// The displays whose touch is set up now.
#[derive(Default)]
pub struct Setups(Mutex<HashMap<String, Setup>>);

impl Setups {
    fn all(&self) -> MutexGuard<'_, HashMap<String, Setup>> {
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        all.retain(|_, one| one.until > Instant::now());
        all
    }

    /// Which touchscreen is read for it, or that none is. None when it isn't set up now.
    pub fn panel(&self, display: &str) -> Option<Option<Panel>> {
        self.all().get(display).map(|one| one.panel.clone())
    }

    /// Whether another display is set up with the touchscreen there, or finds out whether it is that one.
    pub fn has(&self, but: &str, port: &str) -> bool {
        let all = self.all();
        let mut others = all.iter().filter(|(id, _)| *id != but);
        others.any(|(_, one)| one.panel.as_ref().is_some_and(|panel| panel.is_at(port)))
    }

    /// Which of these are read for it, as it was a moment ago. None when nobody looked.
    fn free_ones(&self, display: &str, ports: &[String]) -> Option<Option<Panel>> {
        let all = self.all();
        let one = all.get(display)?;
        (one.ports == ports && one.looked.elapsed() < LOOKS).then(|| one.panel.clone())
    }

    /// It is at this step now. Gives what was touched at it since the last time. None when another page does it.
    fn put(
        &self,
        display: &str,
        (by, takes): (&str, bool),
        step: Value,
        panel: Option<Panel>,
        ports: &[String],
    ) -> Option<Vec<Value>> {
        let mut all = self.all();
        let is_its = |one: &Setup| one.by == by;
        if !takes && all.get(display).is_some_and(|one| !is_its(one)) {
            return None;
        }
        let before = all.remove(display).filter(is_its);
        let same = before.as_ref().filter(|one| one.ports == ports);
        let looked = same.map(|one| one.looked);
        let looked = looked.filter(|looked| looked.elapsed() < LOOKS);
        let mut touches = before.map(|one| one.touches).unwrap_or_default();
        touches.retain(|touch| touch["step"] == step);
        let one = Setup {
            by: by.to_string(),
            step,
            panel,
            ports: ports.to_vec(),
            looked: looked.unwrap_or_else(Instant::now),
            until: Instant::now() + SETUP_LASTS.saturating_sub(Duration::from_millis(500)),
            touches: Vec::new(),
        };
        all.insert(display.to_string(), one);
        Some(touches)
    }

    /// Whether it is over: another page can have taken it over since.
    fn end(&self, display: &str, by: Option<&str>) -> bool {
        let mut all = self.all();
        if all.get(display).is_some_and(|one| Some(&*one.by) != by) {
            return false;
        }
        all.remove(display);
        true
    }

    /// Whether it is set up now.
    fn hear(&self, display: &str, said: Value) -> bool {
        let mut all = self.all();
        let Some(own) = all.get_mut(display) else {
            return false;
        };
        if said["step"] == own.step && own.touches.len() < MOST {
            own.touches.push(said);
        }
        true
    }
}

fn no_panel() -> Wrong {
    let say = "This isn't how a touchscreen lies over a display.";
    Wrong::new(StatusCode::UNPROCESSABLE_ENTITY, "panel", say)
}

pub async fn put(State(shared): App, Path(id): Path<String>, body: Bytes) -> Answer {
    let _: WireTouchSetup = said(&body)?;
    let mut asked: Value = said(&body)?;
    if shared.logic.told(&id).is_none() {
        return Err(Wrong::missing());
    }
    let panel = &asked["panel"];
    let panel = (!panel.is_null()).then(|| panel_from(panel).ok_or_else(no_panel));
    let panel = panel.transpose()?;
    // It goes on with it as soon as the settings let it.
    let is_off = !reads_any(&shared);
    let ports = asked["ports"].as_array().into_iter().flatten();
    let ports = ports
        .filter_map(|port| port.as_str().map(str::to_string))
        .take(MOST_AT_ONCE);
    let ports: Vec<_> = ports.filter(|_| panel.is_none() && !is_off).collect();
    let panel = match shared.panels.setups.free_ones(&id, &ports) {
        _ if ports.is_empty() => panel,
        Some(before) => before,
        None => {
            let (own, id, ports) = (Arc::clone(&shared), id.clone(), ports.clone());
            let look = move || own.panels.free_ones(&id, &own.displays.all(), &ports);
            let looked = tokio::task::spawn_blocking(look).await;
            looked.map_err(|_| Wrong::failed())?
        }
    };
    let panel = panel.filter(|_| !is_off);
    let port = panel.as_ref().map(|panel| panel.port.clone());
    let reads = port.is_some();
    let by = (
        asked["by"].as_str().unwrap_or_default(),
        asked["takes"] == true,
    );
    // Before the page is told: it asks for the fingers then.
    let step = asked["show"]["step"].clone();
    let touches = shared.panels.setups.put(&id, by, step, panel, &ports);
    let touches = touches.ok_or_else(|| {
        let say = "The touch of this display is being set up in another window of the studio.";
        Wrong::new(StatusCode::CONFLICT, "elsewhere", say)
    })?;
    if !reads {
        let (own, id) = (Arc::clone(&shared), id.clone());
        let freed = tokio::task::spawn_blocking(move || own.panels.free(&id)).await;
        freed.map_err(|_| Wrong::failed())?;
    }
    let mut show = asked["show"].take();
    show["reads"] = reads.into();
    shared.logic.act(Some(&id), Act::Setup(Some(show))).await?;
    let connections = &shared.values.connections;
    let mut now = value!({ "pages": connections.of(&id), "touches": touches });
    if connections.is_far(&id) {
        now["far"] = true.into();
    }
    if is_off {
        now["off"] = true.into();
    }
    let how = match port {
        Some(port) => shared.panels.how(&id, &port),
        None if ports.is_empty() => None,
        None if ports.iter().any(|port| shared.panels.setups.has(&id, port)) => {
            let why = "Another display is being set up with this touchscreen now.";
            Some(value!({ "state": "wrong", "why": why }))
        }
        // None of those there were is there now, or free.
        None => Some(value!({ "state": "missing" })),
    };
    if let (Some(Value::Object(how)), Some(now)) = (how, now.as_object_mut()) {
        now.extend(how);
    }
    Ok(json(StatusCode::OK, &now))
}

pub async fn end(State(shared): App, Path(id): Path<String>, uri: Uri) -> Answer {
    let by = asked(&uri, "by");
    if shared.panels.setups.end(&id, by.as_deref()) {
        shared.panels.end_several(&id);
        shared.logic.act(Some(&id), Act::Setup(None)).await?;
    }
    Ok(StatusCode::NO_CONTENT.into_response())
}

/// Only from the page of the display itself: what is touched there is all that it can say.
pub async fn tell(State(shared): App, Extension(caller): Extension<Caller>, body: Bytes) -> Answer {
    let Caller::Display { id, .. } = &caller else {
        let say = "This is only for the page of the display.";
        return Err(Wrong::new(StatusCode::FORBIDDEN, "not-yours", say));
    };
    let _: WireSetupSaid = said(&body)?;
    let mut said: Value = said(&body)?;
    // Which one it was only the server knows, whatever the page says.
    let port = shared.panels.touched(id).filter(|_| said["usb"] == true);
    said.as_object_mut().map(|said| said.remove("port"));
    if let Some(port) = port {
        said["port"] = port.into();
    }
    if shared.panels.setups.hear(id, said) {
        return Ok(StatusCode::NO_CONTENT.into_response());
    }
    let say = "The touch of this display isn't set up now.";
    Err(Wrong::new(StatusCode::CONFLICT, "no-setup", say))
}
