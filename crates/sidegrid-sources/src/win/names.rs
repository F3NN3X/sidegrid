//! What a program is called: its file's description, else the file's name without `.exe`. Kept per path.
use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::{Mutex, OnceLock, PoisonError};
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::Storage::FileSystem::{
    GetDriveTypeW, GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::Shell::{IShellItem, SHCreateItemFromParsingName, SIGDN_NORMALDISPLAY};
use windows::core::{PCWSTR, PWSTR};

/// How many paths are kept.
const MOST: usize = 500;
/// What `GetDriveTypeW` says of a drive on another PC.
const DRIVE_REMOTE: u32 = 4;

pub(super) fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

/// The full path of a process's file, None when the process cannot be opened.
pub fn path_of(pid: u32) -> Option<String> {
    // SAFETY: the handle is closed before returning; the buffer is as long as the length that is passed.
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buffer = [0u16; 1024];
        let mut len = buffer.len() as u32;
        let queried = QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            PWSTR(buffer.as_mut_ptr()),
            &mut len,
        );
        let _ = CloseHandle(process);
        queried.ok()?;
        Some(String::from_utf16_lossy(&buffer[..len as usize]))
    }
}

/// One string of a version-info block, without its terminator.
///
/// # Safety
/// `block` must be a buffer filled by `GetFileVersionInfoW` that outlives the call.
unsafe fn version_string(block: &[u8], key: &str) -> Option<String> {
    let (mut value, mut len) = (std::ptr::null_mut::<c_void>(), 0u32);
    let key = wide(key);
    // SAFETY: the caller's promise about `block`; `key` ends in a NUL and outlives the call.
    let found = unsafe {
        VerQueryValueW(
            block.as_ptr().cast(),
            PCWSTR(key.as_ptr()),
            &mut value,
            &mut len,
        )
    };
    if !found.as_bool() || value.is_null() || len == 0 {
        return None;
    }
    // The value is inside the block, or it is not used.
    let (start, end) = (
        block.as_ptr() as usize,
        block.as_ptr() as usize + block.len(),
    );
    let from = value as usize;
    if from < start || !from.is_multiple_of(2) || from + len as usize * 2 > end {
        return None;
    }
    // SAFETY: the value is `len` wide characters, and it was just seen to lie inside `block`, which is borrowed for the call.
    let text = unsafe { std::slice::from_raw_parts(value.cast::<u16>(), len as usize) };
    // It ends at the first NUL, whatever the length says.
    let text = &text[..text.iter().position(|c| *c == 0).unwrap_or(text.len())];
    Some(String::from_utf16_lossy(text).trim().to_string()).filter(|t| !t.is_empty())
}

/// The `FileDescription` in a file's version info, under its first listed language.
fn read_description(path: &str) -> Option<String> {
    let file = wide(path);
    // SAFETY: the buffer is as long as the size Windows asked for and lives through every query.
    unsafe {
        let size = GetFileVersionInfoSizeW(PCWSTR(file.as_ptr()), None);
        if size == 0 {
            return None;
        }
        let mut block = vec![0u8; size as usize];
        GetFileVersionInfoW(PCWSTR(file.as_ptr()), None, size, block.as_mut_ptr().cast()).ok()?;
        let (mut value, mut len) = (std::ptr::null_mut::<c_void>(), 0u32);
        let key = wide("\\VarFileInfo\\Translation");
        let mut languages = vec![(0x0409u16, 0x04b0u16)];
        if VerQueryValueW(
            block.as_ptr().cast(),
            PCWSTR(key.as_ptr()),
            &mut value,
            &mut len,
        )
        .as_bool()
            && !value.is_null()
            && len >= 4
            && {
                // The list is inside the block, or it is not used.
                let (start, end) = (
                    block.as_ptr() as usize,
                    block.as_ptr() as usize + block.len(),
                );
                let from = value as usize;
                from >= start && from.is_multiple_of(2) && from + len as usize <= end
            }
        {
            // SAFETY: the list is `len` bytes, and it was just seen to lie inside `block`, which is alive through this scope.
            let pairs = std::slice::from_raw_parts(value.cast::<u16>(), (len / 4 * 2) as usize);
            languages = pairs
                .as_chunks::<2>()
                .0
                .iter()
                .map(|&[a, b]| (a, b))
                .collect();
        }
        languages.into_iter().find_map(|(lang, page)| {
            version_string(
                &block,
                &format!("\\StringFileInfo\\{lang:04x}{page:04x}\\FileDescription"),
            )
        })
    }
}

