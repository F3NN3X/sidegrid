//! The monitors that are on now, by the names their makers gave them.
use std::mem::size_of;
use std::ptr::null_mut;
use windows_sys::Win32::Devices::Display::{
    DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME, DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME,
    DISPLAYCONFIG_MODE_INFO, DISPLAYCONFIG_PATH_INFO, DISPLAYCONFIG_SOURCE_DEVICE_NAME,
    DISPLAYCONFIG_TARGET_DEVICE_NAME, DisplayConfigGetDeviceInfo, GetDisplayConfigBufferSizes,
    QDC_ONLY_ACTIVE_PATHS, QUERY_DISPLAY_CONFIG_FLAGS, QueryDisplayConfig,
};
use windows_sys::Win32::Foundation::LUID;
use windows_sys::Win32::Graphics::Gdi::{DEVMODEW, ENUM_CURRENT_SETTINGS, EnumDisplaySettingsW};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_REMOTESESSION};

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "trial", derive(serde::Deserialize))]
pub struct Monitor {
    /// Empty when Windows knows none, as for the one in a laptop.
    pub title: String,
    /// Windows' own path of it, which tells two of the same make apart. It has the socket in it. Empty when Windows doesn't say.
    pub path: String,
    /// Where it begins, in px. The main one is at 0, 0, and another one can be left of it or above it.
    pub x: i32,
    pub y: i32,
    /// In px, as it stands: one that is turned is higher than it is wide.
    pub width: u32,
    pub height: u32,
}

impl Monitor {
    pub fn is_main(&self) -> bool {
        (self.x, self.y) == (0, 0)
    }

    /// Whether another one of these shows the same picture, as with Windows' "Duplicate".
    pub fn is_shared(&self, all: &[Self]) -> bool {
        let at = |m: &Self| (m.x, m.y, m.width, m.height);
        all.iter().filter(|m| at(m) == at(self)).count() > 1
    }
}

/// Those of a file, for a try: they come and go as the file says, and a window that fills one is as small as it says.
#[cfg(feature = "trial")]
fn made_up() -> Option<Vec<Monitor>> {
    let file = std::env::var_os("SIDEGRID_TRIAL_MONITORS")?;
    let found = std::fs::read(file).unwrap_or_default();
    Some(serde_json::from_slice(&found).unwrap_or_default())
}

/// Empty when Windows doesn't say, as without a desktop.
pub fn all() -> Vec<Monitor> {
    #[cfg(feature = "trial")]
    if let Some(made_up) = made_up() {
        return made_up;
    }
    query(QDC_ONLY_ACTIVE_PATHS)
        .0
        .iter()
        .filter_map(one)
        .collect()
}

/// Whether they are those of somebody who is at this PC over Remote Desktop. Its own are away then, and come back.
pub fn are_remote() -> bool {
    // SAFETY: it only asks for a number.
    unsafe { GetSystemMetrics(SM_REMOTESESSION) != 0 }
}

/// The ways to the monitors, and their modes. Both are empty when Windows doesn't say.
pub fn query(
    flags: QUERY_DISPLAY_CONFIG_FLAGS,
) -> (Vec<DISPLAYCONFIG_PATH_INFO>, Vec<DISPLAYCONFIG_MODE_INFO>) {
    let (mut paths, mut modes) = (0, 0);
    // SAFETY: the lists are as long as the counts that Windows gave, and live through the call. All zeros are such an entry.
    unsafe {
        if GetDisplayConfigBufferSizes(flags, &mut paths, &mut modes) != 0 {
            return Default::default();
        }
        let mut all = vec![std::mem::zeroed(); paths as usize];
        let mut more = vec![std::mem::zeroed(); modes as usize];
        let (to, with) = (all.as_mut_ptr(), more.as_mut_ptr());
        if QueryDisplayConfig(flags, &mut paths, to, &mut modes, with, null_mut()) != 0 {
            return Default::default();
        }
        all.truncate(paths as usize);
        more.truncate(modes as usize);
        (all, more)
    }
}

/// What its maker called this monitor, and Windows' own path of it. Both are empty when Windows doesn't say.
pub fn name_of(card: LUID, id: u32) -> (String, String) {
    // SAFETY: the struct says its own size and what it is for, and outlives the call. The names Windows gives end with a zero.
    unsafe {
        let mut target: DISPLAYCONFIG_TARGET_DEVICE_NAME = std::mem::zeroed();
        target.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME;
        target.header.size = size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32;
        target.header.adapterId = card;
        target.header.id = id;
        if DisplayConfigGetDeviceInfo(&mut target.header) != 0 {
            return Default::default();
        }
        let text = |name: &[u16]| {
            let end = name.iter().position(|c| *c == 0);
            String::from_utf16_lossy(&name[..end.unwrap_or(0)])
        };
        let title = text(&target.monitorFriendlyDeviceName);
        (title, text(&target.monitorDevicePath))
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
        // Without a name it is still a monitor.
        let (title, own) = name_of(path.targetInfo.adapterId, path.targetInfo.id);
        let at = mode.Anonymous1.Anonymous2.dmPosition;
        Some(Monitor {
            title,
            path: own,
            x: at.x,
            y: at.y,
            width: mode.dmPelsWidth,
            height: mode.dmPelsHeight,
        })
    }
}
