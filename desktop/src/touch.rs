//! Gives a touchscreen back to Windows, which Zadig gave the driver WinUSB. That needs an administrator, so Windows asks. Only the windows of
//! the studio and of Settings can have it done, and what is run is in the app: the script beside this, with the two USB numbers of a device
//! that is plugged in and has that driver. Settings only for what is known to be a touchscreen. The studio also for one that isn't, as a
//! keyboard that got the driver by mistake while touch was set up. Sidegrid itself never installs a driver.
use crate::server::Keeper;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use sidegrid_server::displays::known;
use sidegrid_server::log;
use sidegrid_touch::Touchscreens;
use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{Manager, Runtime, WebviewWindow};

const SCRIPT: &str = include_str!("give-back.ps1");

/// What whoever answers No ends with, in the place of the script's own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
// A debug build starts nothing, so nothing ends there.
#[cfg_attr(all(debug_assertions, not(test)), expect(dead_code))]
enum Ended {
    With(u32),
    No,
    /// Nobody waits for it any more, and it goes on.
    GoesOn,
}

/// Windows is asked once at a time. Whoever has this asks, until it is dropped.
struct Asks;

static IS_ASKED: AtomicBool = AtomicBool::new(false);

impl Asks {
    fn new() -> Option<Self> {
        (!IS_ASKED.swap(true, Ordering::SeqCst)).then(|| Self)
    }
}

impl Drop for Asks {
    fn drop(&mut self) {
        IS_ASKED.store(false, Ordering::SeqCst);
    }
}

/// The two numbers, such as those of 222A:0001. From here on they are numbers, so nothing else can be in them.
fn numbers(usb: &str) -> Option<(u16, u16)> {
    let one = |text: &str| {
        let is_hex = text.len() == 4 && text.bytes().all(|b| b.is_ascii_hexdigit());
        is_hex.then(|| u16::from_str_radix(text, 16).ok()).flatten()
    };
    let (vendor, product) = usb.split_once(':')?;
    Some((one(vendor)?, one(product)?))
}

/// The script without what is only for people: a line that Windows starts has an end.
fn short(script: &str) -> String {
    let lines = script.lines().map(str::trim);
    let lines = lines.filter(|line| !line.is_empty() && !line.starts_with('#'));
    lines.collect::<Vec<_>>().join("\n")
}

/// What PowerShell is started with. The script is in it, so it lies in no file that another program could change before Windows has asked.
fn given(script: &str, (vendor, product): (u16, u16)) -> String {
    let command = format!(
        "& {{\n{}\n}} -Vendor '{vendor:04X}' -Product '{product:04X}'",
        short(script)
    );
    let bytes: Vec<u8> = command.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let command = STANDARD.encode(bytes);
    format!("-NoProfile -NonInteractive -ExecutionPolicy Bypass -EncodedCommand {command}")
}

/// The one place where anything is started as administrator. A debug build and a test have the other one, which starts nothing.
#[cfg(not(any(test, debug_assertions)))]
mod admin {
    #![allow(unsafe_code)]
    use super::{Asks, Ended};
    use std::io;
    use windows_sys::Win32::Foundation::{CloseHandle, ERROR_CANCELLED, WAIT_TIMEOUT};
    use windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW;
    use windows_sys::Win32::System::Threading::{
        GetExitCodeProcess, INFINITE, WaitForSingleObject,
    };
    use windows_sys::Win32::UI::Shell::{
        SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_HIDE;

    /// A driver can take Windows a minute. After that nobody waits any more, and it goes on by itself.
    const PATIENCE: u32 = 180_000;

    /// `asks` is kept until the script is over, also when nobody waits for that any more.
    pub fn run(given: &str, window: isize, asks: Asks) -> io::Result<Ended> {
        let wide = |text: &str| -> Vec<u16> { text.encode_utf16().chain([0]).collect() };
        let mut folder = [0_u16; 260];
        // SAFETY: Windows writes no more than there is room for, and says how much it was.
        let long =
            unsafe { GetSystemDirectoryW(folder.as_mut_ptr(), folder.len() as u32) } as usize;
        if long == 0 || long >= folder.len() {
            return Err(io::Error::last_os_error());
        }
        // Windows' own, and not what a path of the user leads to. It works in there too, and not in the folder that the app is in.
        let mut file = folder[..long].to_vec();
        file.extend(wide(r"\WindowsPowerShell\v1.0\powershell.exe"));
        let (verb, given) = (wide("runas"), wide(given));
        // SAFETY: all of it may be zero.
        let mut asked: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
        asked.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
        asked.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC;
        // The question comes before this window, and not only as a light in the taskbar.
        asked.hwnd = window as _;
        asked.lpVerb = verb.as_ptr();
        asked.lpFile = file.as_ptr();
        asked.lpParameters = given.as_ptr();
        asked.lpDirectory = folder.as_ptr();
        asked.nShow = SW_HIDE;
        // SAFETY: each text ends with a zero and outlives the calls. The process is ours to let go of.
        unsafe {
            if ShellExecuteExW(&mut asked) == 0 {
                let why = io::Error::last_os_error();
                let is_no = why.raw_os_error() == Some(ERROR_CANCELLED.cast_signed());
                return if is_no { Ok(Ended::No) } else { Err(why) };
            }
            if asked.hProcess.is_null() {
                return Err(io::Error::other("Windows gave no process"));
            }
            if WaitForSingleObject(asked.hProcess, PATIENCE) == WAIT_TIMEOUT {
                let process = asked.hProcess as isize;
                std::thread::spawn(move || {
                    WaitForSingleObject(process as _, INFINITE);
                    CloseHandle(process as _);
                    drop(asks);
                });
                return Ok(Ended::GoesOn);
            }
            let mut code = 1;
            let is_said = GetExitCodeProcess(asked.hProcess, &mut code) != 0;
            let why = io::Error::last_os_error();
            CloseHandle(asked.hProcess);
            if is_said {
                Ok(Ended::With(code))
            } else {
                Err(why)
            }
        }
    }
}

#[cfg(any(test, debug_assertions))]
mod admin {
    use super::{Asks, Ended};
    use std::io;

