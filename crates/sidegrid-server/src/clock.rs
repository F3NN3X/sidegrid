//! The time as it is written in names and answers, always in UTC.
use std::time::{SystemTime, UNIX_EPOCH};

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// The same in milliseconds, as a page counts it.
pub fn millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

/// Year, month, day, hour, minute and second.
fn parts(seconds: u64) -> [u64; 6] {
    // Counted from March, so the day that comes and goes is the last one of a year.
    let days = seconds / 86_400 + 719_468;
    let era = days / 146_097;
    let day = days % 146_097;
    let year = (day - day / 1460 + day / 36_524 - day / 146_096) / 365;
    let of_year = day - (365 * year + year / 4 - year / 100);
    let month = (5 * of_year + 2) / 153;
    let date = of_year - (153 * month + 2) / 5 + 1;
    let (month, next) = if month < 10 {
        (month + 3, 0)
    } else {
        (month - 9, 1)
    };
    let rest = seconds % 86_400;
    let year = year + era * 400 + next;
    [year, month, date, rest / 3600, rest / 60 % 60, rest % 60]
}

/// For the name of a file or folder, such as 20260131-183000. In the order of time when sorted by name.
pub fn stamp(seconds: u64) -> String {
    let [year, month, day, hour, minute, second] = parts(seconds);
    format!("{year:04}{month:02}{day:02}-{hour:02}{minute:02}{second:02}")
}

/// Whether a name is one of those, with or without a number after it.
pub fn is_stamp(name: &str) -> bool {
    let number = |n: &str, length| n.len() >= length && n.bytes().all(|b| b.is_ascii_digit());
    let mut parts = name.split('-');
    parts.next().is_some_and(|p| p.len() == 8 && number(p, 8))
        && parts.next().is_some_and(|p| p.len() == 6 && number(p, 6))
        && parts.next().is_none_or(|p| number(p, 2))
        && parts.next().is_none()
}

/// For an answer, such as 2026-01-31T18:30:00Z.
pub fn iso(seconds: u64) -> String {
    let [year, month, day, hour, minute, second] = parts(seconds);
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}

/// Whether it is written so.
pub fn is_iso(text: &str) -> bool {
    let shape = b"0000-00-00T00:00:00Z";
    let fits = |(c, s): (u8, &u8)| {
        if *s == b'0' {
            c.is_ascii_digit()
        } else {
            c == *s
        }
    };
    text.len() == shape.len() && text.bytes().zip(shape).all(fits)
}

/// The same for a [`stamp`], with or without a number after it.
pub fn iso_of(stamp: &str) -> String {
    let part = |from: usize, to: usize| stamp.get(from..to).unwrap_or_default();
    format!(
        "{}-{}-{}T{}:{}:{}Z",
        part(0, 4),
        part(4, 6),
        part(6, 8),
        part(9, 11),
        part(11, 13),
        part(13, 15)
    )
}

#[cfg(test)]
mod tests {
    #[test]
    fn dates_are_right_around_a_leap_day() {
        assert_eq!(super::iso(0), "1970-01-01T00:00:00Z");
        assert_eq!(super::iso(1_709_164_800), "2024-02-29T00:00:00Z");
        assert_eq!(super::stamp(1_709_251_199), "20240229-235959");
        assert_eq!(super::stamp(1_709_251_200), "20240301-000000");
        assert_eq!(super::iso_of("20240229-235959"), "2024-02-29T23:59:59Z");
    }
}
