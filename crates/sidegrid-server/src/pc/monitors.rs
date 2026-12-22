//! The monitors that are on now, by the names their makers gave them.
use std::mem::size_of;
use std::ptr::null_mut;
use windows_sys::Win32::Devices::Display::{
    DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME, DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME,
    DISPLAYCONFIG_PATH_INFO, DISPLAYCONFIG_SOURCE_DEVICE_NAME, DISPLAYCONFIG_TARGET_DEVICE_NAME,
    DisplayConfigGetDeviceInfo, GetDisplayConfigBufferSizes, QDC_ONLY_ACTIVE_PATHS,
    QueryDisplayConfig,
};
use windows_sys::Win32::Graphics::Gdi::{DEVMODEW, ENUM_CURRENT_SETTINGS, EnumDisplaySettingsW};

pub struct Monitor {
    /// Empty when Windows knows none, as for the one in a laptop.
    pub title: String,
    /// In px, as it stands: one that is turned is higher than it is wide.
    pub width: u32,
    pub height: u32,
}

/// Empty when Windows doesn't say, as without a desktop.
pub fn all() -> Vec<Monitor> {
    paths().iter().filter_map(one).collect()
}

fn paths() -> Vec<DISPLAYCONFIG_PATH_INFO> {
    let (mut paths, mut modes) = (0, 0);
    // SAFETY: the lists are as long as the counts that Windows gave, and live through the call. All zeros are such an entry.
    unsafe {
        if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut paths, &mut modes) != 0 {
            return Vec::new();
        }
        let mut all = vec![std::mem::zeroed(); paths as usize];
        let mut more = vec![std::mem::zeroed(); modes as usize];
        let (to, with) = (all.as_mut_ptr(), more.as_mut_ptr());
        let flags = QDC_ONLY_ACTIVE_PATHS;
        if QueryDisplayConfig(flags, &mut paths, to, &mut modes, with, null_mut()) != 0 {
            return Vec::new();
        }
        all.truncate(paths as usize);
        all
    }
}

fn one(path: &DISPLAYCONFIG_PATH_INFO) -> Option<Monitor> {
    // SAFETY: each struct says its own size and what it is for, and outlives its call. The name Windows gives ends with a zero.
    unsafe {
        let mut source: DISPLAYCONFIG_SOURCE_DEVICE_NAME = std::mem::zeroed();
        source.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME;
        source.header.size = size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32;
        source.header.adapterId = path.sourceInfo.adapterId;
        source.header.id = path.sourceInfo.id;
        if DisplayConfigGetDeviceInfo(&mut source.header) != 0 {
            return None;
        }
        let mut mode: DEVMODEW = std::mem::zeroed();
        mode.dmSize = size_of::<DEVMODEW>() as u16;
        let name = source.viewGdiDeviceName.as_ptr();
        if EnumDisplaySettingsW(name, ENUM_CURRENT_SETTINGS, &mut mode) == 0 {
            return None;
        }
        let mut target: DISPLAYCONFIG_TARGET_DEVICE_NAME = std::mem::zeroed();
        target.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME;
        target.header.size = size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32;
        target.header.adapterId = path.targetInfo.adapterId;
        target.header.id = path.targetInfo.id;
        // Without a name it is still a monitor.
        let is_named = DisplayConfigGetDeviceInfo(&mut target.header) == 0;
        let name = target.monitorFriendlyDeviceName;
        let end = name.iter().position(|c| *c == 0).filter(|_| is_named);
        let title = String::from_utf16_lossy(&name[..end.unwrap_or(0)]);
        Some(Monitor {
            title,
            width: mode.dmPelsWidth,
            height: mode.dmPelsHeight,
        })
    }
}
