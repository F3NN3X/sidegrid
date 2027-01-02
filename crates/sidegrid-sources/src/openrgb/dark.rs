//! The lights that are off because the PC sleeps, and how each was. It is on the disk before any of them goes off, so they come on again
//! also when Sidegrid, OpenRGB or the PC was started again in between.
use super::wire::{Device, Mode};
use crate::host::Context;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::time::Duration;
use tokio::time::Instant;

type Key = (String, usize);

/// So long a light has to stay on before it is forgotten that it was off.
const STAYS: Duration = Duration::from_millis(if cfg!(test) { 400 } else { 10_000 });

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
    lit: Look,
    dark: Look,
    /// When it was first sent or seen lit on this line.
    #[serde(skip)]
    since: Option<Instant>,
}

impl Off {
    pub fn new((id, nth): Key, lit: &Device, dark: &Device) -> Option<Self> {
        Some(Self {
            id,
            nth,
            lit: Look::of(lit)?,
            dark: Look::of(dark)?,
            since: None,
        })
    }

    /// Whether this device is still off. How bright it would be says nothing: an OpenRGB that was started again has that from somewhere else.
    /// The line can have been cut between the mode and the colors, on the way there or back.
    fn is_dark(&self, device: &Device) -> bool {
        let (lit, dark) = (Some(self.lit.at), Some(self.dark.at));
        let shown = device.shown();
        let is_black = !shown.is_empty() && shown.iter().all(|color| *color == 0);
        let is_half = device.active == dark && lit != dark && shown == self.lit.colors;
        is_half || (is_black && (device.active == lit || device.active == dark))
    }
}

#[derive(Default)]
pub struct Dark {
    all: Vec<Off>,
    /// What stands there and can't be understood stays there.
    others: Vec<Value>,
    /// What an earlier run left is known. Nothing is written over it before.
    is_read: bool,
    /// The disk has something else.
    is_new: bool,
}

impl Dark {
    /// Whether it is known what an earlier run left. It is tried again each time.
    pub async fn read(&mut self, ctx: &Context) -> bool {
        if !self.is_read
            && let Ok(kept) = ctx.kept().await
        {
            let all = kept.map(|mut kept| match kept.get_mut("off").map(Value::take) {
                Some(Value::Array(all)) => all,
                _ => vec![kept],
            });
            for own in all.unwrap_or_default() {
                match Off::deserialize(&own) {
                    Ok(off) => self.all.push(off),
                    Err(_) => self.others.push(own),
                }
            }
            self.is_read = true;
        }
        self.is_read
    }

    /// Whether it is on the disk now.
    pub async fn write(&mut self, ctx: &Context) -> bool {
        if self.is_new {
            let own = self.all.iter().map(|off| json!(off));
            let all: Vec<_> = own.chain(self.others.iter().cloned()).collect();
            self.is_new = !ctx.keep(json!({ "off": all })).await;
        }
        !self.is_new
    }

    /// On another line all of it is looked at anew.
    pub fn begins(&mut self) {
        self.all.iter_mut().for_each(|off| off.since = None);
    }

    pub fn is_empty(&self) -> bool {
        self.all.is_empty()
    }

    pub fn has(&self, id: &str) -> bool {
        self.all.iter().any(|off| off.id == id)
    }

    pub fn add(&mut self, off: Off) {
        self.all
            .retain(|own| (&own.id, own.nth) != (&off.id, off.nth));
        self.all.push(off);
        self.is_new = true;
    }

    /// Somebody has this light do something else now, and those that nobody can tell from it.
    pub fn forget(&mut self, id: &str) {
        let count = self.all.len();
        self.all.retain(|off| off.id != id);
        self.is_new |= self.all.len() != count;
    }

    /// The device lit again, when it is off. It is known for [`STAYS`] longer, as an OpenRGB that still looks for devices can have it off once
    /// more. What shows something else was changed by somebody, who has the last word. Of several that nobody can tell apart, one that is
    /// off without an entry takes that of another: better the wrong color than none.
    pub fn next(&mut self, (id, nth): &Key, device: &Device) -> Option<Device> {
        let mut own = (0..self.all.len()).filter(|at| self.all[*at].id == *id);
        let at = own.clone().find(|at| self.all[*at].nth == *nth);
        let at = at.or_else(|| own.find(|at| self.all[*at].is_dark(device)))?;
        let off = &mut self.all[at];
        let (is_dark, next) = (off.is_dark(device), off.lit.over(device));
        let is_lit = next.as_ref().is_some_and(|next| next.is_lit_as(device));
        if is_dark && next.is_none() {
            return None;
        }
        let since = *off.since.get_or_insert_with(Instant::now);
        if !(is_dark || is_lit) || since.elapsed() >= STAYS {
            self.all.remove(at);
            self.is_new = true;
        }
        next.filter(|_| is_dark)
    }

    /// When the lights have to be looked at again.
    pub fn due(&self) -> Option<Instant> {
        let all = self.all.iter().filter_map(|off| Some(off.since? + STAYS));
        all.filter(|at| *at > Instant::now()).min()
    }
}
