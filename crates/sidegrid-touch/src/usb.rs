//! The real ones. A device is opened only when it is at the port that was asked for and Windows or its driver says it can be a touchscreen,
//! and nothing is written to it before its own descriptor says so too.
use crate::{Found, NotOpen, Reports, Touchscreens, descriptor};
use nusb::MaybeFuture;
use nusb::descriptors::TransferType;
use nusb::transfer::{ControlIn, ControlType, Direction, Recipient};
use std::fmt::Display;
use std::time::Duration;
use touch_core::discover::{self, Touchscreen};
use touch_core::touch::Layout;
use touch_core::usb::{self, Panel};
use touch_core::{DeviceConfig, Error};

/// HID's own number for a touchscreen that says each finger by itself.
const FINGERS: i64 = 2;
/// How long it has to say what it is.
const ANSWERS: Duration = Duration::from_secs(1);

pub(crate) struct Usb;

impl From<Touchscreen> for Found {
    fn from(one: Touchscreen) -> Self {
        Self {
            port: one.port,
            title: one.product.filter(|title| !title.trim().is_empty()),
            usb: format!("{:04X}:{:04X}", one.vid, one.pid),
            driver: one.driver,
            is_ready: one.ready,
        }
    }
}

fn cannot(why: impl Display) -> NotOpen {
    NotOpen::Wrong(format!(
        "The touchscreen can't be opened. Another program may be reading it. ({why})"
    ))
}

/// Its report descriptor, and the interface that is of: the one that the library takes, which reads it once more. By then it has made all
/// of it that is asked for there, so it is looked through before.
fn described(port: &str) -> Result<(u8, Vec<u8>), NotOpen> {
    let mut all = nusb::list_devices().wait().map_err(cannot)?;
    let one = all.find(|one| usb::location(one) == port);
    let device = one.ok_or(NotOpen::Missing)?.open();
    let device = device.wait().map_err(cannot)?;
    let about = device.active_configuration().map_err(cannot)?;
    let own = about.interfaces().map(|one| one.first_alt_setting());
    let own = own.filter(|one| one.class() == 3).find(|one| {
        one.endpoints().any(|end| {
            end.direction() == Direction::In && end.transfer_type() == TransferType::Interrupt
        })
    });
    let own = own.ok_or_else(|| NotOpen::Wrong(crate::read::NONE.into()))?;
    let number = own.interface_number();
    // How long it is stands in what says that this is HID. Without that it is asked for as much as the library asks for.
    let long = own.descriptors().find(|one| one.descriptor_type() == 0x21);
    let long = long.and_then(|one| match *one.as_bytes() {
        [_, _, _, _, _, _, 0x22, low, high, ..] => Some(u16::from_le_bytes([low, high])),
        _ => None,
    });
    let interface = device.claim_interface(number).wait().map_err(cannot)?;
    let ask = ControlIn {
        control_type: ControlType::Standard,
        recipient: Recipient::Interface,
        // Its descriptor, of the kind that is about reports.
        request: 0x06,
        value: 0x2200,
        index: number.into(),
        length: long.unwrap_or(1024).max(64),
    };
    let said = interface.control_in(ask, ANSWERS).wait();
    Ok((number, said.map_err(cannot)?))
}

impl Touchscreens for Usb {
    fn all(&self) -> Result<Vec<Found>, String> {
        let all = discover::touchscreens().map_err(|e| e.to_string())?;
        Ok(all.into_iter().map(Found::from).collect())
    }

    fn open(&self, port: &str) -> Result<Box<dyn Reports>, NotOpen> {
        let all = self.all().map_err(NotOpen::Wrong)?;
        let (own, others): (Vec<_>, Vec<_>) = all.into_iter().partition(|one| one.port == port);
        let own = own.first().ok_or(NotOpen::Missing)?;
        if !own.is_ready {
            let say = "Windows reads this touchscreen itself, so Sidegrid can't.";
            return Err(NotOpen::Wrong(say.into()));
        }
        let (iface, said) = described(port)?;
        if !descriptor::is_small(&said) {
            return Err(NotOpen::Wrong(crate::read::NONE.into()));
        }
        // No vendor and no product: with both, the library would open a device that says nothing of touch. And it would take another
        // touchscreen when this one is gone since, unless it is told that all others are taken.
        let config = DeviceConfig {
            port: Some(port.into()),
            iface: Some(iface),
            ..DeviceConfig::default()
        };
        let taken: Vec<_> = others.into_iter().map(|one| one.port).collect();
        let panel = usb::open(&config, &taken).map_err(|e| match e {
            Error::NotFound(_) | Error::Disconnected => NotOpen::Missing,
            e => cannot(e),
        })?;
        if panel.port != port {
            return Err(NotOpen::Missing);
        }
        if Layout::from_descriptor(&panel.rd).reports.is_empty() {
            return Err(NotOpen::Wrong(crate::read::NONE.into()));
        }
        // One that can't be told so may send its fingers all the same.
        let _ = panel.set_device_mode(FINGERS);
        let reader = panel.reader().map_err(|e| NotOpen::Wrong(e.to_string()))?;
        Ok(Box::new(Open { reader, panel }))
    }
}

/// The reader goes first, and then the device.
struct Open {
    reader: usb::Reader,
    panel: Panel,
}

impl Reports for Open {
    fn descriptor(&self) -> &[u8] {
        &self.panel.rd_raw
    }

    fn next(&mut self, wait: Duration) -> Result<Option<Vec<u8>>, NotOpen> {
        self.reader.next(wait).map_err(|e| match e {
            Error::Disconnected => NotOpen::Missing,
            e => NotOpen::Wrong(e.to_string()),
        })
    }
}
