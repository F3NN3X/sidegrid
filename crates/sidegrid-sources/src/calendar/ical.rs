//! Read iCalendar and expand in local wall time so appointments keep their hour across clock changes.
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::OnceLock;

use jiff::Timestamp;
use jiff::tz::{self, TimeZone};

mod zones;

use zones::WINDOWS_TZ;

pub const DAY_MS: i64 = 86_400_000;
/// Periods tried for one event before giving up (a daily rule over 50 years).
const MAX_STEPS: i64 = 20_000;
/// What one event may spend working out its repeats, and what all of a feed's together may spend.
const EVENT_BUDGET: usize = 200_000;
const TOTAL_BUDGET: usize = 2_000_000;
/// A period that may still hold something of the window: its length of event, and a day either side for the zones.
const SLACK: i64 = 2 * DAY_MS;
/// The largest INTERVAL taken as written (anything above is clamped, which keeps the date arithmetic in range).
const MAX_INTERVAL: i64 = 100_000;

/// The zone floating times and all-day dates are read in: the server's own, or a pinned one (an IANA name) for tests.
#[derive(Debug, Clone, Copy)]
pub enum LocalZone {
    System,
    #[cfg(test)]
    Pinned(&'static str),
}

#[derive(Debug, Clone, PartialEq)]
enum ZoneKind {
    /// The literal "UTC": the wall time as it is.
    Utc,
    Named(TimeZone),
    /// A UTC offset written as the zone (`+01:00`), in seconds.
    Offset(i64),
}

/// A TZID that resolved to a zone, with the name as it was written.
#[derive(Debug, Clone, PartialEq)]
pub struct Zone {
    pub name: String,
    kind: ZoneKind,
}

/// A parsed date or date-time: `wall` in `zone` (`None` = the server's local time).
#[derive(Debug, Clone, PartialEq)]
pub struct Time {
    pub wall: i64,
    pub zone: Option<Zone>,
    pub all_day: bool,
    /// It named a zone that nobody knows, so it is read as this PC's time.
    pub unknown_zone: bool,
}

impl Time {
    fn with_wall(&self, wall: i64) -> Self {
        Self {
            wall,
            zone: self.zone.clone(),
            all_day: self.all_day,
            unknown_zone: self.unknown_zone,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Freq {
    Secondly,
    Minutely,
    Hourly,
    Daily,
    Weekly,
    Monthly,
    Yearly,
}

impl Freq {
    /// The length of a period that is shorter than a day, ms.
    fn step_ms(self) -> Option<i64> {
        match self {
            Self::Secondly => Some(1000),
            Self::Minutely => Some(60_000),
            Self::Hourly => Some(3_600_000),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
struct ByDay {
    n: i64,
    day: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Rule {
    freq: Freq,
    interval: i64,
    count: Option<i64>,
    /// `None`: no UNTIL; `Some(None)`: one that does not parse.
    until: Option<Option<Time>>,
    by_day: Vec<ByDay>,
    by_month_day: Vec<i64>,
    by_month: Vec<i64>,
    by_set_pos: Vec<i64>,
    week_start: i64,
    /// A part that is not done (or a repeat faster than a day): only the first time, or the next, is shown.
    partial: bool,
    /// It has a BY part of any kind.
    by_parts: bool,
}

/// One RDATE.
#[derive(Debug, Clone, PartialEq)]
pub struct Listed {
    start: Time,
    /// Of a period: when it ends, or how long it is. `None`: it is as long as the event.
    end: Option<Ends>,
}

#[derive(Debug, Clone, PartialEq)]
enum Ends {
    At(Time),
    /// Its days and the rest, as `duration` gives them.
    After((i64, i64)),
}

/// One VEVENT.
#[derive(Debug, Clone, PartialEq)]
pub struct Event {
    cancelled: bool,
    pub uid: String,
    pub title: String,
    pub location: String,
    pub start: Time,
    /// With a DURATION only its days are in it.
    pub end: Time,
    /// The hours, minutes and seconds of a DURATION, ms. They go by whatever the clock does, so they come after the instant of `end`.
    hours: Option<i64>,
    pub rule: Option<Rule>,
    pub exdates: Vec<Time>,
    pub rdates: Vec<Listed>,
    pub recurrence_id: Option<Time>,
}

impl Event {
    /// Its repeat has a part that is not done: it shows one time.
    pub fn partial(&self) -> bool {
        self.rule.as_ref().is_some_and(|rule| rule.partial)
    }

    /// Nothing of it can come again after `now` (ms): it has ended, or its rule has run to its UNTIL.
    pub fn over(&self, now: i64, local: LocalZone) -> bool {
        let ended = match self.rule.as_ref().and_then(|r| r.until.as_ref()) {
            Some(Some(until)) => last_of(until, &self.start, local),
            _ if self.rule.is_some() => i64::MAX,
            _ => self.end_of(self.start.wall, local),
        };
        ended < now
            && self
                .rdates
                .iter()
                .all(|r| self.end_of_listed(r, local) < now)
    }

    /// How long it is by the clock, ms.
    fn length(&self) -> i64 {
        self.end.wall - self.start.wall + self.hours.unwrap_or(0)
    }

    /// When the one that begins at this wall time ends.
    fn end_of(&self, wall: i64, local: LocalZone) -> i64 {
        let wall = wall + (self.end.wall - self.start.wall);
        instant_at(&self.end, wall, local) + self.hours.unwrap_or(0)
    }

    /// When the one at this RDATE ends.
    fn end_of_listed(&self, listed: &Listed, local: LocalZone) -> i64 {
        let t = &listed.start;
        match &listed.end {
            Some(Ends::At(end)) => return instant(end, local),
            Some(Ends::After((days, rest))) => return instant_at(t, t.wall + days, local) + rest,
            None => {}
        }
        let days = || instant_at(t, t.wall + (self.end.wall - self.start.wall), local);
        match self.hours {
            Some(hours) => days() + hours,
            // Whole days are as long as they are there.
            None if t.all_day && self.start.all_day => days(),
            None => {
                let first = instant(&self.start, local);
                instant(t, local) + (self.end_of(self.start.wall, local) - first)
            }
        }
    }

    /// It names a time zone that is not known.
    pub fn unknown_zone(&self) -> bool {
        self.start.unknown_zone || self.end.unknown_zone
    }
}

/// One occurrence in a window.
#[derive(Debug, Clone, PartialEq)]
pub struct Occurrence {
    pub id: String,
    pub title: String,
    pub location: Option<String>,
    pub start: i64,
    pub end: i64,
    pub all_day: bool,
}

/// What the repeats of a feed come to in a window.
#[derive(Debug, Default)]
pub struct Expanded {
    pub list: Vec<Occurrence>,
    /// A repeat was too big to work out all the way: something may be missing.
    pub ran_out: bool,
}

/* ---------------- dates ---------------- */

/// Days since 1970-01-01 of a civil date (`month` 1-12).
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The civil date (year, month 1-12, day) of days since 1970-01-01.
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(month <= 2), month, day)
}

/// `Date.UTC(year, month, day)` for whole numbers: a month or day out of range carries over, and years 0-99 mean 1900-1999.
fn date_utc(year: i64, month0: i64, day: i64) -> i64 {
    let year = if (0..=99).contains(&year) {
        year + 1900
    } else {
        year
    };
    let total = year.saturating_mul(12).saturating_add(month0);
    let (y, m) = (total.div_euclid(12), total.rem_euclid(12));
    days_from_civil(y, m + 1, 1)
        .saturating_add(day - 1)
        .saturating_mul(DAY_MS)
}

struct Civil {
    year: i64,
    month: i64,
    date: i64,
    weekday: i64,
}

/// The UTC fields of a time (`getUTCFullYear`, `getUTCMonth` (0-11), `getUTCDate`, `getUTCDay`).
fn civil(ms: i64) -> Civil {
    let days = ms.div_euclid(DAY_MS);
    let (year, month, date) = civil_from_days(days);
    Civil {
        year,
        month: month - 1,
        date,
        weekday: (days + 4).rem_euclid(7),
    }
}

/// The offset from UTC of a named zone at an instant, ms.
fn named_offset_ms(tz: &TimeZone, utc_ms: i64) -> i64 {
    let Ok(at) = Timestamp::from_millisecond(utc_ms) else {
        return 0;
    };
    i64::from(tz.to_offset(at).seconds()) * 1000
}

fn local_offset_ms(local: LocalZone, utc_ms: i64) -> i64 {
    match local {
        #[cfg(test)]
        LocalZone::Pinned(name) => {
            named_offset_ms(&TimeZone::get(name).unwrap_or(TimeZone::UTC), utc_ms)
        }
        LocalZone::System => named_offset_ms(&TimeZone::system(), utc_ms),
    }
}

/// The instant of a wall time as RFC 5545 and JavaScript's `new Date(y, m, d, ...)` read it: the earlier of two instants
/// when the clock repeats, and moved on by the gap when the clock skips.
fn local_to_utc(wall: i64, offset_at: impl Fn(i64) -> i64) -> i64 {
    let before = offset_at(wall - DAY_MS);
    let after = offset_at(wall + DAY_MS);
    let valid = |candidate: i64| offset_at(candidate) == wall - candidate;
    match (valid(wall - before), valid(wall - after)) {
        (true, true) => (wall - before).min(wall - after),
        (true, false) => wall - before,
        (false, true) => wall - after,
        (false, false) => wall - before,
    }
}

/// Where the day of this moment begins.
pub fn midnight(at: i64, local: LocalZone) -> i64 {
    let wall = at + local_offset_ms(local, at);
    to_instant(wall - wall.rem_euclid(DAY_MS), None, local)
}

/* ---------------- zones ---------------- */

fn tz_names() -> &'static HashMap<String, String> {
    static NAMES: OnceLock<HashMap<String, String>> = OnceLock::new();
    NAMES.get_or_init(|| {
        tz::db()
            .available()
            .map(|name| {
                (
                    name.as_str().to_ascii_lowercase(),
                    name.as_str().to_string(),
                )
            })
            .collect()
    })
}

/// `[+-]HH`, `[+-]HHMM` or `[+-]HH:MM` as a UTC offset in seconds.
fn parse_offset_zone(name: &str) -> Option<i64> {
    let bytes = name.as_bytes();
    let sign = match bytes.first()? {
        b'+' => 1,
        b'-' => -1,
        _ => return None,
    };
    let digits: Vec<u8> = bytes[1..].iter().copied().filter(|b| *b != b':').collect();
    let colon_ok = bytes.len() == 6 && bytes[3] == b':' || !bytes.contains(&b':');
    if !colon_ok
        || !digits.iter().all(u8::is_ascii_digit)
        || (digits.len() != 2 && digits.len() != 4)
    {
        return None;
    }
    let num = |from: usize| i64::from((digits[from] - b'0') * 10 + (digits[from + 1] - b'0'));
    let (hours, minutes) = (num(0), if digits.len() == 4 { num(2) } else { 0 });
    (hours <= 23 && minutes <= 59).then_some(sign * (hours * 3600 + minutes * 60))
}

/// A zone name the way `Intl.DateTimeFormat` takes it: an IANA name in any letter case, or a UTC offset.
fn resolve_zone(name: &str) -> Option<ZoneKind> {
    if name == "UTC" {
        return Some(ZoneKind::Utc);
    }
    if let Some(offset) = parse_offset_zone(name) {
        return Some(ZoneKind::Offset(offset));
    }
    let canonical = tz_names().get(&name.to_ascii_lowercase())?;
    TimeZone::get(canonical).ok().map(ZoneKind::Named)
}

/// A TZID as a zone, or `None` (then the time is read as the server's local time).
pub fn zone_of(tzid: &str) -> Option<Zone> {
    if tzid.is_empty() {
        return None;
    }
    let name = match WINDOWS_TZ
        .iter()
        .find(|(windows, _)| windows.eq_ignore_ascii_case(tzid))
    {
        Some((_, iana)) => (*iana).to_string(),
        None => strip_path_prefix(tzid).to_string(),
    };
    if name.len() > 128 {
        return None;
    }
    let kind = resolve_zone(&name)?;
    Some(Zone { name, kind })
}

/// `tzid.replace(/^\/[^/]+\/[^/]+\//, "")`: a feed's own `/mozilla.org/20050126_1/` prefix.
fn strip_path_prefix(tzid: &str) -> &str {
    let Some(rest) = tzid.strip_prefix('/') else {
        return tzid;
    };
    let Some((first, rest)) = rest.split_once('/') else {
        return tzid;
    };
    let Some((second, rest)) = rest.split_once('/') else {
        return tzid;
    };
    if first.is_empty() || second.is_empty() {
        return tzid;
    }
    rest
}

/// A wall-clock time (as if it were UTC) in `zone` as a real instant. `None` = the server's local time.
pub fn to_instant(wall: i64, zone: Option<&Zone>, local: LocalZone) -> i64 {
    let Some(zone) = zone else {
        return local_to_utc(wall, |utc| local_offset_ms(local, utc));
    };
    let offset = |utc: i64| match &zone.kind {
        ZoneKind::Utc => 0,
        ZoneKind::Named(tz) => named_offset_ms(tz, utc),
        ZoneKind::Offset(seconds) => seconds * 1000,
    };
    local_to_utc(wall, offset)
}

fn instant(t: &Time, local: LocalZone) -> i64 {
    instant_at(t, t.wall, local)
}

/// The last instant of an UNTIL: a date is that whole day where the event is, which is 23 or 25 hours long when the clock changes.
fn last_of(until: &Time, start: &Time, local: LocalZone) -> i64 {
    if until.all_day {
        instant_at(start, until.wall + DAY_MS, local) - 1
    } else {
        instant(until, local)
    }
}

/// The instant of `t`'s zone for another wall time.
fn instant_at(t: &Time, wall: i64, local: LocalZone) -> i64 {
    if t.all_day {
        to_instant(wall, None, local)
    } else {
        to_instant(wall, t.zone.as_ref(), local)
    }
}

/* ---------------- parsing ---------------- */

/// The content lines, unfolded (a line starting with a space or tab continues the one before).
fn unfold(text: &str) -> String {
    let mut unfolded = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        let skip = if rest.starts_with("\r\n") && rest[2..].starts_with([' ', '\t']) {
            3
        } else if rest.starts_with('\n') && rest[1..].starts_with([' ', '\t']) {
            2
        } else {
            unfolded.push(c);
            c.len_utf8()
        };
        rest = &rest[skip..];
    }
    unfolded
}

pub type Params = BTreeMap<String, String>;

struct Property {
    name: String,
    params: Params,
    value: String,
}

/// "DTSTART;TZID=Europe/Oslo:20261015T090000" as name, parameters and value.
fn property(line: &str) -> Option<Property> {
    // The value starts at the first colon outside a quoted parameter.
    let mut quoted = false;
    let mut at = None;
    for (i, ch) in line.char_indices() {
        if ch == '"' {
            quoted = !quoted;
        } else if ch == ':' && !quoted {
            at = Some(i);
            break;
        }
    }
    let at = at?;
    let mut parts = line[..at].split(';');
    let name = parts.next().unwrap_or("").to_uppercase();
    let mut params = Params::new();
    for p in parts {
        if let Some(eq) = p.find('=').filter(|eq| *eq > 0) {
            let value = &p[eq + 1..];
            let value = value.strip_prefix('"').unwrap_or(value);
            let value = value.strip_suffix('"').unwrap_or(value);
            params.insert(p[..eq].to_uppercase(), value.to_string());
        }
    }
    Some(Property {
        name,
        params,
        value: line[at + 1..].to_string(),
    })
}

/// A text value: `\n` is a line break, `\,` `\;` `\\` are the character, then trimmed.
fn unescape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars().peekable();
    while let Some(c) = chars.next() {
        match (c, chars.peek()) {
            ('\\', Some(&next)) if matches!(next, ',' | ';' | '\\' | 'n' | 'N') => {
                out.push(if matches!(next, 'n' | 'N') {
                    '\n'
                } else {
                    next
                });
                chars.next();
            }
            _ => out.push(c),
        }
    }
    str::trim(&out).to_string()
}

fn digits(s: &[u8]) -> Option<i64> {
    s.iter()
        .all(u8::is_ascii_digit)
        .then(|| s.iter().fold(0, |n, b| n * 10 + i64::from(b - b'0')))
}

/// "20261015T090000Z" / "20261015T090000" / "20261015" as a time, or `None`.
pub fn parse_time(value: &str, params: &Params) -> Option<Time> {
    let b = str::trim(value).as_bytes();
    let (y, mo, d) = (
        digits(b.get(0..4)?)?,
        digits(b.get(4..6)?)?,
        digits(b.get(6..8)?)?,
    );
    let (mut h, mut mi, mut s, mut z) = (None, 0, 0, false);
    match &b[8..] {
        [] => {}
        [b'T', rest @ ..] => {
            h = Some(digits(rest.get(0..2)?)?);
            mi = digits(rest.get(2..4)?)?;
            let mut tail = &rest[4..];
            if tail.len() >= 2 && tail[0].is_ascii_digit() {
                s = digits(&tail[..2])?;
                tail = &tail[2..];
            }
            match tail {
                [] => {}
                [b'Z'] => z = true,
                _ => return None,
            }
        }
        _ => return None,
    }
    let all_day = h.is_none() || params.get("VALUE").is_some_and(|v| v == "DATE");
    let wall = date_utc(y, mo - 1, d) + (h.unwrap_or(0) * 3600 + mi * 60 + s) * 1000;
    let tzid = params
        .get("TZID")
        .filter(|tzid| !tzid.is_empty() && !z && !all_day);
    let zone = if z {
        Some(Zone {
            name: "UTC".into(),
            kind: ZoneKind::Utc,
        })
    } else {
        tzid.and_then(|tzid| zone_of(tzid))
    };
    Some(Time {
        wall,
        unknown_zone: tzid.is_some() && zone.is_none(),
        zone,
        all_day,
    })
}

/// "PT1H30M" / "P1D" as ms, its days (and weeks) and the rest apart, or 0.
fn duration(value: &str) -> (i64, i64) {
    let t = str::trim(value);
    let (negative, rest) = match t.as_bytes().first() {
        Some(b'+') => (false, &t[1..]),
        Some(b'-') => (true, &t[1..]),
        _ => (false, t),
    };
    let Some(mut rest) = rest.strip_prefix('P') else {
        return (0, 0);
    };
    let take = |rest: &mut &str, unit: char| -> Option<f64> {
        let end = rest.find(|c: char| !c.is_ascii_digit())?;
        if end == 0 || !rest[end..].starts_with(unit) {
            return None;
        }
        let n = rest[..end].parse::<f64>().ok()?;
        *rest = &rest[end + 1..];
        Some(n)
    };
    let weeks = take(&mut rest, 'W');
    let days = take(&mut rest, 'D');
    let (mut hours, mut minutes, mut seconds) = (None, None, None);
    if let Some(time) = rest.strip_prefix('T') {
        rest = time;
        hours = take(&mut rest, 'H');
        minutes = take(&mut rest, 'M');
        seconds = take(&mut rest, 'S');
    }
    if !rest.is_empty() {
        return (0, 0);
    }
    let ms = |seconds: f64| {
        let ms = (seconds * 1000.0).min((3660 * DAY_MS) as f64) as i64;
        if negative { -ms } else { ms }
    };
    (
        ms((weeks.unwrap_or(0.0) * 7.0 + days.unwrap_or(0.0)) * 24.0 * 3600.0),
        ms(hours.unwrap_or(0.0) * 3600.0 + minutes.unwrap_or(0.0) * 60.0 + seconds.unwrap_or(0.0)),
    )
}

/// An RDATE: a time, or a period, which is a time with its end or its length after a "/".
fn parse_listed(value: &str, params: &Params) -> Option<Listed> {
    let Some((start, end)) = value.split_once('/') else {
        let start = parse_time(value, params)?;
        return Some(Listed { start, end: None });
    };
    let length = Some(duration(end)).filter(|length| *length != (0, 0));
    Some(Listed {
        start: parse_time(start, params)?,
        end: parse_time(end, params)
            .map(Ends::At)
            .or(length.map(Ends::After)),
    })
}

const WEEKDAYS: [&str; 7] = ["SU", "MO", "TU", "WE", "TH", "FR", "SA"];

fn parse_by_day(item: &str) -> Option<ByDay> {
    let day = WEEKDAYS.iter().position(|d| item.ends_with(d))?;
    let n = &item[..item.len() - 2];
    let digits_part = n.strip_prefix(['+', '-']).unwrap_or(n);
    if !n.is_empty() && (digits_part.is_empty() || !digits_part.bytes().all(|b| b.is_ascii_digit()))
    {
        return None;
    }
    // "0MO" counts as every Monday, like no number.
    Some(ByDay {
        n: n.parse().unwrap_or(0),
        day: day as i64,
    })
}

/// The parts of a rule that are done. Another (BYWEEKNO, BYYEARDAY, BYHOUR...) makes the rule show its first time only.
const RULE_PARTS: [&str; 9] = [
    "FREQ",
    "INTERVAL",
    "COUNT",
    "UNTIL",
    "BYDAY",
    "BYMONTHDAY",
    "BYMONTH",
    "BYSETPOS",
    "WKST",
];

fn parse_rule(value: &str) -> Option<Rule> {
    let mut parts: HashMap<String, &str> = HashMap::new();
    for p in value.split(';') {
        let mut kv = p.split('=');
        if let (Some(k), Some(v), None) = (kv.next(), kv.next(), kv.next()) {
            parts.insert(k.to_uppercase(), v);
        }
    }
    let freq = match *parts.get("FREQ")? {
        "SECONDLY" => Freq::Secondly,
        "MINUTELY" => Freq::Minutely,
        "HOURLY" => Freq::Hourly,
        "DAILY" => Freq::Daily,
        "WEEKLY" => Freq::Weekly,
        "MONTHLY" => Freq::Monthly,
        "YEARLY" => Freq::Yearly,
        _ => return None,
    };
    let list = |key: &str| -> Vec<&str> {
        parts.get(key).map_or(vec![], |v| {
            v.split(',').take(64).filter(|s| !s.is_empty()).collect()
        })
    };
    let numbers = |key: &str| -> Vec<i64> {
        list(key)
            .into_iter()
            .filter_map(|n| n.parse().ok())
            .collect()
    };
    let interval = parts
        .get("INTERVAL")
        .and_then(|n| n.parse::<i64>().ok())
        .unwrap_or(1);
    let by_parts = parts.keys().any(|key| key.starts_with("BY"));
    // A yearly BYDAY with no BYMONTH counts in the year, which is not done.
    let yearly_day =
        freq == Freq::Yearly && parts.contains_key("BYDAY") && !parts.contains_key("BYMONTH");
    let partial = freq.step_ms().is_some()
        || yearly_day
        || parts
            .keys()
            .any(|key| !RULE_PARTS.contains(&key.as_str()) && !key.starts_with("X-"));
    let by_month_day = numbers("BYMONTHDAY");
    let mut by_month: Vec<i64> = numbers("BYMONTH")
        .into_iter()
        .filter(|n| (1..=12).contains(n))
        .take(12)
        .collect();
    // In a year BYMONTHDAY is that day of every month.
    if freq == Freq::Yearly && !by_month_day.is_empty() && !parts.contains_key("BYMONTH") {
        by_month = (1..=12).collect();
    }
    Some(Rule {
        freq,
        interval: interval.clamp(1, MAX_INTERVAL),
        count: parts
            .get("COUNT")
            .filter(|v| !v.is_empty())
            .and_then(|v| v.parse().ok()),
        until: parts
            .get("UNTIL")
            .filter(|v| !v.is_empty())
            .map(|v| parse_time(v, &Params::new())),
        by_day: list("BYDAY").into_iter().filter_map(parse_by_day).collect(),
        by_month_day,
        by_month,
        by_set_pos: numbers("BYSETPOS")
            .into_iter()
            .filter(|n| *n != 0)
            .collect(),
        week_start: WEEKDAYS
            .iter()
            .position(|d| *d == parts.get("WKST").copied().unwrap_or("MO"))
            .map_or(-1, |i| i as i64),
        partial,
        by_parts,
    })
}

#[derive(Default)]
struct Draft {
    uid: Option<String>,
    title: Option<String>,
    location: Option<String>,
    status: Option<String>,
    start: Option<Time>,
    end: Option<Time>,
    duration: Option<(i64, i64)>,
    rule: Option<Rule>,
    exdates: Vec<Time>,
    rdates: Vec<Listed>,
    recurrence_id: Option<Time>,
}

impl Draft {
    fn finish(self) -> Option<Event> {
        let cancelled = self.status.as_deref() == Some("CANCELLED");
        // A cancelled exception still masks its place in the series even without DTSTART.
        let start = self
            .start
            .or_else(|| self.recurrence_id.clone().filter(|_| cancelled))?;
        let duration = self.duration.filter(|d| *d != (0, 0) && self.end.is_none());
        // What has no time of day has no hours either.
        let hours = duration.filter(|_| !start.all_day).map(|(_, rest)| rest);
        let end = self.end.unwrap_or_else(|| match duration {
            Some((days, _)) if hours.is_some() => start.with_wall(start.wall + days),
            Some((days, rest)) => start.with_wall(start.wall + days + rest),
            None => start.with_wall(start.wall + if start.all_day { DAY_MS } else { 0 }),
        });
        // Some write the day itself as the end of one whole day, where the one after it belongs.
        let end = if start.all_day && end.wall <= start.wall {
            start.with_wall(start.wall + DAY_MS)
        } else {
            end
        };
        let title = self.title.unwrap_or_default();
        Some(Event {
            cancelled,
            uid: self
                .uid
                .unwrap_or_else(|| format!("{}:{title}", start.wall)),
            title,
            location: self.location.unwrap_or_default(),
            start,
            end,
            hours,
            rule: self.rule,
            exdates: self.exdates,
            rdates: self.rdates,
            recurrence_id: self.recurrence_id,
        })
    }

    fn set(&mut self, p: Property) {
        match p.name.as_str() {
            "UID" => self.uid = Some(str::trim(&p.value).to_string()),
            "SUMMARY" => self.title = Some(unescape(&p.value)),
            "LOCATION" => self.location = Some(unescape(&p.value)),
            "STATUS" => self.status = Some(str::trim(&p.value).to_uppercase()),
            "DTSTART" => self.start = parse_time(&p.value, &p.params).or(self.start.take()),
            "DTEND" => self.end = parse_time(&p.value, &p.params).or(self.end.take()),
            "DURATION" => self.duration = Some(duration(&p.value)),
            "RRULE" => self.rule = parse_rule(&p.value),
            "EXDATE" => self.exdates.extend(
                p.value
                    .split(',')
                    .take(1024)
                    .filter_map(|v| parse_time(v, &p.params)),
            ),
            "RDATE" => self.rdates.extend(
                p.value
                    .split(',')
                    .take(1024)
                    .filter_map(|v| parse_listed(v, &p.params)),
            ),
            "RECURRENCE-ID" => {
                self.recurrence_id = parse_time(&p.value, &p.params).or(self.recurrence_id.take())
            }
            _ => {}
        }
    }
}

/// What the feed's own VTIMEZONEs say for the names that nobody else knows: the place in `X-LIC-LOCATION`, else the offset of a
/// zone that never changes (one with no DAYLIGHT part).
fn feed_zones(text: &str) -> HashMap<String, String> {
    #[derive(Default)]
    struct Own {
        tzid: String,
        location: Option<String>,
        offset: Option<String>,
        changes: bool,
    }
    let mut found = HashMap::new();
    let mut current: Option<Own> = None;
    for line in text.lines().filter(|line| line.len() <= 8192) {
        let Some(p) = property(line) else { continue };
        let value = str::trim(&p.value);
        match (p.name.as_str(), current.as_mut()) {
            ("BEGIN", _) if value.eq_ignore_ascii_case("VTIMEZONE") => {
                current = Some(Own::default())
            }
            ("BEGIN", Some(own)) if value.eq_ignore_ascii_case("DAYLIGHT") => own.changes = true,
            ("END", Some(_)) if value.eq_ignore_ascii_case("VTIMEZONE") => {
                let Some(own) = current.take().filter(|own| zone_of(&own.tzid).is_none()) else {
                    continue;
                };
                let alias = own
                    .location
                    .into_iter()
                    .chain(own.offset.filter(|_| !own.changes))
                    .find(|name| zone_of(name).is_some());
                if let Some(alias) = alias.filter(|_| !own.tzid.is_empty()) {
                    found.insert(own.tzid, alias);
                }
            }
            ("TZID", Some(own)) => own.tzid = value.to_string(),
            ("X-LIC-LOCATION", Some(own)) => own.location = Some(value.to_string()),
            ("TZOFFSETTO", Some(own)) => {
                // Two offsets are a zone that changed.
                own.changes |= own.offset.as_deref().is_some_and(|before| before != value);
                own.offset = Some(value.to_string());
            }
            _ => {}
        }
    }
    found
}

/// The VEVENTs of a feed.
pub fn parse_ics(text: &str) -> Vec<Event> {
    let text = unfold(text);
    let zones = feed_zones(&text);
    let mut events = Vec::new();
    let mut cur: Option<Draft> = None;
    // How deep inside a block of the event (a VALARM) the line is: what it says is not the event's.
    let mut inside = 0;
    for line in text.lines().filter(|line| line.len() <= 8192) {
        let Some(mut p) = property(line) else {
            continue;
        };
        let value = str::trim(&p.value);
        if p.name == "BEGIN" && value.eq_ignore_ascii_case("VEVENT") {
            cur = Some(Draft::default());
            inside = 0;
        } else if let Some(draft) = cur.as_mut() {
            if p.name == "BEGIN" {
                inside += 1;
            } else if p.name == "END" && value.eq_ignore_ascii_case("VEVENT") {
                // Always closes the event, even inside a block that never ended.
                events.extend(cur.take().and_then(Draft::finish));
                if events.len() >= 50_000 {
                    break;
                }
            } else if p.name == "END" && inside > 0 {
                inside -= 1;
            } else if inside == 0 {
                if let Some(own) = p.params.get("TZID").and_then(|tzid| zones.get(tzid)) {
                    p.params.insert("TZID".into(), own.clone());
                }
                draft.set(p);
            }
        }
    }
    events
}

/* ---------------- expansion ---------------- */

/// The day-of-month of each `weekday` in a month: [first, second, ...].
fn weekdays_of_month(year: i64, month0: i64, weekday: i64) -> Vec<i64> {
    let mut out = Vec::new();
    for d in 1..=31 {
        let c = civil(date_utc(year, month0, d));
        if c.month != month0 {
            break;
        }
        if c.weekday == weekday {
            out.push(d);
        }
    }
    out
}

/// The days of a month that a BYDAY item names: every such weekday, or the nth from the start (or the end, if negative).
fn named_days(year: i64, month0: i64, by: &ByDay) -> Vec<i64> {
    let all = weekdays_of_month(year, month0, by.day);
    if by.n == 0 {
        return all;
    }
    let index = if by.n > 0 {
        by.n - 1
    } else {
        all.len() as i64 + by.n
    };
    usize::try_from(index)
        .ok()
        .and_then(|i| all.get(i).copied())
        .into_iter()
        .collect()
}

/// A BYMONTHDAY item as a day of the month `year`-`month0`, if the month has it (negative counts from the end).
fn month_day(year: i64, month0: i64, wanted: i64) -> Option<i64> {
    let last = civil(date_utc(year, month0 + 1, 0)).date;
    let day = if wanted < 0 {
        last + wanted + 1
    } else {
        wanted
    };
    (1..=last).contains(&day).then_some(day)
}

/// Whether a candidate of a daily, weekly or monthly rule is in the months and on the days of the month that the rule limits to.
fn limited(rule: &Rule, wall: i64, by_month_day: bool) -> bool {
    let c = civil(wall);
    (rule.by_month.is_empty() || rule.by_month.contains(&(c.month + 1)))
        && (!by_month_day
            || rule.by_month_day.is_empty()
            || rule
                .by_month_day
                .iter()
                .any(|d| month_day(c.year, c.month, *d) == Some(c.date)))
}

/// The candidate starts (walls) of one period of the rule, ascending.
fn period_starts(rule: &Rule, start: i64, period: i64) -> Vec<i64> {
    let s = civil(start);
    let time = start - date_utc(s.year, s.month, s.date);
    let at = |y: i64, m: i64, d: i64| date_utc(y, m, d).saturating_add(time);
    let shift = period.saturating_mul(rule.interval);
    let mut out = match rule.freq {
        Freq::Daily => {
            let t = start.saturating_add(shift.saturating_mul(DAY_MS));
            // BYDAY on a daily rule keeps only those weekdays (FREQ=DAILY;BYDAY=MO,TU,WE,TH,FR).
            let kept =
                rule.by_day.is_empty() || rule.by_day.iter().any(|b| b.day == civil(t).weekday);
            if kept && limited(rule, t, true) {
                vec![t]
            } else {
                vec![]
            }
        }
        Freq::Weekly => {
            // The week (from WKST) holding the start, moved `period` intervals on.
            let base = start - (s.weekday - rule.week_start + 7) % 7 * DAY_MS
                + shift.saturating_mul(7 * DAY_MS);
            let days: Vec<i64> = if rule.by_day.is_empty() {
                vec![s.weekday]
            } else {
                rule.by_day.iter().map(|b| b.day).collect()
            };
            days.iter()
                .map(|day| base + (day - rule.week_start + 7) % 7 * DAY_MS)
                .filter(|wall| limited(rule, *wall, true))
                .collect()
        }
        Freq::Monthly | Freq::Yearly => {
            let months: Vec<i64> = if rule.freq == Freq::Monthly {
                vec![s.month.saturating_add(shift)]
            } else {
                let base: Vec<i64> = if rule.by_month.is_empty() {
                    vec![s.month]
                } else {
                    rule.by_month.iter().map(|m| m - 1).collect()
                };
                base.into_iter()
                    .map(|m| m.saturating_add(shift.saturating_mul(12)))
                    .collect()
            };
            let mut out = Vec::new();
            for mm in months {
                let y = s.year.saturating_add(mm.div_euclid(12));
                let m = mm.rem_euclid(12);
                let wanted: Vec<i64> = rule
                    .by_month_day
                    .iter()
                    .filter_map(|d| month_day(y, m, *d))
                    .collect();
                let days: Vec<i64> = match (rule.by_day.is_empty(), rule.by_month_day.is_empty()) {
                    // The day of the start, which a month that does not have it skips, as RFC 5545 says.
                    (true, true) => month_day(y, m, s.date).into_iter().collect(),
                    (true, false) => wanted,
                    // A weekday on one of those days: the Friday that is the 13th.
                    (false, no_month_days) => rule
                        .by_day
                        .iter()
                        .flat_map(|b| named_days(y, m, b))
                        .filter(|d| no_month_days || wanted.contains(d))
                        .collect(),
                };
                out.extend(days.into_iter().map(|d| at(y, m, d)));
            }
            // BYMONTH does not expand a monthly rule, it limits it.
            if rule.freq == Freq::Monthly {
                out.retain(|wall| limited(rule, *wall, false));
            }
            out
        }
        // Shorter than a day: not worked out period by period.
        Freq::Hourly | Freq::Minutely | Freq::Secondly => vec![],
    };
    out.sort_unstable();
    out.dedup();
    // BYSETPOS picks from what the period came to: the last weekday of the month.
    if !rule.by_set_pos.is_empty() {
        let all = std::mem::take(&mut out);
        out = rule
            .by_set_pos
            .iter()
            .filter_map(|pos| {
                let index = if *pos > 0 {
                    pos - 1
                } else {
                    all.len() as i64 + pos
                };
                usize::try_from(index)
                    .ok()
                    .and_then(|i| all.get(i).copied())
            })
            .collect();
        out.sort_unstable();
        out.dedup();
    }
    out
}

/// The earliest wall a period can hold: its day, the first day of its week, or the first of its first month.
fn period_begin(rule: &Rule, start: i64, period: i64) -> i64 {
    let s = civil(start);
    let shift = period.saturating_mul(rule.interval);
    match rule.freq {
        Freq::Daily => start.saturating_add(shift.saturating_mul(DAY_MS)),
        Freq::Weekly => (start - (s.weekday - rule.week_start + 7) % 7 * DAY_MS)
            .saturating_add(shift.saturating_mul(7 * DAY_MS)),
        _ => {
            let mm = if rule.freq == Freq::Monthly {
                s.month.saturating_add(shift)
            } else {
                shift.saturating_mul(12)
            };
            date_utc(
                s.year.saturating_add(mm.div_euclid(12)),
                mm.rem_euclid(12),
                1,
            )
        }
    }
}

/// The period to begin at for a rule that has no COUNT, so that what is before `from` costs nothing: one period before the one
/// that holds it.
fn first_period(rule: &Rule, start: i64, from: i64) -> i64 {
    if from <= start {
        return 0;
    }
    let (a, b) = (civil(start), civil(from));
    let gone = match rule.freq {
        Freq::Daily => (from - start) / DAY_MS,
        Freq::Weekly => (from - start) / (7 * DAY_MS),
        Freq::Monthly => (b.year - a.year) * 12 + b.month - a.month,
        Freq::Yearly => b.year - a.year,
        _ => 0,
    };
    (gone / rule.interval - 1).max(0)
}

/// The start walls of a recurring event up to `to_wall`, from its start when it has a COUNT (so that it is right) and from a
/// period before `near` (the wall time of the window's start) when it has not, and until UNTIL (an instant). A period with no
/// match (a daily rule's weekend) still counts as a step. The second is whether the work was cut short by a budget: this event's
/// own, or `total`, which is the feed's.
fn expand(
    ev: &Event,
    rule: &Rule,
    from: i64,
    near: i64,
    to_wall: i64,
    local: LocalZone,
    total: &mut usize,
) -> (Vec<i64>, bool) {
    // A date-only UNTIL includes that whole day.
    let until = match &rule.until {
        Some(Some(u)) => last_of(u, &ev.start, local),
        _ => i64::MAX,
    };
    let start = ev.start.wall;
    if let Some(step) = rule.freq.step_ms() {
        // Faster than daily: the first time in the window, and only that.
        let step = step.saturating_mul(rule.interval);
        // The first step that is not before `from`, by the offset of the zone at the step itself.
        let steps = |near: i64| {
            if near > start {
                (near - start).saturating_add(step - 1) / step
            } else {
                0
            }
        };
        let at = |k: i64| start.saturating_add(k.saturating_mul(step));
        let mut k = steps(near);
        for _ in 0..3 {
            let wall = at(k);
            k = steps(from.saturating_add(wall - instant_at(&ev.start, wall, local)));
        }
        if instant_at(&ev.start, at(k), local) < from {
            k += 1;
        }
        let t = at(k);
        let wanted = t <= to_wall
            && instant_at(&ev.start, t, local) <= until
            && rule.count.is_none_or(|count| k < count);
        return (if wanted { vec![t] } else { vec![] }, false);
    }
    let begin = if rule.count.is_none() {
        let length = ev.length().max(0);
        first_period(
            rule,
            start,
            near.saturating_sub(length).saturating_sub(SLACK),
        )
    } else {
        0
    };
    let mut out = Vec::new();
    let mut own = EVENT_BUDGET;
    let mut n = 0;
    for period in begin..begin.saturating_add(MAX_STEPS) {
        // Bound work, including rules that produce no matches.
        let cost =
            rule.by_month.len().max(1) * (1 + rule.by_day.len() * 5 + rule.by_month_day.len());
        if own < cost || *total < cost {
            return (out, true);
        }
        own -= cost;
        *total -= cost;
        let starts = period_starts(rule, start, period);
        // A period with no match (a month without the 31st) is skipped, not the end of the rule.
        let first = starts
            .first()
            .copied()
            .unwrap_or_else(|| period_begin(rule, start, period));
        if first > to_wall {
            return (out, false);
        }
        for t in starts {
            if t < start {
                continue;
            }
            if t > to_wall || instant_at(&ev.start, t, local) > until {
                return (out, false);
            }
            n += 1;
            if rule.count.is_some_and(|count| n > count) {
                return (out, false);
            }
            out.push(t);
        }
    }
    (out, true)
}

/// Which of these days (unix ms, one after the other, each to where the next begins) have something of the events. What goes on for days is
/// on each of them, and all else on the day it begins.
pub fn busy(events: &[Event], days: &[(i64, i64)], local: LocalZone) -> Vec<bool> {
    let mut busy = vec![false; days.len()];
    let mut mark = |ev: &Event, start: i64, end: i64| {
        let is_long = ev.start.all_day || end - start >= DAY_MS;
        let end = if is_long {
            end.max(start + 1)
        } else {
            start + 1
        };
        let first = days.partition_point(|(_, to)| *to <= start);
        let its = days.iter().zip(&mut busy).skip(first);
        for (_, is_busy) in its.take_while(|((from, _), _)| *from < end) {
            *is_busy = true;
        }
    };
    each(events, days, local, &mut mark);
    busy
}

/// The occurrences overlapping [from, to] (unix ms), soonest first.
pub fn occurrences(events: &[Event], from: i64, to: i64, local: LocalZone) -> Expanded {
    let mut out = BTreeMap::new();
    let mut push = |ev: &Event, start: i64, end: i64| {
        if end <= from || start > to {
            return;
        }
        out.insert(
            (start, ev.uid.as_str().to_owned()),
            Occurrence {
                id: format!("{}|{start}", ev.uid),
                title: if ev.title.is_empty() {
                    "Event".into()
                } else {
                    ev.title.clone()
                },
                location: (!ev.location.is_empty()).then(|| ev.location.clone()),
                start,
                end,
                all_day: ev.start.all_day,
            },
        );
        if out.len() > 200 {
            out.pop_last();
        }
    };
    let ran_out = each(events, &[(from, to)], local, &mut push);
    Expanded {
        list: out.into_values().collect(),
        ran_out,
    }
}

/// Gives every time of the events that can be in these windows, which follow each other, and some around them. Of a repeat faster than
/// daily it is the first in each window. Whether a repeat was too big to work out.
fn each(
    events: &[Event],
    windows: &[(i64, i64)],
    local: LocalZone,
    push: &mut dyn FnMut(&Event, i64, i64),
) -> bool {
    let (Some((from, _)), Some((_, to))) = (windows.first().copied(), windows.last().copied())
    else {
        return false;
    };
    // Overrides and EXDATEs may be written in UTC against a zoned start: compare instants.
    let overrides: HashSet<(&str, i64)> = events
        .iter()
        .filter_map(|ev| {
            ev.recurrence_id
                .as_ref()
                .map(|r| (ev.uid.as_str(), instant(r, local)))
        })
        .collect();
    let mut total = TOTAL_BUDGET;
    let mut ran_out = false;
    for ev in events {
        if ev.cancelled {
            continue;
        }
        let first = instant(&ev.start, local);
        let skip: HashSet<i64> = ev.exdates.iter().map(|t| instant(t, local)).collect();
        let is_out =
            |start: i64| skip.contains(&start) || overrides.contains(&(ev.uid.as_str(), start));
        match (&ev.rule, &ev.recurrence_id) {
            (Some(rule), None)
                if !rule.partial || (rule.freq.step_ms().is_some() && !rule.by_parts) =>
            {
                let length = ev.length();
                if rule.freq.step_ms().is_some() {
                    // One that goes on for days is also in a window that it began before.
                    let before = if windows.len() > 1 && length >= DAY_MS {
                        length
                    } else {
                        0
                    };
                    for (from, to) in windows {
                        let mut from = from.saturating_sub(before);
                        loop {
                            // Each that is left out is a step of its own, and there can be many.
                            if total == 0 {
                                return true;
                            }
                            total -= 1;
                            let near = from.saturating_add(ev.start.wall - first);
                            let end = to.saturating_add(2 * DAY_MS);
                            let (walls, _) = expand(ev, rule, from, near, end, local, &mut total);
                            let Some(wall) = walls.first() else { break };
                            let start = instant_at(&ev.start, *wall, local);
                            if start > *to {
                                break;
                            }
                            if !is_out(start) {
                                push(ev, start, ev.end_of(*wall, local));
                                break;
                            }
                            from = start + 1;
                        }
                    }
                } else {
                    // The window's start as a wall time of the event's own zone.
                    let near = from.saturating_add(ev.start.wall - first);
                    // Expand in wall time a day past `to` (zones), then convert each start.
                    let (walls, cut) = expand(
                        ev,
                        rule,
                        from,
                        near,
                        to.saturating_add(2 * DAY_MS),
                        local,
                        &mut total,
                    );
                    ran_out |= cut;
                    for wall in walls {
                        let start = instant_at(&ev.start, wall, local);
                        if is_out(start) {
                            continue;
                        }
                        push(ev, start, ev.end_of(wall, local));
                    }
                }
            }
            // The first time can be taken out or moved without a rule too. What it was moved to is a time of its own.
            (_, None) if is_out(first) => {}
            _ => push(ev, first, ev.end_of(ev.start.wall, local)),
        }
        // RDATEs are times of their own, besides the rule.
        if ev.recurrence_id.is_none() {
            for listed in &ev.rdates {
                let start = instant(&listed.start, local);
                if !is_out(start) {
                    push(ev, start, ev.end_of_listed(listed, local));
                }
            }
        }
    }
    ran_out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeats_use_wall_time_and_respect_exceptions_and_cancellations() {
        let events = parse_ics(
            "BEGIN:VEVENT
UID:weekly
DTSTART;TZID=W. Europe Standard Time:20260322T090000
DURATION:PT30M
RRULE:FREQ=WEEKLY;COUNT=4
EXDATE;TZID=W. Europe Standard Time:20260405T090000
END:VEVENT
BEGIN:VEVENT
UID:weekly
RECURRENCE-ID:20260412T070000Z
STATUS:CANCELLED
END:VEVENT
BEGIN:VEVENT
UID:day
DTSTART;VALUE=DATE:20260329
END:VEVENT
BEGIN:VEVENT
UID:fast
DTSTART:20260323T100000Z
RRULE:FREQ=SECONDLY
END:VEVENT",
        );
        let at = |s: &str| s.parse::<Timestamp>().unwrap().as_millisecond();
        let list = occurrences(
            &events,
            at("2026-03-21T00:00:00Z"),
            at("2026-04-14T00:00:00Z"),
            LocalZone::Pinned("Europe/Oslo"),
        )
        .list;
        assert_eq!(list.len(), 4);
        assert_eq!(list[0].start, at("2026-03-22T08:00:00Z"));
        assert!(list[1].id.starts_with("fast|"));
        assert!(list[2].all_day);
        assert_eq!(list[2].end - list[2].start, 23 * 3_600_000);
        assert_eq!(list[3].start, at("2026-03-29T07:00:00Z"));
    }
    fn at(s: &str) -> i64 {
        s.parse::<Timestamp>().unwrap().as_millisecond()
    }

    /// The occurrences of one feed between two instants, in UTC.
    fn between(ics: &str, from: &str, to: &str) -> Expanded {
        occurrences(&parse_ics(ics), at(from), at(to), LocalZone::Pinned("UTC"))
    }

    fn starts(expanded: &Expanded) -> Vec<i64> {
        expanded.list.iter().map(|o| o.start).collect()
    }

    #[test]
    fn old_series_that_ended_do_not_use_up_what_a_current_one_needs() {
        let mut ics = String::new();
        for n in 0..1500 {
            ics += &format!(
                "BEGIN:VEVENT\nUID:old{n}\nDTSTART:20150101T090000Z\nRRULE:FREQ=DAILY;UNTIL=20160101T090000Z\nEND:VEVENT\n"
            );
        }
        ics += "BEGIN:VEVENT\nUID:now\nSUMMARY:Now\nDTSTART:20150105T090000Z\nRRULE:FREQ=WEEKLY\nEND:VEVENT\n";
        let out = between(&ics, "2026-03-02T00:00:00Z", "2026-03-04T00:00:00Z");
        assert_eq!(starts(&out), [at("2026-03-02T09:00:00Z")]);
        assert!(!out.ran_out);
    }

    #[test]
    fn a_repeat_that_is_too_big_to_work_out_says_so() {
        let ics = "BEGIN:VEVENT\nUID:big\nDTSTART:20000101T090000Z\nRRULE:FREQ=DAILY;BYDAY=MO,TU,WE,TH,FR,SA,SU;COUNT=100000\nEND:VEVENT";
        assert!(between(ics, "2026-03-02T00:00:00Z", "2026-03-04T00:00:00Z").ran_out);
    }

    #[test]
    fn the_last_weekday_of_the_month_and_friday_the_13th() {
        let last = between(
            "BEGIN:VEVENT\nUID:a\nDTSTART:20260130T090000Z\nRRULE:FREQ=MONTHLY;BYDAY=MO,TU,WE,TH,FR;BYSETPOS=-1\nEND:VEVENT",
            "2026-03-01T00:00:00Z",
            "2026-04-01T00:00:00Z",
        );
        assert_eq!(starts(&last), [at("2026-03-31T09:00:00Z")]);
        let unlucky = between(
            "BEGIN:VEVENT\nUID:b\nDTSTART:20260101T090000Z\nRRULE:FREQ=MONTHLY;BYDAY=FR;BYMONTHDAY=13\nEND:VEVENT",
            "2026-01-01T00:00:00Z",
            "2026-12-31T00:00:00Z",
        );
        assert_eq!(
            starts(&unlucky),
            [
                at("2026-02-13T09:00:00Z"),
                at("2026-03-13T09:00:00Z"),
                at("2026-11-13T09:00:00Z")
            ]
        );
    }

    #[test]
    fn a_yearly_rule_with_only_a_day_of_the_month_is_in_every_month() {
        let out = between(
            "BEGIN:VEVENT\nUID:e\nDTSTART:20260131T090000Z\nRRULE:FREQ=YEARLY;BYMONTHDAY=31\nEND:VEVENT",
            "2027-01-01T00:00:00Z",
            "2027-06-01T00:00:00Z",
        );
        let days = ["01-31", "03-31", "05-31"];
        assert_eq!(
            starts(&out),
            days.map(|day| at(&format!("2027-{day}T09:00:00Z")))
        );
    }

    #[test]
    fn a_backslash_before_an_n_is_no_line_break() {
        assert_eq!(unescape(r"C:\\new\, a\nb\Nc"), "C:\\new, a\nb\nc");
    }

    #[test]
    fn a_weekly_rule_in_some_months_only_shows_in_those() {
        let out = between(
            "BEGIN:VEVENT\nUID:c\nDTSTART:20260105T090000Z\nRRULE:FREQ=WEEKLY;BYMONTH=6\nEND:VEVENT",
            "2026-01-01T00:00:00Z",
            "2026-12-31T00:00:00Z",
        );
        assert_eq!(out.list.len(), 5);
        assert_eq!(out.list[0].start, at("2026-06-01T09:00:00Z"));
    }

    #[test]
    fn a_rule_with_a_part_that_is_not_done_shows_its_first_time_only() {
        let ics = "BEGIN:VEVENT\nUID:d\nDTSTART:20260105T090000Z\nRRULE:FREQ=YEARLY;BYWEEKNO=20;BYDAY=MO\nEND:VEVENT";
        let events = parse_ics(ics);
        assert!(events[0].partial());
        let out = between(ics, "2026-01-01T00:00:00Z", "2028-01-01T00:00:00Z");
        assert_eq!(starts(&out), [at("2026-01-05T09:00:00Z")]);
        assert!(!parse_ics("BEGIN:VEVENT\nUID:e\nDTSTART:20260105T090000Z\nRRULE:FREQ=WEEKLY;BYDAY=MO;X-FOO=1\nEND:VEVENT")[0].partial());
    }

    #[test]
    fn a_rule_faster_than_daily_shows_its_first_time_in_the_window_and_an_rdate_counts() {
        let out = between(
            "BEGIN:VEVENT\nUID:f\nDTSTART:20260101T000000Z\nRRULE:FREQ=HOURLY;INTERVAL=5\nRDATE:20260401T100000Z\nEND:VEVENT",
            "2026-03-21T00:00:00Z",
            "2026-04-02T00:00:00Z",
        );
        assert_eq!(
            starts(&out),
            [at("2026-03-21T04:00:00Z"), at("2026-04-01T10:00:00Z")]
        );
        // Its COUNT has run out by then.
        let counted = between(
            "BEGIN:VEVENT\nUID:g\nDTSTART:20260101T000000Z\nRRULE:FREQ=HOURLY;COUNT=10\nEND:VEVENT",
            "2026-03-21T00:00:00Z",
            "2026-03-22T00:00:00Z",
        );
        assert!(counted.list.is_empty());
    }

    #[test]
    fn what_is_in_an_alarm_is_not_the_events() {
        let events = parse_ics(
            "BEGIN:VEVENT\nUID:h\nSUMMARY:Dentist\nDTSTART:20260105T090000Z\nBEGIN:VALARM\nTRIGGER:-PT15M\nSUMMARY:Alarm\nDESCRIPTION:Beep\nDTSTART:20200101T000000Z\nEND:VALARM\nLOCATION:Oslo\nEND:VEVENT",
        );
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].title, "Dentist");
        assert_eq!(events[0].location, "Oslo");
        assert_eq!(events[0].start.wall, at("2026-01-05T09:00:00Z"));
    }

