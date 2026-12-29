//! OpenRGB's SDK server as its published description has it, for the tests. It shows that both sides here read that in the same way, and
//! not that OpenRGB does.
use super::wire::{self, CHANGED, Device, HEADER, LARGEST, Mode, Packet, first, packet, sized};
use std::sync::{Arc, Mutex, MutexGuard};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

#[derive(Default)]
pub struct Room {
    pub version: u32,
    pub devices: Vec<Device>,
    /// What loading it makes of the devices.
    pub profile: Vec<Device>,
    /// What was sent to change something: the number of the packet and the place it was for.
    pub puts: Vec<(u32, u32)>,
    /// Every number that ever came.
    pub ids: Vec<u32>,
    /// Another list, from the moment a device was read so many times. The server says so right after its answer.
    pub turns: Option<(usize, Vec<Device>)>,
    /// The line is cut once, in the place of an answer to a packet with this number.
    pub cut: Option<u32>,
    /// It sends this in the place of a device.
    pub broken: Option<Vec<u8>>,
}

#[derive(Clone)]
pub struct StandIn {
    pub port: u16,
    room: Arc<Mutex<Room>>,
}

fn text(to: &mut Vec<u8>, own: &str) {
    to.extend((own.len() as u16 + 1).to_le_bytes());
    to.extend(own.as_bytes());
    to.push(0);
}

pub fn mode(name: &str, flags: u32, color_mode: u32, colors: &[u32]) -> Mode {
    Mode {
        name: [name.as_bytes(), &[0]].concat(),
        value: 7,
        flags,
        speed_min: 1,
        speed_max: 9,
        brightness_min: 0,
        brightness_max: if flags & (1 << 4) != 0 { 200 } else { 0 },
        colors_min: colors.len() as u32,
        colors_max: colors.len() as u32,
        speed: 5,
        brightness: 200,
        direction: 0,
        color_mode,
        colors: colors.to_vec(),
    }
}

pub fn device(name: &str, lights: usize, modes: Vec<Mode>) -> Device {
    Device {
        kind: 5,
        name: name.into(),
        vendor: "Example".into(),
        serial: format!("{name}-1"),
        location: "HID: place-7".into(),
        active: Some(0),
        modes,
        colors: vec![0x0000_00ff; lights],
        is_hidden: false,
    }
}

fn written(device: &Device, version: u32) -> Vec<u8> {
    let mut to = device.kind.to_le_bytes().to_vec();
    for own in [
        &device.name,
        &device.vendor,
        "A thing",
        "1.0",
        &device.serial,
        &device.location,
    ] {
        text(&mut to, own);
    }
    to.extend((device.modes.len() as u16).to_le_bytes());
    to.extend(device.active.map_or(-1, |at| at as i32).to_le_bytes());
    device.modes.iter().for_each(|mode| mode.write(&mut to));
    // One zone, with a map of its two lights.
    to.extend(1_u16.to_le_bytes());
    text(&mut to, "Zone");
    for number in [1_u32, 2, 2, 2] {
        to.extend(number.to_le_bytes());
    }
    to.extend(16_u16.to_le_bytes());
    for number in [1_u32, 2, 0, 1] {
        to.extend(number.to_le_bytes());
    }
    if version >= 4 {
        to.extend(1_u16.to_le_bytes());
        text(&mut to, "Part");
        to.extend([0; 12]);
    }
    if version >= 5 {
        to.extend(0_u32.to_le_bytes());
    }
    to.extend((device.colors.len() as u16).to_le_bytes());
    for _ in &device.colors {
        text(&mut to, "Light");
        to.extend(0_u32.to_le_bytes());
    }
    to.extend((device.colors.len() as u16).to_le_bytes());
    to.extend(device.colors.iter().flat_map(|color| color.to_le_bytes()));
    if version >= 5 {
        to.extend(1_u16.to_le_bytes());
        text(&mut to, "Other name");
        to.extend((u32::from(device.is_hidden) << 3).to_le_bytes());
    }
    sized(&to)
}

impl Room {
    fn answer(&mut self, asked: &Packet) -> Vec<u8> {
        self.ids.push(asked.id);
        let at = asked.device as usize;
        let (id, body) = (asked.id, &asked.body);
        match id {
            0 => packet(id, 0, &(self.devices.len() as u32).to_le_bytes()),
            1 => {
                let Some(device) = self.devices.get(at) else {
                    return Vec::new();
                };
                assert_eq!(wire::number(body), Some(self.version.min(wire::NEWEST)));
                let own = written(device, self.version.min(wire::NEWEST));
                let own = self.broken.clone().unwrap_or(own);
                let mut said = packet(id, asked.device, &own);
                if let Some((left, _)) = &mut self.turns {
                    *left -= 1;
                    if *left == 0 {
                        self.devices = self.turns.take().expect("it is there").1;
                        said.extend(packet(CHANGED, 0, &[]));
                    }
                }
                said
            }
            40 => packet(id, 0, &self.version.to_le_bytes()),
            150 => {
                let mut own = 1_u16.to_le_bytes().to_vec();
                text(&mut own, "Evening");
                packet(id, 0, &sized(&own))
            }
            50 => Vec::new(),
            152 => {
                assert_eq!(body, b"Evening\0");
                self.puts.push((id, asked.device));
                self.devices.clone_from(&self.profile);
                Vec::new()
            }
            1050 | 1101 => {
                self.puts.push((id, asked.device));
                assert_eq!(wire::number(body), Some(body.len() as u32), "its own size");
                let device = &mut self.devices[at];
                if id == 1050 {
                    let colors = body[6..].chunks(4);
                    let colors: Vec<_> = colors.filter_map(wire::number).collect();
                    assert_eq!(colors.len(), device.colors.len());
                    device.colors = colors;
                } else {
                    let to = wire::number(&body[4..]).expect("a mode") as usize;
                    device.modes[to] = Mode::read_all(&body[8..]).expect("a whole mode");
                    device.active = Some(to);
                }
                Vec::new()
            }
            _ => panic!("{id} is never sent"),
        }
    }
}

impl StandIn {
    pub async fn open(room: Room) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let all = Self {
            port,
            room: Arc::new(Mutex::new(room)),
        };
        let own = all.clone();
        tokio::spawn(async move {
            while let Ok((mut stream, _)) = listener.accept().await {
                let own = own.clone();
                tokio::spawn(async move {
                    let mut came = Vec::with_capacity(HEADER);
                    loop {
                        while let Some(asked) = first(&mut came, LARGEST).expect("a packet") {
                            let said = own.room().answer(&asked);
                            if own.room().cut.take_if(|id| *id == asked.id).is_some() {
                                return;
                            }
                            // In two parts, as a line can cut it.
                            for part in said.chunks(said.len().div_ceil(2).max(1)) {
                                stream.write_all(part).await.unwrap();
                                tokio::task::yield_now().await;
                            }
                        }
                        if stream.read_buf(&mut came).await.unwrap_or(0) == 0 {
                            return;
                        }
                    }
                });
            }
        });
        all
    }

    pub fn room(&self) -> MutexGuard<'_, Room> {
        self.room.lock().unwrap()
    }
}
