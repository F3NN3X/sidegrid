//! The parts of a device that has several, as Windows has them: each has a driver of its own. The library looks only at the driver of the
//! whole device, so one whose driver Zadig changed for a single part is nothing to it. This only reads Windows' list, and opens nothing.
#![allow(unsafe_code)]
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
    CM_DRP_SERVICE, CM_Get_Child, CM_Get_DevNode_Registry_PropertyW, CM_Get_Device_IDW,
    CM_Get_Sibling, CM_LOCATE_DEVNODE_NORMAL, CM_Locate_DevNodeW, CR_SUCCESS,
};

/// Whether one of these parts, by its name and its driver, has WinUSB and says that it is for input (`hid` has the numbers of those). Nothing
/// but a changed driver makes one so: many a device has another part that comes with WinUSB.
pub(crate) fn has_changed(parts: &[(String, String)], hid: &[u8]) -> bool {
    parts.iter().any(|(id, driver)| {
        let number = id.to_ascii_uppercase();
        let number = number
            .split_once("&MI_")
            .and_then(|(_, rest)| rest.get(..2));
        let number = number.and_then(|number| u8::from_str_radix(number, 16).ok());
        driver.eq_ignore_ascii_case("winusb") && number.is_some_and(|one| hid.contains(&one))
    })
}

/// Windows' name and driver of each part of the device with this name.
pub(crate) fn of(device: &OsStr) -> Vec<(String, String)> {
    let name: Vec<u16> = device.encode_wide().chain([0]).collect();
    let mut parts = Vec::new();
    let mut node = 0;
    // SAFETY: the name ends with a zero, and both outlive the call.
    let found = unsafe { CM_Locate_DevNodeW(&mut node, name.as_ptr(), CM_LOCATE_DEVNODE_NORMAL) };
    let mut next = 0;
    // SAFETY: Windows writes one number.
    if found != CR_SUCCESS || unsafe { CM_Get_Child(&mut next, node, 0) } != CR_SUCCESS {
        return parts;
    }
    loop {
        parts.push((name_of(next), driver_of(next)));
        let part = next;
        // SAFETY: as above.
        if unsafe { CM_Get_Sibling(&mut next, part, 0) } != CR_SUCCESS {
            return parts;
        }
    }
}

fn text(room: &[u16]) -> String {
    let long = room.iter().position(|unit| *unit == 0);
    String::from_utf16_lossy(&room[..long.unwrap_or(room.len())])
}

fn name_of(node: u32) -> String {
    let mut room = [0_u16; 512];
    // SAFETY: Windows writes no more than there is room for.
    let got = unsafe { CM_Get_Device_IDW(node, room.as_mut_ptr(), room.len() as u32, 0) };
    if got == CR_SUCCESS {
        text(&room)
    } else {
        String::new()
    }
}

/// Empty when it has none.
fn driver_of(node: u32) -> String {
    let mut room = [0_u16; 256];
    let mut long = size_of_val(&room) as u32;
    let (into, kind) = (room.as_mut_ptr().cast(), std::ptr::null_mut());
    // SAFETY: how much room there is, in bytes, is said, and Windows writes no more than that.
    let got = unsafe {
        CM_Get_DevNode_Registry_PropertyW(node, CM_DRP_SERVICE, kind, into, &mut long, 0)
    };
    if got == CR_SUCCESS {
        text(&room)
    } else {
        String::new()
    }
}
