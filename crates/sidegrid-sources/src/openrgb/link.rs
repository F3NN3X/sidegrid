//! One line to OpenRGB's SDK server on this PC.
use super::wire::{
    Ask, CHANGED, Device, LARGEST, NEWEST, OLDEST, Packet, Put, first, number, profiles,
};
use std::net::Ipv4Addr;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::time::timeout;

const LIMIT: Duration = Duration::from_secs(4);
/// The first version says nothing when it is asked which it is.
const SAYS_VERSION: Duration = Duration::from_secs(2);
/// More than anybody has.
const MOST_DEVICES: u32 = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fail {
    /// Nobody listens there.
    NotRunning,
    /// The line was cut, or nothing came.
    Lost,
    /// Something answers that isn't OpenRGB, or that nobody here understands.
    Strange,
    TooOld,
}

impl Fail {
    pub fn say(self) -> &'static str {
        match self {
            Fail::NotRunning => {
                "OpenRGB isn't running, or its SDK server is off. Turn it on in OpenRGB, under SDK Server."
            }
            Fail::Lost => "OpenRGB stopped answering.",
            Fail::Strange => {
                "Another program answers on this port. Check the port in OpenRGB, under SDK Server."
            }
            Fail::TooOld => "This OpenRGB is too old. Install OpenRGB 0.7 or newer.",
        }
    }
}

#[cfg(test)]
thread_local! {
    /// The line is cut once, right before a packet with this number is sent. Windows takes what is sent to one that has just gone, so a
    /// server can't show this.
    pub static CUT: std::cell::Cell<Option<u32>> = const { std::cell::Cell::new(None) };
}

pub struct Link {
    stream: TcpStream,
    /// What has come and isn't a whole packet yet.
    came: Vec<u8>,
    version: u32,
    /// So much can still come before it is too much for what is being read.
    room: usize,
    /// The list of devices is another one since this was last set back, so a device's place in it may be another device's.
    pub is_changed: bool,
}

impl Link {
    pub async fn open(port: u16) -> Result<Self, Fail> {
        let opened = timeout(LIMIT, TcpStream::connect((Ipv4Addr::LOCALHOST, port))).await;
        let stream = opened.map_err(|_| Fail::NotRunning)?;
        let stream = stream.map_err(|_| Fail::NotRunning)?;
        let _ = stream.set_nodelay(true);
        let mut link = Self {
            stream,
            came: Vec::new(),
            version: NEWEST,
            room: LARGEST,
            is_changed: false,
        };
        let ours = NEWEST.to_le_bytes();
        let asked = link.ask(Ask::Version, 0, &ours);
        let theirs = match timeout(SAYS_VERSION, asked).await {
            Ok(said) => number(&said?).ok_or(Fail::Strange)?,
            Err(_) => 0,
        };
        link.version = theirs.min(NEWEST);
        if link.version < OLDEST {
            return Err(Fail::TooOld);
        }
        link.put(0, &Put::Name("Sidegrid")).await?;
        Ok(link)
    }

    /// The next packet that nobody asked for. What has come of it stays here when nobody waits any longer.
    pub async fn hear(&mut self) -> Result<Packet, Fail> {
        self.room = LARGEST;
        self.next().await
    }

    async fn next(&mut self) -> Result<Packet, Fail> {
        loop {
            if let Some(packet) = first(&mut self.came, self.room).map_err(|_| Fail::Strange)? {
                self.is_changed |= packet.id == CHANGED;
                self.room -= packet.body.len();
                return Ok(packet);
            }
            let read = self.stream.read_buf(&mut self.came).await;
            if read.map_err(|_| Fail::Lost)? == 0 {
                return Err(Fail::Lost);
            }
        }
    }

    async fn send(&mut self, bytes: &[u8]) -> Result<(), Fail> {
        let sent = timeout(LIMIT, self.stream.write_all(bytes)).await;
        sent.map_err(|_| Fail::Lost)?.map_err(|_| Fail::Lost)
    }

    async fn ask(&mut self, what: Ask, device: u32, with: &[u8]) -> Result<Vec<u8>, Fail> {
        self.send(&super::wire::packet(what as u32, device, with))
            .await?;
        let answer = async {
            loop {
                let packet = self.next().await?;
                if packet.id == what as u32 && (what != Ask::Device || packet.device == device) {
                    return Ok(packet.body);
                }
            }
        };
        timeout(LIMIT, answer).await.map_err(|_| Fail::Lost)?
    }

    pub async fn put(&mut self, device: usize, what: &Put<'_>) -> Result<(), Fail> {
        let bytes = what.packet(device as u32);
        #[cfg(test)]
        if CUT.get().is_some_and(|id| number(&bytes[8..]) == Some(id)) {
            CUT.set(None);
            return Err(Fail::Lost);
        }
        self.send(&bytes).await
    }

    /// The device with this place in the list, by itself.
    pub async fn device(&mut self, at: usize) -> Result<Device, Fail> {
        self.room = LARGEST;
        self.read(at).await
    }

    async fn read(&mut self, at: usize) -> Result<Device, Fail> {
        let version = self.version;
        let body = self
            .ask(Ask::Device, at as u32, &version.to_le_bytes())
            .await?;
        Device::read(&body, version).ok_or(Fail::Strange)
    }

    /// Hears all that was said before this. That the list is another one can come right behind the device that was asked for.
    pub async fn settle(&mut self) -> Result<(), Fail> {
        self.ask(Ask::Count, 0, &[]).await.map(|_| ())
    }

    /// All devices in their order, and the names of the profiles.
    pub async fn all(&mut self) -> Result<(Vec<Device>, Vec<String>), Fail> {
        // While OpenRGB looks for devices, the list is another one again and again.
        for _ in 0..20 {
            self.is_changed = false;
            self.room = LARGEST;
            let count = self.ask(Ask::Count, 0, &[]).await?;
            let count = number(&count).filter(|count| *count <= MOST_DEVICES);
            let mut devices = Vec::new();
            for at in 0..count.ok_or(Fail::Strange)? as usize {
                // One that is gone by now is never answered for.
                match self.read(at).await {
                    Ok(device) => devices.push(device),
                    Err(Fail::Lost) if self.is_changed => break,
                    Err(why) => return Err(why),
                }
                if self.is_changed {
                    break;
                }
            }
            if !self.is_changed {
                let body = self.ask(Ask::Profiles, 0, &[]).await?;
                let names = profiles(&body).ok_or(Fail::Strange)?;
                if !self.is_changed {
                    return Ok((devices, names));
                }
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
        Err(Fail::Lost)
    }
}
