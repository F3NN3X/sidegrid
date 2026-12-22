//! `/api/plugin-picture`: what a plugin's value names as a picture, a clip or a stream. It is fetched here, so no page needs a key or
//! goes to another server.
use super::Shared;
use super::answer::{Answer, Wrong};
use crate::displays::Caller;
use crate::plugins::{Media, Of, SILENT};
use axum::body::{Body, Bytes};
use axum::extract::{Extension, Path, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::IntoResponse;
use futures_util::stream::unfold;
use sidegrid_sources::asking::Stream;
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
    /// How much more of it there may be.
    left: usize,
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
        let asked = Instant::now();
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
                    let bit = bit?;
                    self.left = self.left.checked_sub(bit.len())?;
                    return Some(bit);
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
) -> Answer {
    passed_on(shared, caller, &key).await
}

/// The same for whoever asks with a ticket of this caller's.
pub async fn passed_on(shared: Arc<Shared>, caller: Caller, key: &str) -> Answer {
    let may = shared.may(&caller);
    let may = |name: &str| may.as_ref().is_none_or(|may| may.value(name));
    let found = shared.plugins.picture(key, may).await;
    let found = found.ok_or_else(Wrong::missing)?;
    let found = found.map_err(|say| Wrong::new(StatusCode::BAD_GATEWAY, "picture", say))?;
    let (says, stream, left, of) = match found {
        (Media::Picture(kind, bytes), _) => {
            return Ok(([(header::CONTENT_TYPE, kind)], bytes).into_response());
        }
        (Media::Stream(says, stream, most), of) => (says, stream, most, of),
    };
    let place = Place::take(of.connection(), &caller).ok_or_else(|| {
        let say = "There are as many streams open as there can be.";
        Wrong::new(StatusCode::SERVICE_UNAVAILABLE, "streams", say)
    })?;
    let says = HeaderValue::from_str(&says).map_err(|_| Wrong::missing())?;
    let passed = Passed {
        stream,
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
    Ok(([(header::CONTENT_TYPE, says)], Body::from_stream(bits)).into_response())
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
