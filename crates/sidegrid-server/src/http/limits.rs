//! How much of this PC anyone can take up: connections, the time a request takes to come in, and what it brings.
use super::answer::Wrong;
use super::headers;
use super::patient::{Patient, Writing, lend};
use super::places::{House, Place};
use super::secure::IsSecure;
use crate::listen::Listeners;
use crate::secure::Answers;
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
use rustls::ServerConfig;
use std::future::poll_fn;
use std::net::{IpAddr, SocketAddr};
use std::pin::{Pin, pin};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::{Context, Poll};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::TcpStream;
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use tokio::task::JoinSet;
use tokio::time::timeout;
use tokio_rustls::{TlsAcceptor, server::TlsStream};

/// So many at a time are told that there is no room, and have this long to hear it.
const TURNED_AWAY: usize = 64;
const AWAY: Duration = Duration::from_secs(5);
const HEAD: Duration = Duration::from_secs(10);
const BODY: Duration = Duration::from_secs(30);
/// The first byte of whoever begins with TLS (a handshake, RFC 8446, 5.1). No request over http begins with it.
const HANDSHAKE: u8 = 22;
const FAREWELL: Duration = Duration::from_millis(250);
const KB: usize = 1024;
/// Whoever sends a body and stops for this long gives up its place.
pub const STALL: Duration = Duration::from_secs(10);
/// What all large bodies together may take, in KB: the file of a package is up to 70 MB. They never take the room of the others.
const LARGE_BODIES: usize = 80 * KB;
const BODIES: usize = 24 * KB;
/// More than this is a large one: a picture or a package.
const LARGE: usize = 2 * KB * KB;

/// Room for the bodies that are being read or worked on.
pub struct Bodies {
    small: Arc<Semaphore>,
    large: Arc<Semaphore>,
}

impl Default for Bodies {
    fn default() -> Self {
        Self {
            small: Arc::new(Semaphore::new(BODIES)),
            large: Arc::new(Semaphore::new(LARGE_BODIES)),
        }
    }
}

/// Why a body was not read.
enum Unread {
    Large,
    Slow,
}

