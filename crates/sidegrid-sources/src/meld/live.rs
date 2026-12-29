use super::*;
use crate::onair::MOST_SCENES;
use std::collections::HashMap;

/// What it has said so far.
#[derive(Default)]
pub(super) struct Live {
    /// What each property is called, by its number.
    names: HashMap<String, String>,
    pub streaming: Option<bool>,
    pub recording: Option<bool>,
    stream_start: Option<i64>,
    record_start: Option<i64>,
    /// The scenes and tracks, by their ids.
    items: Value,
    /// How far the microphone's fader is up, 0-100.
    pub level: Option<f64>,
}

/// It says only that something runs, so since when is known only of what began while somebody listened.
fn turn(is_on: &mut Option<bool>, start: &mut Option<i64>, now: Option<bool>) {
    if now != Some(true) {
        *start = None;
    } else if *is_on == Some(false) {
        *start = Some(jiff::Timestamp::now().as_millisecond());
    }
    *is_on = now;
}

/// What people read for a scene. One for an upright picture says so: it can have the name of another one.
fn called(scene: &Value) -> Option<String> {
    let name = scene["name"].as_str()?;
    Some(match scene["vertical"] == true {
        true => format!("{name} (vertical)"),
        false => name.to_string(),
    })
}

impl Live {
    /// From the properties as it says them first: of each its number, its name, what tells of a change, and what it is.
    pub fn begin(properties: &Value) -> Self {
        let mut live = Self::default();
        for one in properties.as_array().into_iter().flatten() {
            if let Some(name) = one[1].as_str() {
                live.names.insert(one[0].to_string(), name.to_string());
                live.set(name, &one[3]);
            }
        }
        live
    }

    /// From what is another one now, by the numbers of the properties.
    pub fn change(&mut self, properties: &Value) {
        for (number, value) in properties.as_object().into_iter().flatten() {
            if let Some(name) = self.names.get(number).cloned() {
                self.set(&name, value);
            }
        }
    }

    fn set(&mut self, name: &str, value: &Value) {
        match name {
            "isStreaming" => turn(&mut self.streaming, &mut self.stream_start, value.as_bool()),
            "isRecording" => turn(&mut self.recording, &mut self.record_start, value.as_bool()),
            "session" => self.items = value["items"].clone(),
            _ => {}
        }
    }

    /// What it says of a track that is observed: which, how far it is up from 0 to 1, and whether it is muted.
    pub fn gain(&mut self, args: &Value, observed: Option<&str>) {
        let Some(track) = args[0].as_str().filter(|id| Some(*id) == observed) else {
            return;
        };
        let gain = args[1].as_f64();
        self.level = gain.map(|gain| (gain * 100.0).clamp(0.0, 100.0).round());
        let item = self.items.get_mut(track).and_then(Value::as_object_mut);
        if let (Some(item), Some(muted)) = (item, args[2].as_bool()) {
            item.insert("muted".into(), muted.into());
        }
    }

    fn of<'a>(&'a self, kind: &'a str) -> impl Iterator<Item = (&'a String, &'a Value)> {
        let all = self.items.as_object().into_iter().flatten();
        all.filter(move |(_, item)| item["type"] == kind)
    }

    fn scenes(&self) -> Vec<(&String, &Value)> {
        let mut all: Vec<_> = self.of("scene").collect();
        all.sort_by_key(|(_, scene)| scene["index"].as_i64());
        all
    }

    /// The scene with this id, or else the first with this name.
    pub fn scene(&self, target: &str) -> Option<&str> {
        let all = self.scenes();
        let by_id = all.iter().find(|(id, _)| *id == target);
        let is_named = |scene: &Value| {
            scene["name"] == target || called(scene).is_some_and(|name| name == target)
        };
        let found = by_id.or_else(|| all.iter().find(|(_, scene)| is_named(scene)));
        found.map(|(id, _)| id.as_str())
    }

    /// The track with this id, or else with this name: first one that is in every scene, as a microphone is.
    pub fn track(&self, mic: Option<&str>) -> Option<&str> {
        let mic = mic?;
        let mut named: Vec<_> = self
            .of("track")
            .filter(|(id, track)| *id == mic || track["name"] == mic)
            .collect();
        named.sort_by_key(|(id, track)| (*id != mic, track["parent"].is_string()));
        named.first().map(|(id, _)| id.as_str())
    }

    pub fn muted(&self, mic: Option<&str>) -> Option<bool> {
        self.items[self.track(mic)?]["muted"].as_bool()
    }

    pub fn readings(&self, connected: bool, mic: Option<&str>) -> Vec<Reading> {
        let (state, since) = match (self.streaming, self.recording) {
            (Some(true), _) => ("live", self.stream_start),
            (_, Some(true)) => ("recording", self.record_start),
            _ => ("off", None),
        };
        let row = |(id, scene): (&String, &Value)| {
            let state = if scene["current"] == true {
                "on"
            } else {
                "off"
            };
            Some(json!({ "id": id, "name": called(scene)?, "state": state }))
        };
        let scenes = self.scenes().into_iter().filter_map(row).take(MOST_SCENES);
        let scenes: Vec<_> = scenes.collect();
        let muted = self.muted(mic);
        vec![
            Reading::new("meld.connected", connected),
            Reading::new("meld.streaming", self.streaming),
            Reading::new("meld.recording", self.recording),
            Reading::new("meld.state", state),
            Reading::new("meld.since", since),
            Reading::new("meld.recording-since", self.record_start),
            Reading::new("meld.scenes", connected.then_some(scenes)),
            Reading::new("meld.muted", muted),
            Reading::new("meld.level", self.level),
        ]
    }
}
