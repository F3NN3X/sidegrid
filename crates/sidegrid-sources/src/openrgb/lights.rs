//! What a change makes of a device, and what is said of it. Nothing here talks to anybody.
use super::wire::{Device, EACH, Mode, OWN, Put};
use crate::reading::{Reading, finite};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

/// All devices together, in the list and in what is asked.
pub const ALL: &str = "all";
const BLACK: u32 = 0;
const KINDS: [&str; 21] = [
    "motherboard",
    "memory",
    "graphics",
    "cooler",
    "strip",
    "keyboard",
    "mouse",
    "mousemat",
    "headset",
    "headset-stand",
    "gamepad",
    "light",
    "speaker",
    "virtual",
    "drive",
    "case",
    "microphone",
    "accessory",
    "keypad",
    "laptop",
    "monitor",
];

/// What somebody wants of a device.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Want {
    Color(u32),
    /// 0 to 100.
    Level(f64),
    Off,
    /// As it was before the first change.
    Back,
}

/// Puts this behind what waits. What it makes no difference to any more goes, such as all but the last of a slider.
pub fn wait(waits: &mut Vec<Want>, want: Want) {
    let is_over = |last: &mut Want| match (*last, want) {
        // One that is off is on again by any brightness but 0, and then keeps its color.
        (Want::Level(last), Want::Level(now)) => last <= 0.0 || now > 0.0,
        (Want::Color(_), Want::Color(_)) | (Want::Off, Want::Off) | (Want::Back, Want::Back) => {
            true
        }
        _ => false,
    };
    while waits.pop_if(is_over).is_some() {}
    waits.push(want);
}

/// Why a light isn't given back: what is remembered isn't of what is there now.
pub const CHANGED: &str = "This light has changed in OpenRGB. Load a profile.";
const UNKNOWN: &str = "OpenRGB didn't say how this light was before. Load a profile.";

/// What is remembered of a device that was changed from here, until it is given back.
#[derive(Debug, Clone)]
pub struct Kept {
    before: Device,
    /// Its colors at full brightness, when it is dimmed by darker ones or is off.
    full: Option<Vec<u32>>,
    level: Option<f64>,
    /// The colors it had after the last change from here. With others somebody else has changed it.
    left: Vec<u32>,
    /// How many there were that nobody can tell from it. With another number since then, this can be of another one of them.
    twins: usize,
    is_unsure: bool,
}

impl Kept {
    pub fn new(device: &Device, twins: usize) -> Self {
        Self {
            twins,
            is_unsure: false,
            before: device.clone(),
            full: None,
            level: None,
            left: device.shown().to_vec(),
        }
    }

    /// There are so many now that nobody can tell from it. None at all is a line that was cut, or all of them unplugged.
    pub fn count(&mut self, twins: usize) {
        self.is_unsure |= twins > 0 && twins != self.twins;
    }

    /// Whether this device is as the last change from here left it.
    pub fn is_left(&self, device: &Device) -> bool {
        self.left == device.shown()
    }

    /// Whether this device can be made what is remembered.
    pub fn fits(&self, device: &Device) -> bool {
        let is_same = |at: usize| {
            let both = self.before.modes.get(at).zip(device.modes.get(at));
            both.is_some_and(|(before, now)| {
                (&before.name, before.value, before.flags) == (&now.name, now.value, now.flags)
            })
        };
        !self.is_unsure
            && self.before.colors.len() == device.colors.len()
            && self.before.active.is_some_and(is_same)
    }

    /// This device made what is remembered, when it can be.
    pub fn over(&self, device: &Device) -> Option<Device> {
        let at = self.before.active.filter(|_| self.fits(device))?;
        let mut next = device.clone();
        next.active = Some(at);
        next.modes[at].clone_from(&self.before.modes[at]);
        next.colors.clone_from(&self.before.colors);
        Some(next)
    }

    /// Something else changed all of it, such as a profile. What it was before the first change stays.
    pub fn forget(&mut self, device: &Device) {
        (self.full, self.level) = (None, None);
        self.left = device.shown().to_vec();
    }
}

/// "#ff8800", with or without the sign.
pub fn color_of(text: &str) -> Option<u32> {
    let digits = text.trim().trim_start_matches('#');
    if digits.len() != 6 || !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let rgb = u32::from_str_radix(digits, 16).ok()?;
    Some(rgb.swap_bytes() >> 8)
}

fn hex(color: u32) -> String {
    let [red, green, blue, _] = color.to_le_bytes();
    format!("#{red:02x}{green:02x}{blue:02x}")
}

fn dimmed(colors: &[u32], level: f64) -> Vec<u32> {
    let part = |byte: u8| (f64::from(byte) * level / 100.0).round() as u8;
    let one = |color: &u32| {
        let [red, green, blue, _] = color.to_le_bytes();
        u32::from_le_bytes([part(red), part(green), part(blue), 0])
    };
    colors.iter().map(one).collect()
}

/// The one color all of these are.
fn only(colors: &[u32]) -> Option<u32> {
    let first = *colors.first()?;
    colors.iter().all(|color| *color == first).then_some(first)
}

