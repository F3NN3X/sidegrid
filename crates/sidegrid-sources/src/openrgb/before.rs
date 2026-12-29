//! How each light was before a scene, and what the scene made of it. It is known as long as Sidegrid runs.
use super::lights::Kept;
use super::wire::Device;
use std::collections::HashMap;

type Key = (String, usize);

/// A device as it is just before a step of a scene, with what is remembered of it then.
pub struct Before {
    device: Device,
    kept: Kept,
    memory: Option<Kept>,
}

impl Before {
    pub fn new(device: &Device, memory: Option<&Kept>, twins: usize) -> Self {
        Self {
            device: device.clone(),
            kept: Kept::new(device, twins),
            memory: memory.cloned(),
        }
    }
}

pub struct Picture {
    before: Before,
    left: Device,
    /// Somebody changed it since, also when it is the same again by now.
    since: bool,
}

impl Picture {
    /// This device as it was before. None: it isn't what the scene left any more, or can't be that again.
    pub fn over(&self, device: &Device) -> Option<Device> {
        // The step never came to it, or somebody was here first.
        if self.before.device.is_lit_as(device) {
            return Some(device.clone());
        }
        let is_left = !self.since && self.left.is_lit_as(device);
        let next = || self.before.kept.over(device);
        is_left.then(next).flatten()
    }

    /// What was remembered of it before.
    pub fn memory(&self) -> Option<Kept> {
        self.before.memory.clone()
    }
}

/// By the scene and the device.
#[derive(Default)]
pub struct Pictures(HashMap<String, HashMap<Key, Picture>>);

impl Pictures {
    /// A step of this scene makes `left` of what was there, and has this light from now on, and no other scene. What another scene or this
    /// one had made is no "before": then theirs is taken over. What ends as it began is left out.
    pub fn note(&mut self, scene: &str, key: &Key, before: Before, left: &Device) {
        let had: Vec<_> = self
            .0
            .values_mut()
            .filter_map(|own| own.remove(key))
            .collect();
        let is_theirs = |own: &Picture| own.over(&before.device).is_some();
        let theirs = had.into_iter().find(is_theirs).map(|own| own.before);
        let before = theirs.unwrap_or(before);
        if !before.device.is_lit_as(left) {
            let picture = Picture {
                before,
                left: left.clone(),
                since: false,
            };
            let own = self.0.entry(scene.to_string()).or_default();
            own.insert(key.clone(), picture);
        }
        self.0.retain(|_, own| !own.is_empty());
    }

    /// Somebody who is no scene has changed this light.
    pub fn changed(&mut self, key: &Key) {
        let all = self.0.values_mut().filter_map(|own| own.get_mut(key));
        all.for_each(|picture| picture.since = true);
    }

    /// The scenes that have something to give back.
    pub fn scenes(&self) -> impl Iterator<Item = &String> {
        self.0.keys()
    }

    pub fn keys(&self, scene: &str) -> Vec<Key> {
        let own = self.0.get(scene);
        own.into_iter().flat_map(HashMap::keys).cloned().collect()
    }

    pub fn get(&self, scene: &str, key: &Key) -> Option<&Picture> {
        self.0.get(scene)?.get(key)
    }

    pub fn remove(&mut self, scene: &str, key: &Key) {
        if let Some(own) = self.0.get_mut(scene) {
            own.remove(key);
        }
        self.0.retain(|_, own| !own.is_empty());
    }

    /// Looks how many there are now of each that nobody can tell from it.
    pub fn count(&mut self, twins: impl Fn(&str) -> usize) {
        for ((id, _), picture) in self.0.values_mut().flatten() {
            picture.before.kept.count(twins(id));
            if let Some(memory) = &mut picture.before.memory {
                memory.count(twins(id));
            }
        }
    }
}
