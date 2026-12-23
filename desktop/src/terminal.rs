//! The `sidegrid` command in the terminal: its folder in the app's, where nothing else is, as one entry of this user's PATH, once they have chosen it. That entry is
//! all that says whether it is on. Nothing else in PATH is changed, and a PATH that can't be read is never written.
#![allow(unsafe_code)]
use crate::installed;
use crate::registry::{self, Text};
use std::io;
use std::path::{Path, PathBuf};
use tauri::AppHandle;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    HWND_BROADCAST, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_SETTINGCHANGE,
};

const KEY: &str = "Environment";
const NAME: &str = "Path";
const COMMAND: &str = "sidegrid.exe";
/// Where it is in the app's folder (tauri.release.json): whatever is in PATH can be started by its name, and that isn't for the others.
pub const FOLDER: &str = "cli";
const BETWEEN: u16 = b';' as u16;

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

/// Where the entry for this folder is: from, and up to where.
fn find(path: &[u16], folder: &str) -> Option<(usize, usize)> {
    let mut from = 0;
    for entry in path.split(|unit| *unit == BETWEEN) {
        let to = from + entry.len();
        let text = String::from_utf16_lossy(entry);
        let text = text.trim().trim_matches('"').trim_end_matches('\\');
        if text.to_lowercase() == folder.trim_end_matches('\\').to_lowercase() {
            return Some((from, to));
        }
        from = to + 1;
    }
    None
}

/// PATH with the entry or without it. Taken out again, it is what it was before, to the letter.
fn changed(path: &[u16], folder: &str, on: bool) -> Vec<u16> {
    let mut path = path.to_vec();
    match (find(&path, folder), on) {
        (None, true) => {
            let ends = path.last() == Some(&BETWEEN);
            if !path.is_empty() && !ends {
                path.push(BETWEEN);
            }
            path.extend(units(folder));
            if ends {
                path.push(BETWEEN);
            }
        }
        (Some((from, to)), false) => {
            // With the one semicolon that came with it.
            if to < path.len() {
                path.drain(from..=to);
            } else {
                path.drain(from.saturating_sub(1)..to);
            }
        }
        _ => {}
    }
    path
}

fn is_on(key: &str, folder: &str) -> io::Result<bool> {
    let path = registry::read(key, NAME)?;
    Ok(path.is_some_and(|path| find(&path.units, folder).is_some()))
}

/// Whether anything was changed.
fn put(key: &str, folder: &str, on: bool) -> io::Result<bool> {
    // Windows itself makes it like this.
    let none = || Text {
        units: Vec::new(),
        expands: true,
    };
    let before = registry::read(key, NAME)?;
    let there = before.is_some();
    let before = before.unwrap_or_else(none);
    let units = changed(&before.units, folder, on);
    if units == before.units {
        return Ok(false);
    }
    let after = Text { units, ..before };
    let is_empty = there && !on && after.units.is_empty();
    registry::write(key, NAME, (!is_empty).then_some(&after))?;
    Ok(true)
}

/// A terminal that is opened from now on knows it.
fn tell_windows() {
    let what: Vec<u16> = KEY.encode_utf16().chain([0]).collect();
    // SAFETY: the text ends with a zero and outlives the call, which waits a second at most for each window.
    unsafe {
        SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            0,
            what.as_ptr() as isize,
            SMTO_ABORTIFHUNG,
            1000,
            std::ptr::null_mut(),
        )
    };
}

/// Takes it out, for the uninstaller. `home` is the app's folder.
pub fn forget(home: &Path) -> io::Result<()> {
    if put(KEY, &home.join(FOLDER).to_string_lossy(), false)? {
        tell_windows();
    }
    Ok(())
}

/// The command of this app in the place of another's, whose folder this is, when that one is in PATH.
fn swapped(path: &[u16], other: &str, own: Option<&str>) -> Vec<u16> {
    if find(path, other).is_none() {
        return path.to_vec();
    }
    let path = changed(path, other, false);
    match own {
        Some(own) => changed(&path, own, true),
        None => path,
    }
}

/// The same, in Windows. `other` is where that one is installed, when it is.
pub fn instead_of(other: Option<PathBuf>) -> io::Result<()> {
    let (Some(other), Some(before)) = (other, registry::read(KEY, NAME)?) else {
        return Ok(());
    };
    let own = std::env::current_exe()?.with_file_name(FOLDER);
    let own = own.join(COMMAND).is_file().then_some(own);
    let own = own.map(|own| own.to_string_lossy().into_owned());
    let own = own.filter(|own| !own.contains(';'));
    let other = other.join(FOLDER).to_string_lossy().into_owned();
    let units = swapped(&before.units, &other, own.as_deref());
    if units != before.units {
        registry::write(KEY, NAME, Some(&Text { units, ..before }))?;
        tell_windows();
    }
    Ok(())
}