    #[test]
    fn every_windows_zone_name_is_a_zone_and_the_feeds_own_zone_is_used() {
        for (windows, _) in WINDOWS_TZ {
            assert!(zone_of(windows).is_some(), "{windows}");
        }
        let ics = |zone: &str, tz: &str| {
            format!(
                "BEGIN:VCALENDAR\n{tz}BEGIN:VEVENT\nUID:z\nDTSTART;TZID={zone}:20260105T090000\nEND:VEVENT\nEND:VCALENDAR"
            )
        };
        let start = |text: &str| {
            let events = parse_ics(text);
            let one = &events[0];
            (
                instant(&one.start, LocalZone::Pinned("UTC")),
                one.unknown_zone(),
            )
        };
        // A name nobody knows is said, and the time is read as this PC's.
        assert_eq!(
            start(&ics("Nowhere Standard Time", "")),
            (at("2026-01-05T09:00:00Z"), true)
        );
        // The feed says where it is, or an offset that never changes.
        let place = "BEGIN:VTIMEZONE\nTZID:My Zone\nX-LIC-LOCATION:Europe/Oslo\nEND:VTIMEZONE\n";
        assert_eq!(
            start(&ics("My Zone", place)),
            (at("2026-01-05T08:00:00Z"), false)
        );
        let fixed = "BEGIN:VTIMEZONE\nTZID:Other Zone\nBEGIN:STANDARD\nTZOFFSETFROM:+0530\nTZOFFSETTO:+0530\nEND:STANDARD\nEND:VTIMEZONE\n";
        assert_eq!(
            start(&ics("Other Zone", fixed)),
            (at("2026-01-05T03:30:00Z"), false)
        );
        assert!(!start(&ics("Pacific SA Standard Time", "")).1);
    }

