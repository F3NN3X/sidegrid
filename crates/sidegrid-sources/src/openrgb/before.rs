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
}

impl Picture {
    /// This device as it was before. None: it isn't what the scene left any more, or can't be that again.
    pub fn over(&self, device: &Device) -> Option<Device> {
        let is_left = self.left.is_lit_as(device);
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
    /// A step of this scene makes `left` of what was there. When that is what the scene itself had made, what was before that stays.
    pub fn note(&mut self, scene: &str, key: &Key, before: Before, left: &Device) {
        let own = self.0.entry(scene.to_string()).or_default();
        let left = left.clone();
        match own.get_mut(key) {
            Some(picture) if picture.left.is_lit_as(&before.device) => picture.left = left,
            _ => _ = own.insert(key.clone(), Picture { before, left }),
        }
    }

    pub fn take(&mut self, scene: &str) -> Option<HashMap<Key, Picture>> {
        self.0.remove(scene)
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
