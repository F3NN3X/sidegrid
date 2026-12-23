//! The real ones. A device is opened only when it is at the port that was asked for and Windows or its driver says it can be a touchscreen,
//! and nothing is written to it before its own descriptor says so too.
use crate::{Found, NotOpen, Report, Reports, Touchscreens, descriptor, parts};
use nusb::MaybeFuture;
use nusb::descriptors::TransferType;
use nusb::transfer::{ControlIn, ControlType, Direction, Recipient};
use std::fmt::Display;
use std::fs::File;
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};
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
            is_part: false,
        }
    }
}

/// Marks those of which only a part has WinUSB, and adds those that the library therefore doesn't know of any more.
fn with_parts(all: &mut Vec<Found>) -> Result<(), nusb::Error> {
    for device in nusb::list_devices().wait()? {
        let is_several = |driver: &str| driver.eq_ignore_ascii_case("usbccgp");
        if !device.driver().is_some_and(is_several) {
            continue;
        }
        let hid = device.interfaces().filter(|one| one.class() == 3);
        let hid: Vec<_> = hid.map(|one| one.interface_number()).collect();
        if hid.is_empty() || !parts::has_changed(&parts::of(device.instance_id()), &hid) {
            continue;
        }
        let port = usb::location(&device);
        if let Some(one) = all.iter_mut().find(|one| one.port == port) {
            one.is_part = true;
            continue;
        }
        let title = device.product_string().map(str::to_string);
        all.push(Found {
            port,
            title: title.filter(|title| !title.trim().is_empty()),
            usb: format!("{:04X}:{:04X}", device.vendor_id(), device.product_id()),
            driver: device.driver().map(str::to_string),
            is_ready: false,
            is_part: true,
        });
    }
    Ok(())
}

fn cannot(why: impl Display) -> NotOpen {
    NotOpen::Wrong(format!(
        "The touchscreen can't be opened. Another program may be reading it. ({why})"
    ))
}

/// What a device said of itself, for the library to read. It takes that from the device again otherwise, which can say something else then.
struct Said(PathBuf);

impl Said {
    fn new(bytes: &[u8]) -> std::io::Result<Self> {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let (own, count) = (std::process::id(), COUNT.fetch_add(1, Ordering::Relaxed));
        let said = std::env::temp_dir().join(format!("sidegrid-touchscreen-{own}-{count}"));
        let mut file = File::create(&said)?;
        let said = Self(said);
        file.write_all(bytes)?;
        Ok(said)
    }
}

impl Drop for Said {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// Its report descriptor, and the interface that is of. It is looked through before the library makes all of it that is asked for there.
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
        let mut all = all.into_iter().map(Found::from).collect();
        with_parts(&mut all).map_err(|e| e.to_string())?;
        Ok(all)
    }

    fn open(&self, port: &str) -> Result<Box<dyn Reports>, NotOpen> {
        let all = self.all().map_err(NotOpen::Wrong)?;
        let (own, others): (Vec<_>, Vec<_>) = all.into_iter().partition(|one| one.port == port);
        let own = own.first().ok_or(NotOpen::Missing)?;
        if own.is_part {
            let say = "Only a part of this touchscreen has the driver WinUSB, and Sidegrid can only read one that has it as a whole.";
            return Err(NotOpen::Wrong(say.into()));
        }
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
        let file = Said::new(&said).map_err(cannot)?;
        let config = DeviceConfig {
            port: Some(port.into()),
            iface: Some(iface),
            descriptor_file: Some(file.0.clone()),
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
        if panel.rd_raw != said {
            return Err(NotOpen::Wrong(crate::read::NONE.into()));
        }
        if Layout::from_descriptor(&panel.rd).reports.is_empty() {
            return Err(NotOpen::Wrong(crate::read::NONE.into()));
        }
        // One that can't be told so may send its fingers all the same.
        let _ = panel.set_device_mode(FINGERS);
        let reader = panel.reader().map_err(|e| NotOpen::Wrong(e.to_string()))?;
        Ok(Box::new(Open {
            reader,
            panel,
            began: Instant::now(),
        }))
    }
}

/// The reader goes first, and then the device.
struct Open {
    reader: usb::Reader,
    panel: Panel,
    began: Instant,
}

impl Reports for Open {
    fn descriptor(&self) -> &[u8] {
        &self.panel.rd_raw
    }

    fn began(&self) -> Instant {
        self.began
    }

    fn next(&mut self, wait: Duration) -> Result<Option<Report>, NotOpen> {
        let bytes = self.reader.next(wait).map_err(|e| match e {
            Error::Disconnected => NotOpen::Missing,
            e => NotOpen::Wrong(e.to_string()),
        })?;
        Ok(bytes.map(|bytes| Report {
            at: Instant::now(),
            bytes,
        }))
    }
}