    #[test]
    fn round_two_rules_that_are_not_done_say_so_and_do_not_lie() {
        let oslo = |ics: &str, from: &str, to: &str| {
            occurrences(
                &parse_ics(ics),
                at(from),
                at(to),
                LocalZone::Pinned("Europe/Oslo"),
            )
        };
        // 1: a half-hourly event that began in winter is there in summer, on the summer clock.
        let out = oslo(
            "BEGIN:VEVENT\nUID:a\nDTSTART;TZID=Europe/Oslo:20260105T090000\nRRULE:FREQ=MINUTELY;INTERVAL=30\nEND:VEVENT",
            "2026-07-01T10:10:00Z",
            "2026-07-01T12:00:00Z",
        );
        assert_eq!(starts(&out), [at("2026-07-01T10:30:00Z")]);
        // 2: an hourly rule with a BY part shows DTSTART only, and says so.
        let ics =
            "BEGIN:VEVENT\nUID:b\nDTSTART:20260105T090000Z\nRRULE:FREQ=HOURLY;BYHOUR=9\nEND:VEVENT";
        assert!(parse_ics(ics)[0].partial());
        let out = between(ics, "2026-01-05T00:00:00Z", "2026-01-06T00:00:00Z");
        assert_eq!(starts(&out), [at("2026-01-05T09:00:00Z")]);
        // 3: the 20th Monday of the year is not done.
        let ics = "BEGIN:VEVENT\nUID:c\nDTSTART:20260105T090000Z\nRRULE:FREQ=YEARLY;BYDAY=20MO\nEND:VEVENT";
        assert!(parse_ics(ics)[0].partial());
        assert!(!parse_ics("BEGIN:VEVENT\nUID:c\nDTSTART:20260105T090000Z\nRRULE:FREQ=YEARLY;BYMONTH=1;BYDAY=1MO\nEND:VEVENT")[0].partial());
        // 6: an alarm that never ends does not lose the event.
        let events = parse_ics(
            "BEGIN:VEVENT\nUID:d\nSUMMARY:Kept\nDTSTART:20260105T090000Z\nBEGIN:VALARM\nTRIGGER:-PT5M\nEND:VEVENT",
        );
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].title, "Kept");
    }

    #[test]
    fn a_day_the_clock_changes_on_is_as_long_as_it_is() {
        let oslo = LocalZone::Pinned("Europe/Oslo");
        let of = |ics: &str| {
            let events = parse_ics(&format!("BEGIN:VEVENT\nUID:a\n{ics}\nEND:VEVENT"));
            let (from, to) = (at("2026-03-01T00:00:00Z"), at("2026-12-01T00:00:00Z"));
            let list = occurrences(&events, from, to, oslo).list;
            (events, list)
        };
        // The last day of a repeat is the one of 23 hours, and the one of 25.
        let (events, days) = of("DTSTART;VALUE=DATE:20260327\nRRULE:FREQ=DAILY;UNTIL=20260329");
        assert_eq!(days.len(), 3);
        assert_eq!(days[2].end, at("2026-03-29T22:00:00Z"));
        assert!(events[0].over(days[2].end + 1, oslo));
        let (events, late) =
            of("DTSTART;TZID=Europe/Oslo:20261024T233000\nRRULE:FREQ=DAILY;UNTIL=20261025");
        assert_eq!(late.len(), 2);
        assert!(!events[0].over(late[1].start - 1, oslo));
        // One of the days that are listed.
        let (_, listed) = of("DTSTART;VALUE=DATE:20260302\nRDATE;VALUE=DATE:20260329");
        assert_eq!(listed[1].end, at("2026-03-29T22:00:00Z"));
    }

    #[test]
    fn a_first_time_that_was_taken_out_or_moved_is_gone_without_a_rule_too() {
        let of = |more: &str| {
            let ics = format!(
                "BEGIN:VEVENT\nUID:a\nDTSTART:20261201T090000Z\nDURATION:PT1H\nRDATE:20261208T090000Z\n{more}\nEND:VEVENT"
            );
            starts(&between(
                &ics,
                "2026-11-30T00:00:00Z",
                "2026-12-10T00:00:00Z",
            ))
        };
        let second = at("2026-12-08T09:00:00Z");
        assert_eq!(of("EXDATE:20261201T090000Z"), [second]);
        let moved = "END:VEVENT\nBEGIN:VEVENT\nUID:a\nRECURRENCE-ID:20261201T090000Z\nDTSTART:20261202T100000Z";
        assert_eq!(of(moved), [at("2026-12-02T10:00:00Z"), second]);
    }

    #[test]
    fn hours_go_by_and_days_are_days_when_the_clock_changes() {
        let berlin = LocalZone::Pinned("Europe/Berlin");
        let of = |ics: &str| {
            let events = parse_ics(&format!("BEGIN:VEVENT\nUID:a\n{ics}\nEND:VEVENT"));
            let (from, to) = (at("2026-03-27T00:00:00Z"), at("2026-04-01T00:00:00Z"));
            let list = occurrences(&events, from, to, berlin).list;
            let ends = list.iter().map(|o| o.end).collect::<Vec<_>>();
            (events, ends)
        };
        // From half past one to half past four, as there is no time from two to three.
        let two = at("2026-03-29T02:30:00Z");
        let (events, once) = of("DTSTART;TZID=Europe/Berlin:20260329T013000\nDURATION:PT2H");
        assert_eq!(once, [two]);
        assert!(!events[0].over(two - 1, berlin) && events[0].over(two + 1, berlin));
        let (_, daily) = of(
            "DTSTART;TZID=Europe/Berlin:20260328T013000\nDURATION:PT2H\nRRULE:FREQ=DAILY;COUNT=2",
        );
        assert_eq!(daily[1], two);
        // One that is listed isn't over before it ends. A day of it goes to the same time of the next one.
        let (events, listed) = of(
            "DTSTART;TZID=Europe/Berlin:20260327T120000\nDURATION:P1DT1H\nRDATE;TZID=Europe/Berlin:20260328T120000",
        );
        assert_eq!(listed[1], at("2026-03-29T11:00:00Z"));
        assert!(!events[0].over(listed[1] - 1, berlin) && events[0].over(listed[1] + 1, berlin));
    }

    #[test]
    fn a_period_that_is_listed_has_its_own_end() {
        let out = between(
            "BEGIN:VEVENT\nUID:a\nDTSTART:20261201T090000Z\nDURATION:PT1H\nRDATE;VALUE=PERIOD:20261208T090000Z/PT2H,20261209T090000Z/20261209T120000Z\nEND:VEVENT",
            "2026-11-30T00:00:00Z",
            "2026-12-10T00:00:00Z",
        );
        let all: Vec<_> = out.list.iter().map(|o| (o.start, o.end)).collect();
        let on = |from: &str, to: &str| (at(from), at(to));
        assert_eq!(
            all,
            [
                on("2026-12-01T09:00:00Z", "2026-12-01T10:00:00Z"),
                on("2026-12-08T09:00:00Z", "2026-12-08T11:00:00Z"),
                on("2026-12-09T09:00:00Z", "2026-12-09T12:00:00Z"),
            ]
        );
    }

    #[test]
    fn the_last_day_of_a_repeat_ends_where_the_event_is() {
        // It is the 26th in Oslo already when the last one begins in New York.
        let events = parse_ics(
            "BEGIN:VEVENT\nUID:a\nDTSTART;TZID=America/New_York:20261024T200000\nRRULE:FREQ=DAILY;UNTIL=20261025\nEND:VEVENT",
        );
        let (from, to) = (at("2026-10-24T00:00:00Z"), at("2026-10-30T00:00:00Z"));
        let oslo = LocalZone::Pinned("Europe/Oslo");
        let all = occurrences(&events, from, to, oslo);
        let last = at("2026-10-26T00:00:00Z");
        assert_eq!(starts(&all), [at("2026-10-25T00:00:00Z"), last]);
        assert!(!events[0].over(last, oslo));
    }
}