impl Device {
    /// By which it is known again: its number in the list is another one when something else is plugged in. What it is made from can name
    /// the very thing somebody owns, and is told to nobody.
    pub fn id(&self) -> String {
        let parts = [&self.name, &self.vendor, &self.serial, &self.location];
        let sum = Sha256::digest(format!("{} {parts:?}", self.kind));
        sum.iter()
            .take(6)
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }

    fn now(&self) -> Option<&Mode> {
        self.modes.get(self.active?)
    }

    /// The colors it has now, when it has any that are known.
    pub fn shown(&self) -> &[u32] {
        match self.now() {
            Some(mode) if mode.color_mode == EACH => &self.colors,
            Some(mode) if mode.color_mode == OWN => &mode.colors,
            _ => &[],
        }
    }

    /// Whether it does the same as this one: the same mode, as bright, in the same colors.
    pub fn is_lit_as(&self, other: &Self) -> bool {
        let brightness = |device: &Self| device.now().filter(|m| m.can_dim()).map(|m| m.brightness);
        self.active == other.active
            && self.shown() == other.shown()
            && brightness(self) == brightness(other)
    }

    fn show(&mut self, colors: Vec<u32>) {
        let Some(at) = self.active else { return };
        if self.modes[at].color_mode == EACH {
            self.colors = colors;
        } else {
            self.modes[at].colors = colors;
        }
    }

    /// The mode in which it shows what it is told: the one a program is to use, or else one that stays as it is.
    fn plain(&self) -> Option<usize> {
        ["Direct", "Custom", "Static"].iter().find_map(|name| {
            let is_it = |mode: &Mode| {
                let own = mode.name.strip_suffix(&[0]).unwrap_or(&mode.name);
                own.eq_ignore_ascii_case(name.as_bytes()) && (mode.has_each() || mode.has_own())
            };
            self.modes.iter().position(is_it)
        })
    }

    fn turn_plain(&mut self) -> bool {
        let Some(at) = self.plain() else { return false };
        self.active = Some(at);
        let mode = &mut self.modes[at];
        mode.color_mode = if mode.has_each() { EACH } else { OWN };
        let least = mode.colors_min.clamp(1, 64) as usize;
        if mode.colors.len() < least {
            mode.colors.resize(least, BLACK);
        }
        true
    }

    /// Whether a change of what it does now is written to its own memory.
    pub fn saves_itself(&self) -> bool {
        self.now().is_some_and(Mode::saves_itself)
    }

    /// It with all of these done, one after another as if each was sent, and what is remembered of it then. Of each: why it can't be.
    pub fn with(
        &self,
        wants: &[Want],
        mut kept: Option<Kept>,
        twins: usize,
    ) -> (Self, Option<Kept>, Vec<Result<(), &'static str>>) {
        let mut next = self.clone();
        let one = |want: &Want| {
            if *want == Want::Back && kept.is_none() {
                // What was never changed from here is as it was.
                return Ok(());
            }
            let mut now = kept.clone().unwrap_or_else(|| Kept::new(&next, twins));
            next = next.with_one(*want, &mut now)?;
            kept = (*want != Want::Back).then_some(now);
            Ok(())
        };
        let went = wants.iter().map(one).collect();
        (next, kept, went)
    }

