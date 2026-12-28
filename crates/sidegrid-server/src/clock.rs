//! The time as it is written in names and answers. It is UTC, but for what people read: the names of backups and the lines of the logs have
//! the time of this PC.
use crate::pc::local_time;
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

/// The other way round.
fn seconds([year, month, date, hour, minute, second]: [u64; 6]) -> u64 {
    let (year, month) = if month > 2 {
        (year, month - 3)
    } else {
        (year.saturating_sub(1), month + 9)
    };
    let days = 365 * year + year / 4 - year / 100 + year / 400 + (153 * month + 2) / 5 + date;
    // Counted as above, where the first day of a month is 1.
    let days = days.saturating_sub(719_469);
    days * 86_400 + hour * 3600 + minute * 60 + second
}

/// So many seconds the clock of this PC is ahead of UTC at that moment.
fn ahead(at: u64) -> i64 {
    let own = local_time::here(parts(at)).map_or(at, seconds);
    own.cast_signed() - at.cast_signed()
}

/// The seconds that a date and a time such as 2027-01-01T00:00 stand for, by the clock of this PC, as a page reads them: of an hour that
/// comes twice the first is meant, and one that is left out is as long after midnight as it says. None: it is no time.
pub fn of_here(text: &str) -> Option<u64> {
    if !is_iso(&format!("{text}:00Z")) {
        return None;
    }
    let digits: String = text.chars().filter(|c| !matches!(c, '-' | ':')).collect();
    let own = read(&format!("{digits}00"))?;
    let day = 86_400;
    let before = ahead(own.checked_sub(day)?);
    let at = own.saturating_add_signed(-before);
    if ahead(at) == before {
        return Some(at);
    }
    let after = own.saturating_add_signed(-ahead(own + day));
    let is_there = after.saturating_add_signed(ahead(after)) == own;
    Some(if is_there { after } else { at })
}

/// For the name of a file that the user sees: as [`stamp`], by the clock of this PC.
pub fn stamp_here(at: u64) -> String {
    stamp(at.saturating_add_signed(ahead(at)))
}

/// When a file was made that has such a name, for an answer. Names of versions before 2026.1227 are in UTC. `written` is when the file itself
/// was: whichever of the two is nearer to it is meant.
pub fn iso_of_file(stamp: &str, written: u64) -> String {
    match read(stamp) {
        Some(named) => iso(meant(named, written, ahead(written))),
        None => iso(written),
    }
}

fn meant(named: u64, written: u64, ahead: i64) -> u64 {
    let here = named.saturating_add_signed(-ahead);
    if here.abs_diff(written) < named.abs_diff(written) {
        here
    } else {
        named
    }
}

/// The seconds a [`stamp`] stands for, with or without a number after it.
fn read(stamp: &str) -> Option<u64> {
    let part = |from: usize, to: usize| stamp.get(from..to)?.parse::<u64>().ok();
    Some(seconds([
        part(0, 4)?,
        part(4, 6)?,
        part(6, 8)?,
        part(9, 11)?,
        part(11, 13)?,
        part(13, 15)?,
    ]))
}

/// The last noon there was by the clock of this PC, or the last one of a Monday.
pub fn last_noon(now: u64, is_monday: bool) -> u64 {
    noon(now, is_monday, ahead)
}

fn noon(now: u64, is_monday: bool, ahead: impl Fn(u64) -> i64) -> u64 {
    let (day, noon) = (86_400, 43_200);
    // The first day that is counted was a Thursday.
    let half = now.saturating_add_signed(ahead(now)).saturating_sub(noon);
    let days = half / day;
    let back = if is_monday { (days + 3) % 7 } else { 0 };
    let own = days.saturating_sub(back) * day + noon;
    // The clock can have gone an hour on or back since.
    let near = own.saturating_add_signed(-ahead(now));
    own.saturating_add_signed(-ahead(near))
}

/// For a line of a log, such as 2026-01-31T19:30:00+01:00: by the clock of this PC, and how far that is ahead.
pub fn iso_here(at: u64) -> String {
    let ahead = ahead(at);
    let own = iso(at.saturating_add_signed(ahead));
    let sign = if ahead < 0 { '-' } else { '+' };
    let minutes = ahead.unsigned_abs() / 60;
    let (hours, minutes) = (minutes / 60, minutes % 60);
    format!("{}{sign}{hours:02}:{minutes:02}", own.trim_end_matches('Z'))
}

