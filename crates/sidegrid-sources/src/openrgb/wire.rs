//! What goes over the line to OpenRGB's SDK server and back, written from the description of the protocol that OpenRGB publishes
//! (Documentation/OpenRGBSDK.md and RGBControllerAPI.md). Numbers have their lowest byte first.
//!
//! [`Put`] is all that can be sent to change something. Saving to a device's own memory, saving or deleting a profile, resizing a zone and
//! looking for devices again are packets of that protocol too, and are left out on purpose: nothing here can write them.

use serde::{Deserialize, Serialize};

/// The newest version that is spoken here. From 6 on much is another one.
pub const NEWEST: u32 = 5;
/// The oldest: before it nobody says whether a device can be dimmed.
pub const OLDEST: u32 = 3;
pub const HEADER: usize = 16;
/// All that is taken of one look at everything.
pub const LARGEST: usize = 16 << 20;
/// The longest name that is taken, in characters, and the most profiles.
const LONGEST: usize = 200;
const MOST_PROFILES: usize = 200;
const MAGIC: &[u8; 4] = b"ORGB";
/// Sent by the server when its list of devices is another one.
pub const CHANGED: u32 = 100;

/// What is asked for. The answer has the same number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ask {
    Count = 0,
    Device = 1,
    Version = 40,
    Profiles = 150,
}

