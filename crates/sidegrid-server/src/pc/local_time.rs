//! The time of day where this PC is, as Windows has it now.
use windows_sys::Win32::Foundation::SYSTEMTIME;
use windows_sys::Win32::System::SystemInformation::GetLocalTime;

/// Minutes since midnight.
pub fn minute() -> u32 {
    let mut now = SYSTEMTIME::default();
    // SAFETY: it is written to for the length of the call, and the call cannot fail.
    unsafe { GetLocalTime(&mut now) };
    u32::from(now.wHour) * 60 + u32::from(now.wMinute)
}
