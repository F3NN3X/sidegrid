//! The time of day where this PC is, as Windows has it now.
use windows_sys::Win32::Foundation::SYSTEMTIME;
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
use windows_sys::Win32::System::Time::SystemTimeToTzSpecificLocalTime;

/// The time here at this moment, given as year, month, day, hour, minute and second in UTC. None: Windows can't say.
pub fn here([year, month, day, hour, minute, second]: [u64; 6]) -> Option<[u64; 6]> {
    let part = |n: u64| u16::try_from(n).ok();
    let utc = SYSTEMTIME {
        wYear: part(year)?,
        wMonth: part(month)?,
        wDay: part(day)?,
        wHour: part(hour)?,
        wMinute: part(minute)?,
        wSecond: part(second)?,
        ..SYSTEMTIME::default()
    };
    let mut own = SYSTEMTIME::default();
    // SAFETY: both are there for the length of the call. Without a zone it is the one Windows is set to.
    let is_done = unsafe { SystemTimeToTzSpecificLocalTime(std::ptr::null(), &utc, &mut own) };
    let own = [
        own.wYear,
        own.wMonth,
        own.wDay,
        own.wHour,
        own.wMinute,
        own.wSecond,
    ];
    (is_done != 0).then(|| own.map(u64::from))
}

/// Minutes since midnight.
pub fn minute() -> u32 {
    let mut now = SYSTEMTIME::default();
    // SAFETY: it is written to for the length of the call, and the call cannot fail.
    unsafe { GetLocalTime(&mut now) };
    u32::from(now.wHour) * 60 + u32::from(now.wMinute)
}
