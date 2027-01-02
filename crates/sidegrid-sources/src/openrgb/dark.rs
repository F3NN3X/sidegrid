//! The lights that are off because the PC sleeps, and how each was. It is on the disk before any of them goes off, so they come on again
//! also when Sidegrid, OpenRGB or the PC was started again in between.
use super::wire::{Device, EACH, Mode, OWN};
use crate::host::Context;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

type Key = (String, usize);

/// What a device does: which of its modes, and in which colors.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Look {
    at: usize,
    mode: Mode,
    colors: Vec<u32>,
}

impl Look {
    fn of(device: &Device) -> Option<Self> {
        let at = device.active?;
        Some(Self {
            at,
            mode: device.modes.get(at)?.clone(),
            colors: device.colors.clone(),
        })
    }

    fn is_mode_of(&self, device: &Device) -> bool {
        let now = device.modes.get(self.at);
        let is_same = |now: &Mode| {
            let own = |mode: &Mode| (mode.color_mode, mode.brightness);
            own(now) == own(&self.mode) && (now.color_mode != OWN || now.colors == self.mode.colors)
        };
        device.active == Some(self.at) && now.is_some_and(is_same)
    }

    /// This device made so, when it can be.
    fn over(&self, device: &Device) -> Option<Device> {
        let own = |mode: &Mode| (mode.name.clone(), mode.value, mode.flags);
        let now = device.modes.get(self.at)?;
        if own(now) != own(&self.mode) || device.colors.len() != self.colors.len() {
            return None;
        }
        let mut next = device.clone();
        next.active = Some(self.at);
        next.modes[self.at].clone_from(&self.mode);
        next.colors.clone_from(&self.colors);
        Some(next)
    }
}

/// One light that is off for the sleep.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Off {
    id: String,
    nth: usize,
    /// How many there were that nobody can tell from it.
    twins: usize,
    lit: Look,
    dark: Look,
}

impl Off {
    pub fn new((id, nth): Key, twins: usize, lit: &Device, dark: &Device) -> Option<Self> {
        Some(Self {
            id,
            nth,
            twins,
            lit: Look::of(lit)?,
            dark: Look::of(dark)?,
        })
    }

    /// This device lit again. None: somebody has changed it since, and they have the last word. The line can have been cut between the mode
    /// and the colors, on the way there or back, so either can be of before.
    pub fn over(&self, device: &Device) -> Option<Device> {
        let both = [&self.lit, &self.dark];
        let now = both.iter().find(|look| look.is_mode_of(device))?;
        let is_ours =
            now.mode.color_mode != EACH || both.iter().any(|look| look.colors == device.colors);
        is_ours.then(|| self.lit.over(device)).flatten()
    }
}

#[derive(Default)]
pub struct Dark {
    all: Vec<Off>,
    /// What an earlier run left is known. Nothing is written over it before.
    pub is_read: bool,
    /// The disk has something else.
    is_new: bool,
}

impl Dark {
    pub async fn read(&mut self, ctx: &Context) {
        if self.is_read {
            return;
        }
        if let Ok(kept) = ctx.kept().await {
            let all = kept.and_then(|mut kept| kept.get_mut("off").map(Value::take));
            self.all = all
                .and_then(|all| serde_json::from_value(all).ok())
                .unwrap_or_default();
            self.is_read = true;
        }
    }

    /// Whether it is on the disk now.
    pub async fn write(&mut self, ctx: &Context) -> bool {
        if self.is_new {
            self.is_new = !ctx.keep(json!({ "off": self.all })).await;
        }
        !self.is_new
    }

    pub fn is_empty(&self) -> bool {
        self.all.is_empty()
    }

    pub fn add(&mut self, off: Off) {
        self.remove(&(off.id.clone(), off.nth));
        self.all.push(off);
        self.is_new = true;
    }

    pub fn remove(&mut self, key: &Key) {
        let count = self.all.len();
        self.all.retain(|off| (&off.id, off.nth) != (&key.0, key.1));
        self.is_new |= self.all.len() != count;
    }

    /// What is known of this light. With another number of twins it can be another one of them, which matters when they weren't lit alike.
    pub fn find(&self, key: &Key, twins: usize) -> Option<&Off> {
        let mut own = self.all.iter().filter(|off| off.id == key.0);
        let off = own.clone().find(|off| off.nth == key.1)?;
        let is_sure = off.twins == twins || own.all(|one| one.lit == off.lit);
        is_sure.then_some(off)
    }
}
