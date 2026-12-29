//! A part of a clip, as a browser asks for one: Safari plays none of a server that only gives it whole. One part at a time. Whoever asks for
//! several, or in another way, gets the whole, as the rules of HTTP allow.

/// What was asked for, before anybody knows how long the whole is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wanted {
    /// From this byte, up to and with that one or the end.
    From(u64, Option<u64>),
    /// So many at the end.
    Last(u64),
}

/// The first and the last byte of a part, and how long the whole is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Part {
    pub first: u64,
    pub last: u64,
    pub whole: u64,
}

/// Digits only: `+5` is a number to Rust and none here.
fn number(text: &str) -> Option<u64> {
    let is_one = !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    text.parse().ok().filter(|_| is_one)
}

impl Wanted {
    /// Of a `Range` header.
    pub fn read(header: &str) -> Option<Self> {
        let (first, last) = header.trim().strip_prefix("bytes=")?.split_once('-')?;
        match (first, last) {
            ("", last) => number(last).map(Self::Last),
            (first, "") => Some(Self::From(number(first)?, None)),
            (first, last) => {
                let (first, last) = (number(first)?, number(last)?);
                (first <= last).then_some(Self::From(first, Some(last)))
            }
        }
    }

    /// The same as a header, in our own words.
    pub fn header(self) -> String {
        match self {
            Self::From(first, None) => format!("bytes={first}-"),
            Self::From(first, Some(last)) => format!("bytes={first}-{last}"),
            Self::Last(many) => format!("bytes=-{many}"),
        }
    }

    /// Which part of something this long that is. None: it has no such part.
    pub fn of(self, whole: u64) -> Option<Part> {
        let end = whole.checked_sub(1)?;
        let (first, last) = match self {
            Self::From(first, last) => (first, last.unwrap_or(end).min(end)),
            Self::Last(0) => return None,
            Self::Last(many) => (whole.saturating_sub(many), end),
        };
        (first <= last).then_some(Part { first, last, whole })
    }
}

impl Part {
    /// Of a `Content-Range` header that says how long the whole is.
    pub fn read(header: &str) -> Option<Self> {
        let (part, whole) = header.trim().strip_prefix("bytes ")?.split_once('/')?;
        let (first, last) = part.split_once('-')?;
        let (first, last, whole) = (number(first)?, number(last)?, number(whole)?);
        (first <= last && last < whole).then_some(Self { first, last, whole })
    }

    pub fn header(self) -> String {
        format!("bytes {}-{}/{}", self.first, self.last, self.whole)
    }

    pub fn length(self) -> u64 {
        self.last - self.first + 1
    }
}

#[test]
fn one_part_is_read_and_anything_else_is_none() {
    let part = |header: &str| Wanted::read(header)?.of(100).map(Part::header);
    for (asked, given) in [
        ("bytes=0-1", "bytes 0-1/100"),
        ("bytes=10-", "bytes 10-99/100"),
        ("bytes=90-500", "bytes 90-99/100"),
        ("bytes=-30", "bytes 70-99/100"),
        ("bytes=-500", "bytes 0-99/100"),
    ] {
        assert_eq!(part(asked).as_deref(), Some(given), "{asked}");
        let read = Wanted::read(asked).map(Wanted::header);
        assert_eq!(read.as_deref(), Some(asked));
        assert_eq!(Part::read(given).map(Part::header).as_deref(), Some(given));
    }
    for beyond in ["bytes=100-", "bytes=100-200", "bytes=-0"] {
        let wanted = Wanted::read(beyond).expect("it can be read");
        assert_eq!(wanted.of(100), None, "{beyond}");
    }
    assert_eq!(Wanted::From(0, None).of(0), None);
    for other in [
        "",
        "bytes=",
        "bytes=-",
        "bytes=5-1",
        "bytes=0-1,4-5",
        "bytes=+1-2",
        "bytes= 1-2",
        "items=0-1",
        "bytes=0-99999999999999999999",
    ] {
        assert_eq!(Wanted::read(other), None, "{other}");
    }
    for other in [
        "bytes */100",
        "bytes 0-1/*",
        "bytes 5-1/100",
        "bytes 0-100/100",
        "0-1/100",
    ] {
        assert_eq!(Part::read(other), None, "{other}");
    }
}
