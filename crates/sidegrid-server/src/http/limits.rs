//! How much of this PC anyone can take up: connections, the time a request takes to come in, and what it brings.
use super::answer::Wrong;
use super::headers;
use super::patient::{Patient, Writing, lend};
use super::places::{House, Place};
use crate::listen::Listeners;
use crate::stop::Stop;
use axum::Router;
use axum::body::{Body, Bytes, HttpBody};
use axum::extract::{ConnectInfo, Extension, Request, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::middleware::{Next, from_fn_with_state};
use axum::response::{IntoResponse, Response};
use hyper::body::Frame;
use hyper::server::conn::http1;
use hyper_util::rt::{TokioIo, TokioTimer};
use hyper_util::service::TowerToHyperService;
use std::net::{IpAddr, SocketAddr};
use std::pin::{Pin, pin};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::{Context, Poll};
use std::time::Duration;
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use tokio::task::JoinSet;
use tokio::time::timeout;

/// So many at a time are told that there is no room, and have this long to hear it.
const TURNED_AWAY: usize = 64;
const AWAY: Duration = Duration::from_secs(5);
const HEAD: Duration = Duration::from_secs(10);
const BODY: Duration = Duration::from_secs(30);
const FAREWELL: Duration = Duration::from_millis(250);
const KB: usize = 1024;
/// What all bodies together may take, in KB.
const BODIES: usize = 64 * KB;

/// Room for the bodies that are being read or worked on.
pub struct Bodies(Arc<Semaphore>);

impl Default for Bodies {
    fn default() -> Self {
        Self(Arc::new(Semaphore::new(BODIES)))
    }
}

impl Bodies {
    /// Reads a body of at most this many bytes. The room is taken until what comes back is dropped.
    pub async fn read(
        &self,
        body: Body,
        most: usize,
    ) -> Result<(Bytes, OwnedSemaphorePermit), Wrong> {
        let large = || {
            let say = match most {
                0 => "Nothing can be sent here.".to_string(),
                most => format!("This is more than {} MB.", most / (KB * KB)),
            };
            Wrong::new(StatusCode::PAYLOAD_TOO_LARGE, "large", say)
        };
        let least = body.size_hint().lower();
        if least > most as u64 || (most == 0 && !body.is_end_stream()) {
            return Err(large());
        }
        // One that doesn't say how much it is can be all it may be.
        let size = body.size_hint().upper().unwrap_or(most as u64);
        let size = (size.min(most as u64) as usize).div_ceil(KB) as u32;
        let read = async {
            let room = Arc::clone(&self.0).acquire_many_owned(size).await;
            let room = room.map_err(|_| Wrong::failed())?;
            let body = axum::body::to_bytes(body, most).await;
            Ok((body.map_err(|_| large())?, room))
        };
        timeout(BODY, read).await.unwrap_or_else(|_| {
            let say = "This took too long to come in.";
            Err(Wrong::new(StatusCode::REQUEST_TIMEOUT, "slow", say))
        })
    }
}

/// Put on an answer that goes on until one of the two has enough: its connection is at work for all that time.
#[derive(Clone)]
pub struct Lasts;

/// The body of an answer that lasts.
struct Lasting {
    body: Body,
    place: Arc<Place>,
}

impl HttpBody for Lasting {
    type Data = Bytes;
    type Error = axum::Error;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, axum::Error>>> {
        Pin::new(&mut self.body).poll_frame(cx)
    }
}

impl Drop for Lasting {
    fn drop(&mut self) {
        self.place.end();
    }
}

/// Whether a request from this address, with these headers, brings the token.
pub type HasToken = Arc<dyn Fn(IpAddr, &HeaderMap) -> bool + Send + Sync>;

/// What every request on one connection goes through first.
#[derive(Clone)]
struct Door {
    /// None when there was no room for it.
    place: Option<Arc<Place>>,
    has_token: HasToken,
    from: SocketAddr,
    /// Whether its last answer is one that lasts.
    lasts: Arc<AtomicBool>,
}

fn full() -> Response {
    let say = "Too much is asked at once. Try again in a moment.";
    let mut answer = Wrong::new(StatusCode::SERVICE_UNAVAILABLE, "full-house", say).into_response();
    headers::put(&mut answer, false);
    let close = HeaderValue::from_static("close");
    answer.headers_mut().insert(header::CONNECTION, close);
    answer
}

async fn through(State(door): State<Door>, request: Request, next: Next) -> Response {
    let ours = (door.has_token)(door.from.ip(), request.headers());
    let (request, rest) = lend(request);
    let place = door.place.as_ref();
    let mut answer = if place.is_some_and(|p| p.begin(ours)) {
        next.run(request).await
    } else {
        full()
    };
    let lasts = answer.extensions_mut().remove::<Lasts>().is_some();
    door.lasts.store(lasts, Ordering::Relaxed);
    if let Some(place) = place {
        if lasts {
            let place = Arc::clone(place);
            answer = answer.map(|body| Body::new(Lasting { body, place }));
        } else {
            place.end();
        }
    }
    rest.drop_it().await;
    answer
}

/// Answers until the server is to stop. What is being answered then has this long to end.
pub async fn serve(
    listeners: Listeners,
    router: Router,
    has_token: HasToken,
    stop: Stop,
    last: Duration,
) {
    let house = Arc::new(House::default());
    let turned_away = Arc::new(Semaphore::new(TURNED_AWAY));
    let mut open = JoinSet::new();
    loop {
        let (stream, from) = tokio::select! {
            () = stop.wait() => break,
            Some(_) = open.join_next() => continue,
            accepted = listeners.accept() => match accepted {
                Ok(accepted) => accepted,
                Err(_) => {
                    // Out of something for now. It would be asked again at once.
                    tokio::time::sleep(Duration::from_millis(100)).await;
                    continue;
                }
            },
        };
        let writing = Arc::<Writing>::default();
        let place = house.enter(from.ip().to_canonical(), Arc::clone(&writing));
        let stream = Patient::new(stream, Arc::clone(&writing));
        let door = Door {
            place: place.map(Arc::new),
            has_token: Arc::clone(&has_token),
            from,
            lasts: Arc::default(),
        };
        let away = match door.place {
            Some(_) => None,
            // Too many of these too: closed without an answer.
            None => match Arc::clone(&turned_away).try_acquire_owned() {
                Ok(one) => Some(one),
                Err(_) => continue,
            },
        };
        let (router, stop) = (router.clone(), stop.clone());
        open.spawn(async move {
            let answered = answer(stream, door, writing, router, stop);
            if away.is_some() {
                let _ = timeout(AWAY, answered).await;
            } else {
                answered.await;
            }
        });
    }
    drop(listeners);
    let _ = timeout(last, async { while open.join_next().await.is_some() {} }).await;
}

async fn answer(stream: Patient, door: Door, writing: Arc<Writing>, router: Router, stop: Stop) {
    let lasts = Arc::clone(&door.lasts);
    let leave = door.place.as_ref().map(|p| Arc::clone(&p.leave));
    let leave = async {
        match leave {
            Some(leave) => leave.notified().await,
            None => std::future::pending().await,
        }
    };
    let router = router
        .layer(Extension(ConnectInfo(door.from)))
        .layer(Extension(writing))
        .layer(from_fn_with_state(door, through));
    let connection = http1::Builder::new()
        .timer(TokioTimer::new())
        .header_read_timeout(HEAD)
        .serve_connection(TokioIo::new(stream), TowerToHyperService::new(router));
    let mut connection = pin!(connection);
    tokio::select! {
        _ = connection.as_mut() => return,
        () = leave => return,
        () = stop.wait() => connection.as_mut().graceful_shutdown(),
    }
    if lasts.load(Ordering::Relaxed) {
        // It ends its answer itself, and whoever doesn't read would never hear that.
        let _ = timeout(FAREWELL, connection).await;
        return;
    }
    let _ = connection.await;
}