    fn with_one(&self, want: Want, kept: &mut Kept) -> Result<Self, &'static str> {
        let mut next = self.clone();
        if kept.left != self.shown() {
            kept.forget(self);
        }
        match want {
            Want::Back => {
                kept.before.active.ok_or(UNKNOWN)?;
                next = kept.over(self).ok_or(CHANGED)?;
            }
            Want::Color(color) => {
                let lights = next.plain_lights()?;
                kept.full = Some(vec![color; lights]);
                let level = kept.level.filter(|level| *level > 0.0).unwrap_or(100.0);
                next.show(dimmed(&vec![color; lights], level));
                kept.level = Some(level);
            }
            Want::Off => {
                let full = kept.full.take().unwrap_or_else(|| self.shown().to_vec());
                let lights = next.plain_lights()?;
                let is_same = full.len() == lights && next.active == self.active;
                kept.full = is_same.then_some(full);
                next.show(vec![BLACK; lights]);
            }
            Want::Level(level) => next.dim(level, kept)?,
        }
        kept.left = next.shown().to_vec();
        Ok(next)
    }

    /// Turns to the mode that shows what it is told, and says how many colors that has.
    fn plain_lights(&mut self) -> Result<usize, &'static str> {
        match self.turn_plain() {
            true => Ok(self.shown().len()),
            false => Err("This light can't be set to one color."),
        }
    }

    fn dim(&mut self, level: f64, kept: &mut Kept) -> Result<(), &'static str> {
        let is_dark = only(self.shown()) == Some(BLACK);
        let full = kept
            .full
            .clone()
            .filter(|full| full.len() == self.shown().len());
        let mode = self.active.and_then(|at| self.modes.get_mut(at));
        if let Some(mode) = mode.filter(|mode| mode.can_dim()) {
            let (least, most) = (
                f64::from(mode.brightness_min),
                f64::from(mode.brightness_max),
            );
            mode.brightness = (least + (most - least) * level / 100.0).round() as u32;
            // It was switched off, and is on again.
            if let Some(full) = full.filter(|_| is_dark && level > 0.0) {
                self.show(full);
            }
            return Ok(());
        }
        if self.shown().is_empty() {
            return Err(
                "This light can't be dimmed while it shows an effect. Choose a color first.",
            );
        }
        let full = full.unwrap_or_else(|| self.shown().to_vec());
        self.show(dimmed(&full, level));
        (kept.full, kept.level) = (Some(full), Some(level));
        Ok(())
    }

    /// What has to be sent to make this of what it `was`. None of it when it is so already.
    pub fn puts<'a>(&'a self, was: Option<&Device>) -> Vec<Put<'a>> {
        let Some(at) = self.active else {
            return Vec::new();
        };
        let mode = &self.modes[at];
        let is_mode_same =
            was.is_some_and(|was| was.active == self.active && was.now() == Some(mode));
        let is_same = is_mode_same && was.is_some_and(|was| was.colors == self.colors);
        let mut puts = Vec::new();
        if !is_mode_same {
            puts.push(Put::Mode(at, mode));
        }
        if mode.color_mode == EACH && !is_same {
            puts.push(Put::Lights(&self.colors));
        }
        puts
    }

    /// How bright it is, when somebody knows.
    fn level(&self, kept: Option<&Kept>) -> Option<f64> {
        if let Some(mode) = self.now().filter(|mode| mode.can_dim()) {
            let (least, most) = (
                f64::from(mode.brightness_min),
                f64::from(mode.brightness_max),
            );
            let level = (f64::from(mode.brightness) - least) / (most - least) * 100.0;
            return Some(level.clamp(0.0, 100.0).round());
        }
        // One that can't be dimmed by itself is as bright as the color that was chosen here, or as much darker as it was made.
        let kept = kept.filter(|kept| kept.left == self.shown())?;
        kept.full.as_ref()?;
        Some(kept.level.unwrap_or(100.0))
    }
}

/// What several have in common.
fn same<T: PartialEq + Copy>(mut all: impl Iterator<Item = Option<T>>) -> Option<T> {
    let first = all.next()??;
    all.all(|one| one == Some(first)).then_some(first)
}

fn row(id: &str, name: &str, own: &[(&Device, Option<&Kept>)]) -> Value {
    let color = same(own.iter().map(|(device, _)| only(device.shown())));
    // Of several the middle of those that are known, so that all of them can be dimmed from there.
    let levels = own.iter().filter_map(|(device, kept)| device.level(*kept));
    let levels: Vec<_> = levels.collect();
    let level =
        (!levels.is_empty()).then(|| (levels.iter().sum::<f64>() / levels.len() as f64).round());
    let is_off = |device: &Device| only(device.shown()).map(|color| color == BLACK);
    let is_off = same(own.iter().map(|(device, _)| is_off(device)));
    let known = |device: &Device| !device.shown().is_empty();
    let state = match is_off {
        Some(true) => Some("off"),
        // An effect, or several colors.
        _ if own
            .iter()
            .any(|(device, _)| known(device) || device.now().is_some()) =>
        {
            Some("on")
        }
        _ => None,
    };
    let kind = own.first().filter(|_| id != ALL);
    json!({
        "id": id,
        "name": name,
        "kind": kind.map(|(device, _)| KINDS.get(device.kind as usize).unwrap_or(&"other")),
        "lights": own.iter().map(|(device, _)| device.colors.len()).sum::<usize>(),
        "color": color.map(hex),
        "brightness": level.map(finite),
        "state": state,
        "saves": own.iter().any(|(device, _)| device.saves_itself()),
        "changed": own.iter().any(|(_, kept)| kept.is_some()),
    })
}

/// `devices`: each with what is remembered of it, without those that are hidden.
pub fn readings(devices: &[(&Device, Option<&Kept>)], profiles: &[String]) -> Vec<Reading> {
    let mut rows = Vec::new();
    if !devices.is_empty() {
        rows.push(row(ALL, "All lights", devices));
    }
    let mut ids: Vec<String> = Vec::new();
    for (device, _) in devices {
        let id = device.id();
        if ids.contains(&id) {
            continue;
        }
        // Two that nobody can tell apart are one here.
        let own: Vec<_> = devices
            .iter()
            .filter(|(one, _)| one.id() == id)
            .copied()
            .collect();
        rows.push(row(&id, &device.name, &own));
        ids.push(id);
    }
    let profiles: Vec<_> = profiles
        .iter()
        .map(|name| json!({ "id": name, "name": name }))
        .collect();
    vec![
        Reading::new("openrgb.connected", true),
        Reading::new("openrgb.main", (!devices.is_empty()).then_some(ALL)),
        Reading::new("openrgb.devices", rows),
        Reading::new("openrgb.profiles", profiles),
    ]
}

pub fn nothing() -> Vec<Reading> {
    vec![
        Reading::new("openrgb.connected", false),
        Reading::empty("openrgb.main"),
        Reading::empty("openrgb.devices"),
        Reading::empty("openrgb.profiles"),
    ]
}
