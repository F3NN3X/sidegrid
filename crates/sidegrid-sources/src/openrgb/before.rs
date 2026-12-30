//! How each light was before a scene, and what the scene made of it. It is known as long as Sidegrid runs.
use super::lights::Kept;
use super::wire::Device;
use std::collections::{HashMap, HashSet};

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
    /// Its scene began by itself.
    itself: bool,
    /// What a scene that somebody ran had made of it before that, with its name: that comes back with this.
    under: Vec<(String, Picture)>,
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
pub struct Pictures {
    all: HashMap<String, HashMap<Key, Picture>>,
    /// The scenes that began by themselves the last time.
    itself: HashSet<String>,
}

impl Pictures {
    /// A step of this scene comes. `itself`: the scene began by itself.
    pub fn begins(&mut self, scene: &str, itself: bool) {
        match itself {
            true => _ = self.itself.insert(scene.to_string()),
            false => _ = self.itself.remove(scene),
        }
    }

    /// A step of this scene makes `left` of what was there, and has this light from now on, and no other scene. What another scene or this
    /// one had made is no "before": then theirs is taken over. But one that began by itself goes back to what somebody's own scene made. What
    /// ends as it began is left out.
    pub fn note(&mut self, scene: &str, key: &Key, before: Before, left: &Device) {
        let itself = self.itself.contains(scene);
        let had = self.all.iter_mut();
        let had = had.filter_map(|(id, own)| Some((id.clone(), own.remove(key)?)));
        let (mut under, mut chain) = (Vec::new(), Vec::new());
        for (id, mut own) in had.collect::<Vec<_>>() {
            if itself && !own.itself {
                under.push((id, own));
                continue;
            }
            let below = std::mem::take(&mut own.under);
            chain.push(own);
            match itself {
                true => under.extend(below),
                false => chain.extend(below.into_iter().map(|(_, own)| own)),
            }
        }
        let mut before = before;
        for own in chain {
            if own.over(&before.device).is_some() {
                before = own.before;
            }
        }
        if before.device.is_lit_as(left) {
            self.restore(key, under);
        } else {
            let picture = Picture {
                before,
                left: left.clone(),
                since: false,
                itself,
                under,
            };
            let own = self.all.entry(scene.to_string()).or_default();
            own.insert(key.clone(), picture);
        }
        self.all.retain(|_, own| !own.is_empty());
    }

    fn restore(&mut self, key: &Key, under: Vec<(String, Picture)>) {
        for (scene, own) in under {
            let all = self.all.entry(scene).or_default();
            all.insert(key.clone(), own);
        }
    }

    /// Somebody who is no scene has changed this light.
    pub fn changed(&mut self, key: &Key) {
        for picture in self.all.values_mut().filter_map(|own| own.get_mut(key)) {
            picture.since = true;
            picture
                .under
                .iter_mut()
                .for_each(|(_, own)| own.since = true);
        }
    }

    /// The scenes that have something to give back, also when another one that began by itself has it now.
    pub fn scenes(&self) -> impl Iterator<Item = &String> {
        let under = self.all.values().flat_map(HashMap::values);
        let under = under.flat_map(|own| &own.under).map(|(id, _)| id);
        self.all.keys().chain(under)
    }

    /// Only these scenes are left. What was under one that is gone goes back from what that one left, as nobody else does that now.
    pub fn only(&mut self, is_there: impl Fn(&str) -> bool) {
        let gone = self.all.extract_if(|id, _| !is_there(id));
        let gone: Vec<_> = gone.flat_map(|(_, own)| own).collect();
        for (key, picture) in gone {
            for (scene, mut own) in picture.under {
                if own.over(&picture.before.device).is_some() {
                    (own.left, own.since) = (picture.left.clone(), picture.since);
                }
                if !own.before.device.is_lit_as(&own.left) {
                    self.restore(&key, vec![(scene, own)]);
                }
            }
        }
        self.all.retain(|id, _| is_there(id));
        let all = self.all.values_mut().flat_map(HashMap::values_mut);
        all.for_each(|own| own.under.retain(|(id, _)| is_there(id)));
    }

    /// Takes what this scene made out from under the ones that began by themselves: those go back to what was before both. Whether there
    /// was any.
    pub fn withdraw(&mut self, scene: &str) -> bool {
        let (mut is_any, mut free) = (false, Vec::new());
        for all in self.all.values_mut() {
            all.retain(|key, picture| {
                let mine = picture.under.extract_if(.., |(id, _)| id == scene);
                for (_, own) in mine.collect::<Vec<_>>() {
                    if own.over(&picture.before.device).is_some() {
                        picture.before = own.before;
                        is_any = true;
                    }
                }
                let is_over = picture.before.device.is_lit_as(&picture.left);
                if is_over {
                    free.push((key.clone(), std::mem::take(&mut picture.under)));
                }
                !is_over
            });
        }
        for (key, under) in free {
            self.restore(&key, under);
        }
        self.all.retain(|_, own| !own.is_empty());
        is_any
    }

    pub fn keys(&self, scene: &str) -> Vec<Key> {
        let own = self.all.get(scene);
        own.into_iter().flat_map(HashMap::keys).cloned().collect()
    }

    pub fn get(&self, scene: &str, key: &Key) -> Option<&Picture> {
        self.all.get(scene)?.get(key)
    }

    /// This scene has no part in it any more. What was under it is there again.
    pub fn remove(&mut self, scene: &str, key: &Key) {
        let own = self.all.get_mut(scene).and_then(|own| own.remove(key));
        self.restore(key, own.map(|own| own.under).unwrap_or_default());
        self.all.retain(|_, own| !own.is_empty());
    }

    /// Looks how many there are now of each that nobody can tell from it.
    pub fn count(&mut self, twins: impl Fn(&str) -> usize) {
        for ((id, _), picture) in self.all.values_mut().flatten() {
            let under = picture.under.iter_mut().map(|(_, own)| &mut own.before);
            for before in under.chain([&mut picture.before]) {
                before.kept.count(twins(id));
                if let Some(memory) = &mut before.memory {
                    memory.count(twins(id));
                }
            }
        }
    }
}