/// The same moment as [`iso`] writes it, also of a line that has it so already. None: it is no time.
pub fn utc_of(text: &str) -> Option<String> {
    if is_iso(text) {
        return Some(text.into());
    }
    let (own, zone) = text.split_at_checked(19)?;
    let own = format!("{own}Z");
    let (hours, minutes) = zone.get(1..)?.split_once(':')?;
    let digits = |n: &str| n.len() == 2 && n.bytes().all(|b| b.is_ascii_digit());
    if !is_iso(&own) || !digits(hours) || !digits(minutes) {
        return None;
    }
    let by = hours.parse::<i64>().ok()? * 3600 + minutes.parse::<i64>().ok()? * 60;
    let by = match zone.as_bytes()[0] {
        b'+' => -by,
        b'-' => by,
        _ => return None,
    };
    let stamp: String = own.chars().filter(|c| !matches!(c, '-' | ':')).collect();
    Some(iso(read(&stamp)?.saturating_add_signed(by)))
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

#[cfg(test)]
mod tests {
    #[test]
    fn dates_are_right_around_a_leap_day() {
        assert_eq!(super::iso(0), "1970-01-01T00:00:00Z");
        assert_eq!(super::iso(1_709_164_800), "2024-02-29T00:00:00Z");
        assert_eq!(super::stamp(1_709_251_199), "20240229-235959");
        assert_eq!(super::stamp(1_709_251_200), "20240301-000000");
        for at in [0, 951_782_399, 951_868_800, 1_709_251_199, 1_798_329_600] {
            assert_eq!(super::read(&super::stamp(at)), Some(at));
        }
    }

    #[test]
    fn a_name_in_utc_still_says_when_its_file_was_made() {
        // Written at 23:42:58 in UTC, and named four seconds after.
        let written = super::read("20261226-234258").expect("a time");
        let made = written + 4;
        for ahead in [3600, -18_000, 20_700, 0] {
            let here = made.saturating_add_signed(ahead);
            assert_eq!(super::meant(made, written, ahead), made, "in UTC, {ahead}");
            assert_eq!(super::meant(here, written, ahead), made, "as here, {ahead}");
        }
    }

    #[test]
    fn a_line_of_a_log_is_the_same_moment_whatever_zone_it_was_written_in() {
        let utc = "2026-12-26T23:43:02Z";
        for line in [
            utc,
            "2026-12-27T00:43:02+01:00",
            "2026-12-26T19:13:02-04:30",
        ] {
            assert_eq!(super::utc_of(line).as_deref(), Some(utc));
        }
        assert_eq!(super::utc_of("2026-12-27T00:43:02 01:00"), None);
        assert_eq!(super::utc_of("yesterday"), None);
        let at = super::read("20261226-234302").expect("a time");
        assert_eq!(super::utc_of(&super::iso_here(at)).as_deref(), Some(utc));
    }

    #[test]
    fn noon_is_the_same_moment_before_and_after_the_clock_goes_back() {
        let at = |text: &str| super::read(text).expect("a time");
        // An hour less ahead from Sunday 25 October 2026 at 01:00 in UTC.
        let ahead = |now| {
            if now < at("20261025-010000") {
                7200
            } else {
                3600
            }
        };
        let noon = |now, is_monday| super::stamp(super::noon(at(now), is_monday, ahead));
        assert_eq!(noon("20261024-095959", false), "20261023-100000");
        assert_eq!(noon("20261024-100000", false), "20261024-100000");
        assert_eq!(noon("20261025-105959", false), "20261024-100000");
        assert_eq!(noon("20261025-110000", false), "20261025-110000");
        assert_eq!(noon("20261026-105959", true), "20261019-100000");
        assert_eq!(noon("20261026-110000", true), "20261026-110000");
    }

    #[test]
    fn a_date_in_a_setting_is_that_moment_here() {
        for at in ["2027-01-01T00:00", "2027-07-01T23:59"] {
            let found = super::of_here(at).expect("a time");
            assert!(super::iso_here(found).starts_with(at), "{at}");
        }
        for none in ["", "2027-01-01", "tomorrow", "2027-01-01T00:00:00Z"] {
            assert_eq!(super::of_here(none), None, "{none}");
        }
    }
}
