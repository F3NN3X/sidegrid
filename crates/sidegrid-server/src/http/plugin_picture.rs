//! `/api/plugin-picture`: what a plugin's value names as a picture, a clip or a stream. It is fetched here, so no page needs a key or
//! goes to another server.
use super::Shared;
use super::answer::{Answer, Wrong};
use crate::displays::Caller;
use crate::plugins::{LARGEST_CLIP, Media, Of, SILENT};
use axum::body::{Body, Bytes};
use axum::extract::{Extension, Path, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use futures_util::stream::unfold;
use sidegrid_sources::asking::{Part, Stream, Wanted};
use std::io;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use tokio::sync::mpsc::{Receiver, Sender, channel};
use tokio::time::{Instant, Interval, interval};

/// So many streams are passed on at once: all together, of one connection, and to one display.
const MOST: usize = 24;
const MOST_OF_ONE: usize = 8;
const MOST_TO_ONE: usize = 12;
/// How often it is looked at whether whoever has a stream may still see it.
const LOOK: Duration = Duration::from_secs(3);

/// The streams that are passed on now: of which connection each is, and to which display. None: to the app.
static STREAMS: Mutex<Vec<(String, Option<String>)>> = Mutex::new(Vec::new());

fn streams() -> MutexGuard<'static, Vec<(String, Option<String>)>> {
    STREAMS.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The place of one stream. It is free again when this goes.
struct Place(String, Option<String>);

impl Place {
    fn take(connection: &str, caller: &Caller) -> Option<Self> {
        let to = match caller {
            Caller::Display { id, .. } => Some(id.clone()),
            _ => None,
        };
        let mut all = streams();
        let of_one = all.iter().filter(|(own, _)| own == connection).count();
        let to_one = all.iter().filter(|(_, own)| *own == to).count();
        if all.len() >= MOST || of_one >= MOST_OF_ONE || to_one >= MOST_TO_ONE {
            return None;
        }
        all.push((connection.to_string(), to.clone()));
        Some(Self(connection.to_string(), to))
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let mut all = streams();
        let own = all
            .iter()
            .position(|(of, to)| (of, to) == (&self.0, &self.1));
        own.map(|at| all.swap_remove(at));
    }
}

/// A stream on its way to a page.
struct Passed {
    stream: Stream,
    /// How much of it nobody asked for before what goes on, and how much of that is still to come.
    skip: u64,
    left: u64,
    of: Of,
    shared: Arc<Shared>,
    caller: Caller,
    looks: Interval,
    _place: Place,
}

impl Passed {
    fn may(&self) -> bool {
        let may = self.shared.may(&self.caller);
        let may = |name: &str| may.as_ref().is_none_or(|may| may.value(name));
        self.shared.displays.still(&self.caller) && self.of.is_for(may)
    }

    /// What comes next. None: it is over, by itself or because whoever has it is gone or may not have it any more.
    async fn next(&mut self, page: &Sender<Vec<u8>>) -> Option<Vec<u8>> {
        if self.left == 0 {
            return None;
        }
        let mut asked = Instant::now();
        loop {
            tokio::select! {
                biased;
                () = self.of.ends() => return None,
                () = page.closed() => return None,
                _ = self.looks.tick() => {
                    if asked.elapsed() >= SILENT || !self.may() {
                        return None;
                    }
                }
                bit = self.stream.next() => {
                    let mut bit = bit?;
                    asked = Instant::now();
                    let before = self.skip.min(bit.len() as u64);
                    self.skip -= before;
                    bit.drain(..before as usize);
                    bit.truncate(self.left.min(bit.len() as u64) as usize);
                    self.left -= bit.len() as u64;
                    if !bit.is_empty() {
                        return Some(bit);
                    }
                }
            }
        }
    }

    /// Hands it on until it is over. This runs by itself, so a page that stops reading keeps nothing open that it may not have any more.
    async fn pass_on(mut self, page: Sender<Vec<u8>>) {
        while let Some(bit) = self.next(&page).await {
            loop {
                tokio::select! {
                    biased;
                    () = self.of.ends() => return,
                    _ = self.looks.tick() => {
                        if !self.may() {
                            return;
                        }
                    }
                    room = page.reserve() => {
                        let Ok(room) = room else { return };
                        room.send(bit);
                        break;
                    }
                }
            }
        }
    }
}

pub async fn picture(
    State(shared): State<Arc<Shared>>,
    Extension(caller): Extension<Caller>,
    Path(key): Path<String>,
    headers: HeaderMap,
) -> Answer {
    passed_on(shared, caller, &key, wanted(&headers)).await
}

/// The part of a clip that is asked for.
pub fn wanted(headers: &HeaderMap) -> Option<Wanted> {
    let mut all = headers.get_all(header::RANGE).iter();
    let one = all.next().filter(|_| all.next().is_none())?;
    Wanted::read(one.to_str().ok()?)
}

/// What of a clip goes on.
#[derive(Debug, PartialEq)]
enum Gives {
    /// All of it, and how long that is when it is known.
    Whole(Option<u64>),
    /// A part, and how much comes before it that nobody asked for.
    Part(Part, u64),
    /// It has no such part.
    Beyond(u64),
    /// Its server gave another part than was asked for, or of something too large.
    Wrong,
}

/// `length` and `part`: what its server says of what comes. One that knows nothing of parts gives the whole, of which what is wanted is
/// taken here as it comes by.
fn gives(wanted: Option<Wanted>, length: Option<u64>, part: Option<&str>) -> Gives {
    if let Some(part) = part {
        let is_right = |part: &Part| {
            let own = wanted.and_then(|wanted| wanted.of(part.whole));
            part.whole <= LARGEST_CLIP
                && own.is_some_and(|own| part.first == own.first && part.last <= own.last)
                && length.is_none_or(|length| length == part.length())
        };
        let part = Part::read(part).filter(is_right);
        return part.map_or(Gives::Wrong, |part| Gives::Part(part, 0));
    }
    let length = length.filter(|length| *length <= LARGEST_CLIP);
    match (wanted, length) {
        (Some(wanted), Some(length)) => wanted
            .of(length)
            .map_or(Gives::Beyond(length), |part| Gives::Part(part, part.first)),
        (_, length) => Gives::Whole(length),
    }
}

/// The answer to somebody who asked for what lies beyond the end.
fn beyond(whole: Option<u64>) -> Response {
    let whole = whole.and_then(|whole| HeaderValue::from_str(&format!("bytes */{whole}")).ok());
    let head: HeaderMap = whole
        .map(|whole| (header::CONTENT_RANGE, whole))
        .into_iter()
        .collect();
    (StatusCode::RANGE_NOT_SATISFIABLE, head).into_response()
}

/// The same for whoever asks with a ticket of this caller's.
pub async fn passed_on(
    shared: Arc<Shared>,
    caller: Caller,
    key: &str,
    wanted: Option<Wanted>,
) -> Answer {
    let may = shared.may(&caller);
    let may = |name: &str| may.as_ref().is_none_or(|may| may.value(name));
    let found = shared.plugins.picture(key, wanted, may).await;
    let found = found.ok_or_else(Wrong::missing)?;
    let found = found.map_err(|say| Wrong::new(StatusCode::BAD_GATEWAY, "picture", say))?;
    let mut head = HeaderMap::new();
    let mut status = StatusCode::OK;
    let (says, stream, skip, left, of) = match found {
        (Media::Picture(kind, bytes), _) => {
            return Ok(([(header::CONTENT_TYPE, kind)], bytes).into_response());
        }
        (Media::Beyond, _) => return Ok(beyond(None)),
        // Only a <video> asks for a part. It would read a megabyte of it, for seconds, before it says that this is nothing it plays.
        (Media::Stream(..), _) if wanted.is_some() => {
            let say = "A stream has no parts.";
            return Err(Wrong::new(
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
                "stream",
                say,
            ));
        }
        (Media::Stream(says, stream), of) => (says, stream, 0, u64::MAX, of),
        (Media::Clip(says, stream), of) => {
            let (skip, length) = match gives(wanted, stream.length, stream.part.as_deref()) {
                Gives::Whole(length) => (0, length),
                Gives::Part(part, skip) => {
                    status = StatusCode::PARTIAL_CONTENT;
                    let range = HeaderValue::from_str(&part.header());
                    head.extend(range.ok().map(|range| (header::CONTENT_RANGE, range)));
                    (skip, Some(part.length()))
                }
                Gives::Beyond(whole) => return Ok(beyond(Some(whole))),
                Gives::Wrong => {
                    let say = "Unexpected response. Check the server address.";
                    return Err(Wrong::new(StatusCode::BAD_GATEWAY, "picture", say));
                }
            };
            if let Some(length) = length {
                head.insert(header::CONTENT_LENGTH, length.into());
                head.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
            }
            (says, stream, skip, length.unwrap_or(LARGEST_CLIP), of)
        }
    };
    let place = Place::take(of.connection(), &caller).ok_or_else(|| {
        let say = "Stream limit reached. Close unused streams.";
        Wrong::new(StatusCode::SERVICE_UNAVAILABLE, "streams", say)
    })?;
    let says = HeaderValue::from_str(&says).map_err(|_| Wrong::missing())?;
    head.insert(header::CONTENT_TYPE, says);
    let passed = Passed {
        stream,
        skip,
        left,
        of,
        shared,
        caller,
        looks: interval(LOOK),
        _place: place,
    };
    let (page, bits) = channel(1);
    tokio::spawn(passed.pass_on(page));
    let bits = unfold(bits, |mut bits: Receiver<Vec<u8>>| async move {
        let bit = bits.recv().await?;
        Some((Ok::<_, io::Error>(Bytes::from(bit)), bits))
    });
    Ok((status, head, Body::from_stream(bits)).into_response())
}

#[test]
fn a_part_is_what_was_asked_for_whether_its_server_knows_of_parts_or_not() {
    let of = |asked: &str, length: Option<u64>, part: Option<&str>| {
        gives(Wanted::read(asked), length, part)
    };
    let part = |first, last, skip| {
        let whole = 1000;
        Gives::Part(Part { first, last, whole }, skip)
    };
    let its = "bytes 200-299/1000";
    assert_eq!(of("bytes=200-299", Some(100), Some(its)), part(200, 299, 0));
    // A server may give less than was asked for, and says so.
    assert_eq!(of("bytes=200-", Some(100), Some(its)), part(200, 299, 0));
    assert_eq!(of("bytes=200-299", Some(1000), None), part(200, 299, 200));
    assert_eq!(of("bytes=1000-", Some(1000), None), Gives::Beyond(1000));
    assert_eq!(of("", Some(1000), None), Gives::Whole(Some(1000)));
    assert_eq!(of("bytes=0-1", None, None), Gives::Whole(None));
    let large = LARGEST_CLIP + 1;
    assert_eq!(of("bytes=0-1", Some(large), None), Gives::Whole(None));
    let of_large = format!("bytes 0-1/{large}");
    for (asked, length, part) in [
        ("", 100, its),
        ("bytes=0-99", 100, its),
        ("bytes=200-250", 100, its),
        ("bytes=200-299", 99, its),
        ("bytes=200-299", 100, "bytes 200-299/*"),
        ("bytes=0-1", 2, &of_large),
    ] {
        assert_eq!(of(asked, Some(length), Some(part)), Gives::Wrong, "{asked}");
    }
}

#[test]
fn no_connection_and_no_display_takes_all_the_places() {
    let display = |id: &str| Caller::Display {
        id: id.into(),
        key: String::new(),
    };
    let take = |connection: &str, id: &str, n: usize| {
        let all = (0..n).filter_map(|_| Place::take(connection, &display(id)));
        all.collect::<Vec<_>>()
    };
    let first = take("a", "one", MOST);
    assert_eq!(first.len(), MOST_OF_ONE);
    let second = take("b", "one", MOST);
    assert_eq!(second.len(), MOST_TO_ONE - MOST_OF_ONE);
    let third = take("b", "two", MOST);
    assert_eq!(third.len(), MOST_OF_ONE - second.len());
    drop((first, second, third));
    assert!(streams().is_empty());
}