    pub fn run(_: &str, _: isize, _: Asks) -> io::Result<Ended> {
        Err(io::Error::other(
            "a debug build starts nothing as administrator",
        ))
    }
}

/// Has it done when these are the numbers of one touchscreen here that has WinUSB. With `known` only when it is one of those. In a word how it went, or a sentence why not.
fn give_back(
    screens: &dyn Touchscreens,
    usb: &str,
    known: Option<&BTreeSet<String>>,
    run: impl FnOnce(&str) -> std::io::Result<Ended>,
) -> Result<&'static str, String> {
    let own = numbers(usb).ok_or("These are not the USB numbers of a touchscreen.")?;
    if known.is_some_and(|known| !known.iter().any(|one| numbers(one) == Some(own))) {
        return Err(
            "Touchscreen not recognised. Check the selected device. No changes made.".into(),
        );
    }
    let all = screens
        .all()
        .map_err(|_| "Couldn't list touchscreens. Reconnect the device and retry.")?;
    let mut its = all.iter().filter(|one| numbers(&one.usb) == Some(own));
    let one = its
        .next()
        .ok_or("Reconnect the touchscreen and try again.")?;
    if its.next().is_some() {
        let say =
            "Restoring the driver would affect both matching devices. Unplug the other one first.";
        return Err(say.into());
    }
    if !one.is_ready && !one.is_part {
        return Ok("none");
    }
    let ended = run(&given(SCRIPT, own));
    log::say(&format!("a touchscreen goes back to Windows: {ended:?}"));
    match ended {
        Ok(Ended::With(0)) => Ok("done"),
        Ok(Ended::With(10)) => Ok("restart"),
        Ok(Ended::With(4)) => Ok("left"),
        Ok(Ended::With(2)) => Ok("none"),
        Ok(Ended::No) => Ok("no"),
        Ok(Ended::GoesOn) => Ok("goes-on"),
        Ok(Ended::With(3)) => Err("Driver unchanged. It may be shared or wasn't installed by Zadig. Check Device Manager.".into()),
        Ok(Ended::With(5)) => Err("Driver removed. Reconnect the USB cable so Windows can detect the device.".into()),
        Ok(Ended::With(_)) => Err("Couldn't remove driver. Reconnect the device and retry.".into()),
        Err(why) => Err(format!("Windows couldn't restore the driver. Check Device Manager. Details: {why}.")),
    }
}

/// Only from the windows of the studio and of Settings (`capabilities/`). Windows asks once at a time.
#[tauri::command(async)]
pub fn give_back_touchscreen<R: Runtime>(
    window: WebviewWindow<R>,
    usb: &str,
) -> Result<&'static str, String> {
    let Some(asks) = Asks::new() else {
        return Err("Wait for the current driver change to finish, then try again.".into());
    };
    let own = window.hwnd().map_or(0, |handle| handle.0 as isize);
    let screens = sidegrid_touch::chosen();
    let keeper = window.try_state::<Keeper>();
    let root = keeper.as_ref().map(|keeper| keeper.root());
    let known = (window.label() != "studio").then(|| root.map_or_else(BTreeSet::new, known::read));
    let done = give_back(screens.as_ref(), usb, known.as_ref(), |given| {
        admin::run(given, own, asks)
    });
    if let (Some(root), Ok("done" | "restart" | "none")) = (root, &done) {
        known::drivers(root, [(usb.to_string(), false)]);
    }
    done
}

#[cfg(test)]
mod tests;