/// The whole body, when it is no larger than this and never stops for long.
async fn whole(mut body: Body, most: usize) -> Result<Bytes, Unread> {
    let mut read = Vec::new();
    loop {
        let next = poll_fn(|cx| Pin::new(&mut body).poll_frame(cx));
        let next = timeout(STALL, next).await.map_err(|_| Unread::Slow)?;
        let Some(frame) = next else {
            return Ok(read.into());
        };
        // One that breaks off is as good as one that never comes.
        let frame = frame.map_err(|_| Unread::Slow)?;
        if let Ok(data) = frame.into_data() {
            if read.len() + data.len() > most {
                return Err(Unread::Large);
            }
            read.extend_from_slice(&data);
        }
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
        let slow = || {
            let say = "This took too long to come in.";
            Wrong::new(StatusCode::REQUEST_TIMEOUT, "slow", say)
        };
        let least = body.size_hint().lower();
        if least > most as u64 || (most == 0 && !body.is_end_stream()) {
            return Err(large());
        }
        // One that doesn't say how much it is can be all it may be.
        let size = body.size_hint().upper().unwrap_or(most as u64);
        let size = size.min(most as u64) as usize;
        let rooms = if size > LARGE {
            &self.large
        } else {
            &self.small
        };
        let read = async {
            let room = Arc::clone(rooms).acquire_many_owned(size.div_ceil(KB) as u32);
            let room = room.await.map_err(|_| Wrong::failed())?;
            match whole(body, most).await {
                Ok(body) => Ok((body, room)),
                Err(Unread::Large) => Err(large()),
                Err(Unread::Slow) => Err(slow()),
            }
        };
        timeout(BODY, read).await.unwrap_or_else(|_| Err(slow()))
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

/// What https is answered with. None: it isn't, and then every connection is taken for http.
pub type Tls = Arc<dyn Fn() -> Option<Answers> + Send + Sync>;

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
    let say = "Too many requests. Try again shortly.";
    let mut answer = Wrong::new(StatusCode::SERVICE_UNAVAILABLE, "full-house", say).into_response();
    headers::put(&mut answer, headers::Kind::Page);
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

/// How somebody begins who came just now: with http, or with https once that is agreed on.
enum Begun {
    Plain(Patient),
    Secure(Box<TlsStream<Patient>>),
}

/// None: they said nothing in time, or couldn't agree. Nothing of what they said is looked at but for that.
async fn begun(
    stream: TcpStream,
    tls: Option<Arc<ServerConfig>>,
    writing: Arc<Writing>,
) -> Option<Begun> {
    let Some(tls) = tls else {
        return Some(Begun::Plain(Patient::new(stream, writing)));
    };
    let agree = async {
        let mut first = [0];
        // It stays there to be read.
        let is_secure = stream.peek(&mut first).await.ok()? == 1 && first[0] == HANDSHAKE;
        let stream = Patient::new(stream, writing);
        if !is_secure {
            return Some(Begun::Plain(stream));
        }
        let agreed = TlsAcceptor::from(tls).accept(stream).await.ok()?;
        Some(Begun::Secure(Box::new(agreed)))
    };
    timeout(HEAD, agree).await.ok().flatten()
}

/// Answers until the server is to stop. What is being answered then has this long to end.
pub async fn serve(
    listeners: Listeners,
    router: Router,
    has_token: HasToken,
    tls: Tls,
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
        // Windows would hold back what is small until the last one was heard, and a finger on a touchscreen would come late.
        let _ = stream.set_nodelay(true);
        let tls = tls();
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
            let answered = answer((stream, tls), door, writing, router, stop);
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

async fn answer(
    (stream, tls): (TcpStream, Option<Answers>),
    door: Door,
    writing: Arc<Writing>,
    router: Router,
    stop: Stop,
) {
    let leave = door.place.as_ref().map(|p| Arc::clone(&p.leave));
    let leave = async {
        match leave {
            Some(leave) => leave.notified().await,
            None => std::future::pending().await,
        }
    };
    let (tls, off) = tls.map_or_else(Default::default, |tls| (Some(tls.config), tls.over));
    // Somebody who hasn't said anything yet makes room as well.
    let begun = tokio::select! {
        begun = begun(stream, tls, Arc::clone(&writing)) => begun,
        () = leave => return,
        () = stop.wait() => return,
    };
    match begun {
        Some(Begun::Plain(stream)) => over(stream, false, door, writing, router, stop).await,
        // Whoever is there by https goes when that is turned off, or the certificate is another one.
        Some(Begun::Secure(stream)) => tokio::select! {
            biased;
            () = off.wait() => {}
            () = over(stream, true, door, writing, router, stop) => {}
        },
        None => {}
    }
}

/// Answers what is asked on one connection, once it is known how that speaks.
async fn over(
    stream: impl AsyncRead + AsyncWrite + Unpin,
    is_secure: bool,
    door: Door,
    writing: Arc<Writing>,
    router: Router,
    stop: Stop,
) {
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
        .layer(Extension(IsSecure(is_secure)))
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A body of this many bytes that never comes.
    struct Never(u64);

    impl HttpBody for Never {
        type Data = Bytes;
        type Error = axum::Error;

        fn poll_frame(
            self: Pin<&mut Self>,
            _: &mut Context<'_>,
        ) -> Poll<Option<Result<Frame<Bytes>, axum::Error>>> {
            Poll::Pending
        }

        fn size_hint(&self) -> hyper::body::SizeHint {
            hyper::body::SizeHint::with_exact(self.0)
        }
    }

    #[tokio::test(start_paused = true)]
    async fn an_upload_that_stalls_holds_up_nobody_who_says_little() {
        let bodies = Arc::new(Bodies::default());
        let most = 70 * KB * KB;
        let began = tokio::time::Instant::now();
        // The second one waits for the room of the first.
        let uploads: Vec<_> = (0..2)
            .map(|_| {
                let bodies = Arc::clone(&bodies);
                let body = Body::new(Never(most as u64));
                tokio::spawn(async move { bodies.read(body, most).await.map(drop) })
            })
            .collect();
        tokio::task::yield_now().await;
        let little = bodies.read(Body::from("a touch"), 16 * KB).await;
        assert!(little.is_ok_and(|(body, _)| &body[..] == b"a touch"));
        assert_eq!(began.elapsed(), Duration::ZERO);
        for upload in uploads {
            let done = upload.await.expect("it ends");
            assert_eq!(
                done.map_err(|why| why.status),
                Err(StatusCode::REQUEST_TIMEOUT)
            );
        }
        assert_eq!(began.elapsed(), STALL * 2);
    }
}