/// The file's name without `.exe`, as it is.
pub(super) fn stem(path: &str) -> String {
    let name = path.rsplit(['\\', '/']).next().unwrap_or(path);
    name.strip_suffix(".exe")
        .or_else(|| name.strip_suffix(".EXE"))
        .unwrap_or(name)
        .to_string()
}

fn cache() -> &'static Mutex<HashMap<String, Option<String>>> {
    static CACHE: OnceLock<Mutex<HashMap<String, Option<String>>>> = OnceLock::new();
    CACHE.get_or_init(Mutex::default)
}

/// Whether a path is on another PC, where opening a file can wait for a long time.
pub(super) fn remote(path: &str) -> bool {
    let path = path.strip_prefix("\\\\?\\").unwrap_or(path);
    if path.starts_with("\\\\") || path.starts_with("UNC\\") {
        return true;
    }
    let Some(root) = path.get(..2).filter(|r| r.as_bytes()[1] == b':') else {
        return false;
    };
    let root = wide(&format!("{root}\\"));
    // SAFETY: `root` ends in a NUL and outlives the call.
    unsafe { GetDriveTypeW(PCWSTR(root.as_ptr())) == DRIVE_REMOTE }
}

/// The file's description, if it has one. The file is opened once for each path, and not at all on another PC. No lock is held
/// while it is read.
pub fn description(path: &str) -> Option<String> {
    let known = cache()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get(path)
        .cloned();
    if let Some(known) = known {
        return known;
    }
    let read = if remote(path) {
        None
    } else {
        read_description(path)
    };
    let mut kept = cache().lock().unwrap_or_else(PoisonError::into_inner);
    if kept.len() >= MOST {
        kept.clear();
    }
    kept.insert(path.to_string(), read.clone());
    read
}

/// The files that a name was looked for in until now, with what each program is called: of what made a sound, and of what is listed.
pub fn met() -> Vec<(String, String)> {
    let known = cache().lock().unwrap_or_else(PoisonError::into_inner);
    let one = |(path, name): (&String, &Option<String>)| {
        (path.clone(), name.clone().unwrap_or_else(|| stem(path)))
    };
    known.iter().map(one).collect()
}

/// What Windows calls the app with this AppUserModelId in its list of apps. Asked once for each id, on a thread that has COM.
pub fn listed(id: &str) -> Option<String> {
    static LISTED: OnceLock<Mutex<HashMap<String, Option<String>>>> = OnceLock::new();
    let kept = LISTED.get_or_init(Mutex::default);
    let locked = || kept.lock().unwrap_or_else(PoisonError::into_inner);
    if id.is_empty() {
        return None;
    }
    if let Some(known) = locked().get(id).cloned() {
        return known;
    }
    let path = wide(&format!("shell:AppsFolder\\{id}"));
    // SAFETY: `path` ends in a NUL and outlives the call, and the text Windows gives is copied and then freed once.
    let name = unsafe {
        SHCreateItemFromParsingName::<_, _, IShellItem>(PCWSTR(path.as_ptr()), None)
            .and_then(|item| item.GetDisplayName(SIGDN_NORMALDISPLAY))
            .ok()
            .and_then(|text| {
                let name = text.to_string().ok();
                CoTaskMemFree(Some(text.0.cast()));
                name
            })
    };
    let name = name.filter(|name| !name.trim().is_empty());
    let mut kept = locked();
    if kept.len() >= MOST {
        kept.clear();
    }
    kept.insert(id.to_string(), name.clone());
    name
}

/// What a program is called: the description, else the file's name without `.exe`.
pub fn program_name(path: &str) -> String {
    description(path).unwrap_or_else(|| stem(path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_the_description_else_the_file() {
        assert_eq!(stem("C:\\Some\\Folder\\thing.exe"), "thing");
        assert_eq!(stem("thing"), "thing");
        // A file that is not there has no description.
        assert_eq!(program_name("C:\\none\\such\\file.exe"), "file");
        let system = std::env::var("SystemRoot").unwrap_or_default();
        assert!(!program_name(&format!("{system}\\System32\\notepad.exe")).is_empty());
    }
}
