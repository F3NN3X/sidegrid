//! How this user has Windows write dates and times.
use windows_sys::Win32::Globalization::{GetLocaleInfoEx, LOCALE_SNAME, LOCALE_STIMEFORMAT};

fn said(what: u32) -> String {
    let mut text = [0u16; 128];
    // No name of a language: the user's own.
    let length =
        unsafe { GetLocaleInfoEx(std::ptr::null(), what, text.as_mut_ptr(), text.len() as i32) };
    // The length counts the zero at the end, and is 0 when it failed.
    let length = usize::try_from(length).unwrap_or(0).saturating_sub(1);
    String::from_utf16_lossy(&text[..length])
}

/// The language, such as en-GB.
pub fn language() -> String {
    Some(said(LOCALE_SNAME))
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "en-GB".to_string())
}

/// Whether the day has 24 hours on the clock, and not twice 12.
pub fn has_24_hours() -> bool {
    !said(LOCALE_STIMEFORMAT).contains('h')
}
