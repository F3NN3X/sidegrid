//! How this user has Windows write dates.
use windows::Win32::Globalization::{GetLocaleInfoEx, LOCALE_IFIRSTDAYOFWEEK};
use windows::core::PCWSTR;

/// The first day of the week, in days after Monday. None: Windows doesn't say.
pub fn first_day() -> Option<u8> {
    let mut text = [0u16; 8];
    // SAFETY: no name stands for the user's own, and the call is given the buffer with its length.
    let length =
        unsafe { GetLocaleInfoEx(PCWSTR::null(), LOCALE_IFIRSTDAYOFWEEK, Some(&mut text)) };
    // The length counts the zero at the end, and is 0 when it failed.
    let length = usize::try_from(length).ok()?.checked_sub(1)?;
    let day = String::from_utf16_lossy(&text[..length]).parse().ok()?;
    (day < 7).then_some(day)
}
