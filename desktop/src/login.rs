//! Starts with Windows, once the user has chosen it: a line of this user's in the registry, where Windows' own list of such programs
//! shows it. The uninstaller takes it out.
#![allow(unsafe_code)]
use crate::HIDDEN;
use sidegrid_server::{log, store};
use std::path::Path;
use windows_sys::Win32::Foundation::ERROR_SUCCESS;
use windows_sys::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW,
};

const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

/// Makes Windows do what the settings say. `name` is the program's.
pub fn follow(root: &Path, name: &str) {
    // On a folder of its own it is a try, and Windows would start it on the real one.
    if std::env::var_os("SIDEGRID_DATA_DIR").is_some() {
        return;
    }
    // While the file can't be read or used, what was chosen last stays.
    let Some(settings) = store::written(root) else {
        return;
    };
    let chosen = settings.start.and_then(|start| start.login) == Some(true);
    let Ok(program) = std::env::current_exe() else {
        return;
    };
    let line = chosen.then(|| wide(&format!("\"{}\" {HIDDEN}", program.display())));
    let name = wide(name);
    if read(&name) != line && !write(&name, line.as_deref()) {
        log::say("Windows doesn't let the start with Windows be changed");
    }
}

fn read(name: &[u16]) -> Option<Vec<u16>> {
    let key = wide(KEY);
    let mut line = vec![0u16; 1024];
    let mut bytes = 2048;
    // SAFETY: the texts end with a zero, and `bytes` is how much `line` holds.
    let done = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            line.as_mut_ptr().cast(),
            &raw mut bytes,
        )
    };
    line.truncate(bytes as usize / 2);
    (done == ERROR_SUCCESS).then_some(line)
}

/// None takes it out.
fn write(name: &[u16], line: Option<&[u16]>) -> bool {
    let key = wide(KEY);
    // SAFETY: the texts end with a zero, and the size is the line's own in bytes.
    let done = unsafe {
        match line {
            Some(line) => RegSetKeyValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                name.as_ptr(),
                REG_SZ,
                line.as_ptr().cast(),
                u32::try_from(size_of_val(line)).unwrap_or_default(),
            ),
            None => RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr()),
        }
    };
    done == ERROR_SUCCESS
}