/// What changes something.
pub enum Put<'a> {
    /// What this program is called in OpenRGB.
    Name(&'a str),
    LoadProfile(&'a str),
    /// The color of each light, for a mode that has one for each.
    Lights(&'a [u32]),
    /// The mode with this place in the list, as it is to be.
    Mode(usize, &'a Mode),
}

#[derive(Debug, PartialEq)]
pub struct Packet {
    pub id: u32,
    pub device: u32,
    pub body: Vec<u8>,
}

pub fn packet(id: u32, device: u32, body: &[u8]) -> Vec<u8> {
    let mut all = MAGIC.to_vec();
    for number in [device, id, body.len() as u32] {
        all.extend(number.to_le_bytes());
    }
    all.extend(body);
    all
}

/// Somebody else than OpenRGB, or a packet that is larger than any it would send.
#[derive(Debug, PartialEq)]
pub struct Strange;

/// The first packet in these bytes, taken out of them. None: it isn't whole yet. `most`: how large it may be.
pub fn first(bytes: &mut Vec<u8>, most: usize) -> Result<Option<Packet>, Strange> {
    let begin = bytes.len().min(MAGIC.len());
    if bytes[..begin] != MAGIC[..begin] {
        return Err(Strange);
    }
    let mut head = Reader(bytes.get(4..HEADER).unwrap_or_default());
    let (Some(device), Some(id), Some(size)) = (head.u32(), head.u32(), head.u32()) else {
        return Ok(None);
    };
    let size = size as usize;
    if size > most {
        return Err(Strange);
    }
    if bytes.len() < HEADER + size {
        return Ok(None);
    }
    let rest = bytes.split_off(HEADER + size);
    let body = std::mem::replace(bytes, rest).split_off(HEADER);
    Ok(Some(Packet { id, device, body }))
}

impl Put<'_> {
    /// `device`: its place in the list. What is for all of OpenRGB has none.
    pub fn packet(&self, device: u32) -> Vec<u8> {
        let text = |text: &str| [text.as_bytes(), &[0]].concat();
        match self {
            Put::Name(name) => packet(50, 0, &text(name)),
            Put::LoadProfile(name) => packet(152, 0, &text(name)),
            Put::Lights(colors) => {
                let mut own = Vec::new();
                write_colors(&mut own, colors);
                packet(1050, device, &sized(&own))
            }
            Put::Mode(at, mode) => {
                let mut own = (*at as i32).to_le_bytes().to_vec();
                mode.write(&mut own);
                packet(1101, device, &sized(&own))
            }
        }
    }
}

/// With its whole size in front, which counts itself.
pub fn sized(own: &[u8]) -> Vec<u8> {
    let size = own.len() as u32 + 4;
    [&size.to_le_bytes(), own].concat()
}

fn write_colors(to: &mut Vec<u8>, colors: &[u32]) {
    to.extend((colors.len() as u16).to_le_bytes());
    to.extend(colors.iter().flat_map(|color| color.to_le_bytes()));
}

fn write_text(to: &mut Vec<u8>, bytes: &[u8]) {
    to.extend((bytes.len() as u16).to_le_bytes());
    to.extend(bytes);
}

/// The bits of a mode that matter here.
const HAS_BRIGHTNESS: u32 = 1 << 4;
const HAS_COLOR_EACH: u32 = 1 << 5;
const HAS_OWN_COLORS: u32 = 1 << 6;
const SAVES_ITSELF: u32 = 1 << 9;

/// What a mode takes its colors from.
pub const EACH: u32 = 1;
pub const OWN: u32 = 2;

/// One way a device can be lit. All of it is kept as it came, because all of it has to be sent back.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Mode {
    /// With the 0 at its end.
    pub name: Vec<u8>,
    pub value: u32,
    pub flags: u32,
    pub speed_min: u32,
    pub speed_max: u32,
    pub brightness_min: u32,
    pub brightness_max: u32,
    pub colors_min: u32,
    pub colors_max: u32,
    pub speed: u32,
    pub brightness: u32,
    pub direction: u32,
    pub color_mode: u32,
    pub colors: Vec<u32>,
}

impl Mode {
    pub fn can_dim(&self) -> bool {
        self.flags & HAS_BRIGHTNESS != 0 && self.brightness_min != self.brightness_max
    }
    /// It has a color for each light.
    pub fn has_each(&self) -> bool {
        self.flags & HAS_COLOR_EACH != 0
    }
    /// It has one color or some for the whole device.
    pub fn has_own(&self) -> bool {
        self.flags & HAS_OWN_COLORS != 0
    }
    /// The device writes each change to its own memory, which lasts only so many times.
    pub fn saves_itself(&self) -> bool {
        self.flags & SAVES_ITSELF != 0
    }

    fn numbers(&self) -> [u32; 12] {
        [
            self.value,
            self.flags,
            self.speed_min,
            self.speed_max,
            self.brightness_min,
            self.brightness_max,
            self.colors_min,
            self.colors_max,
            self.speed,
            self.brightness,
            self.direction,
            self.color_mode,
        ]
    }

    pub fn write(&self, to: &mut Vec<u8>) {
        write_text(to, &self.name);
        to.extend(
            self.numbers()
                .iter()
                .flat_map(|number| number.to_le_bytes()),
        );
        write_colors(to, &self.colors);
    }

    /// These bytes as one, and nothing after it.
    #[cfg(test)]
    pub fn read_all(bytes: &[u8]) -> Option<Self> {
        let mut from = Reader(bytes);
        Self::read(&mut from).filter(|_| from.0.is_empty())
    }

    fn read(from: &mut Reader<'_>) -> Option<Self> {
        let name = from.bytes()?.to_vec();
        let mut next = || from.u32();
        Some(Self {
            name,
            value: next()?,
            flags: next()?,
            speed_min: next()?,
            speed_max: next()?,
            brightness_min: next()?,
            brightness_max: next()?,
            colors_min: next()?,
            colors_max: next()?,
            speed: next()?,
            brightness: next()?,
            direction: next()?,
            color_mode: next()?,
            colors: from.colors()?,
        })
    }
}

/// A device as OpenRGB has it, which isn't always how it shines.
#[derive(Debug, Clone, PartialEq)]
pub struct Device {
    pub kind: u32,
    pub name: String,
    pub vendor: String,
    pub serial: String,
    pub location: String,
    /// Which of its modes is on. None: nobody can say.
    pub active: Option<usize>,
    pub modes: Vec<Mode>,
    /// The color of each light, 0x00BBGGRR.
    pub colors: Vec<u32>,
    /// The user has hidden it in OpenRGB.
    pub is_hidden: bool,
}

impl Device {
    /// From the answer to [`Ask::Device`]. None: it is cut off, or something else.
    pub fn read(body: &[u8], version: u32) -> Option<Self> {
        let mut from = Reader(body);
        from.u32()?;
        let kind = from.u32()?;
        let (name, vendor) = (from.text()?, from.text()?);
        // What it is and which version its own program has.
        from.text()?;
        from.text()?;
        let (serial, location) = (from.text()?, from.text()?);
        let count = from.u16()?;
        let active = usize::try_from(from.u32()? as i32).ok();
        let modes = (0..count).map(|_| Mode::read(&mut from));
        let modes = modes.collect::<Option<Vec<_>>>()?;
        for _ in 0..from.u16()? {
            pass_zone(&mut from, version)?;
        }
        for _ in 0..from.u16()? {
            from.bytes()?;
            from.u32()?;
        }
        let colors = from.colors()?;
        let mut flags = 0;
        if version >= 5 {
            for _ in 0..from.u16()? {
                from.bytes()?;
            }
            flags = from.u32()?;
        }
        Some(Self {
            kind,
            name,
            vendor,
            serial,
            location,
            active: active.filter(|at| *at < modes.len()),
            modes,
            colors,
            is_hidden: flags & (1 << 3) != 0,
        })
    }
}

/// Nothing of it is needed, but what comes after it is.
fn pass_zone(from: &mut Reader<'_>, version: u32) -> Option<()> {
    from.bytes()?;
    from.take(4 * 4)?;
    let map = from.u16()?;
    from.take(map as usize)?;
    if version >= 4 {
        for _ in 0..from.u16()? {
            from.bytes()?;
            from.take(3 * 4)?;
        }
    }
    if version >= 5 {
        from.u32()?;
    }
    Some(())
}

/// The names in the answer to [`Ask::Profiles`].
pub fn profiles(body: &[u8]) -> Option<Vec<String>> {
    let mut from = Reader(body);
    from.u32()?;
    let count = from.u16()?;
    let all = (0..count).map(|_| from.whole_text());
    let mut all = all.collect::<Option<Vec<_>>>()?;
    // One is loaded by its whole name.
    all.retain(|name| name.chars().count() <= LONGEST);
    all.truncate(MOST_PROFILES);
    Some(all)
}

pub fn number(body: &[u8]) -> Option<u32> {
    Reader(body).u32()
}

/// What is left of some bytes. Each part is None when there isn't as much.
struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, count: usize) -> Option<&'a [u8]> {
        let (part, rest) = self.0.split_at_checked(count)?;
        self.0 = rest;
        Some(part)
    }
    fn u16(&mut self) -> Option<u16> {
        Some(u16::from_le_bytes(self.take(2)?.try_into().ok()?))
    }
    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }
    fn bytes(&mut self) -> Option<&'a [u8]> {
        let count = self.u16()?;
        self.take(count as usize)
    }
    fn text(&mut self) -> Option<String> {
        let whole = self.whole_text()?;
        Some(whole.chars().take(LONGEST).collect())
    }
    fn whole_text(&mut self) -> Option<String> {
        let bytes = self.bytes()?;
        let end = bytes.iter().position(|byte| *byte == 0);
        let own = &bytes[..end.unwrap_or(bytes.len())];
        Some(String::from_utf8_lossy(own).trim().to_string())
    }
    fn colors(&mut self) -> Option<Vec<u32>> {
        let count = self.u16()?;
        (0..count).map(|_| self.u32()).collect()
    }
}