/// None where there is nothing to choose: only the installed app has the command beside it, and one on a folder of its own is a try.
fn own_folder(app: &AppHandle) -> Option<String> {
    let folder = installed::folder(&app.package_info().name)?.join(FOLDER);
    let is_try = std::env::var_os("SIDEGRID_DATA_DIR").is_some();
    (!is_try && folder.join(COMMAND).is_file()).then(|| folder.to_string_lossy().into_owned())
}

#[tauri::command(async)]
pub fn terminal(app: AppHandle) -> Result<Option<bool>, String> {
    let folder = own_folder(&app);
    let is_on = folder.map(|folder| is_on(KEY, &folder)).transpose();
    is_on.map_err(|e| format!("Windows doesn't say what PATH has in it: {e}"))
}

#[tauri::command(async)]
pub fn set_terminal(app: AppHandle, on: bool) -> Result<(), String> {
    let Some(folder) = own_folder(&app) else {
        return Ok(());
    };
    if on && folder.contains(';') {
        let say =
            "Sidegrid is in a folder with a ; in its name, and Windows can't have that in PATH.";
        return Err(say.to_string());
    }
    let done = put(KEY, &folder, on);
    if done.map_err(|e| format!("PATH was left as it is: {e}"))? {
        // Each window there is can take a second to hear it.
        std::thread::spawn(tell_windows);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const OURS: &str = r"C:\Users\you\AppData\Local\Sidegrid\cli";

    #[test]
    fn one_entry_comes_and_goes_and_the_rest_stays_to_the_letter() {
        for before in [
            "",
            r"C:\tools",
            r"C:\tools;%USERPROFILE%\bin;",
            r#";;"C:\a b\";C:\Users\you\AppData\Local\Sidegrid Preview"#,
        ] {
            let with = changed(&units(before), OURS, true);
            assert!(find(&with, OURS).is_some(), "{before}");
            assert_eq!(changed(&with, OURS, true), with, "{before}: once");
            let after = String::from_utf16(&changed(&with, OURS, false)).expect("text");
            assert_eq!(after, before);
        }
        // Moved by hand, and written in another way.
        let moved = units(r#"C:\a;"c:\users\you\appdata\local\sidegrid\cli\";C:\b"#);
        assert_eq!(changed(&moved, OURS, false), units(r"C:\a;C:\b"));
    }

    #[test]
    fn the_command_of_the_preview_makes_room_only_where_it_was() {
        const THEIRS: &str = r"C:\Users\you\AppData\Local\Sidegrid Preview\cli";
        let with = |entry: &str| units(&format!(r"%A%\b;{entry};C:\c"));
        let after = |path: &[u16], own| String::from_utf16(&swapped(path, THEIRS, own));
        let now = after(&with(THEIRS), Some(OURS)).expect("text");
        assert_eq!(now, format!(r"%A%\b;C:\c;{OURS}"));
        let now = after(&with(THEIRS), None).expect("text");
        assert_eq!(now, r"%A%\b;C:\c");
        for path in ["", r"%A%\b;;C:\c", OURS] {
            assert_eq!(after(&units(path), Some(OURS)).expect("text"), path);
        }
    }

    #[test]
    fn its_kind_stays_and_what_is_no_text_is_left_alone() {
        const TRY: &str = r"Software\Sidegrid test\Environment";
        let write = |text: &str, expands| {
            let units = units(text);
            registry::write(TRY, NAME, Some(&Text { units, expands })).expect("written");
        };
        let read = || registry::read(TRY, NAME).expect("read");
        let long = r"%SystemRoot%\a;".repeat(1000);
        for (text, expands) in [(r"C:\a", false), (r"%A%\b", true), (&long, true)] {
            write(text, expands);
            assert!(put(TRY, OURS, true).expect("on") && is_on(TRY, OURS).expect("read"));
            assert_eq!(read().map(|now| now.expands), Some(expands));
            assert!(put(TRY, OURS, false).expect("off"));
            let units = units(text);
            assert_eq!(read(), Some(Text { units, expands }));
        }
        let number = std::process::Command::new("reg")
            .args(["add", &format!(r"HKCU\{TRY}"), "/v", NAME])
            .args(["/t", "REG_DWORD", "/d", "7", "/f"])
            .output();
        assert!(number.expect("reg").status.success());
        assert!(put(TRY, OURS, true).is_err() && registry::read(TRY, NAME).is_err());
        registry::write(TRY, NAME, None).expect("taken out");
        assert_eq!(read(), None);
        let gone = std::process::Command::new("reg")
            .args(["delete", r"HKCU\Software\Sidegrid test", "/f"])
            .output();
        assert!(gone.expect("reg").status.success());
    }
}
