//! What a connection is wrapped in: whoever takes nothing of an answer is let go, and whoever sends something that is refused can send
//! the rest of it before the answer comes. A client that is still sending when the connection closes never sees why.
use axum::body::{Body, Bytes, HttpBody};
use axum::http::{Request, header};
use hyper::body::{Frame, SizeHint};
use std::future::{Future, poll_fn};
use std::io::{self, IoSlice};
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Context, Poll};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::net::TcpStream;
use tokio::sync::Notify;
use tokio::time::{Sleep, sleep, timeout};

/// As long as nothing of an answer may be taken.
const WRITE: Duration = Duration::from_secs(30);
/// How much of a refused body is read and dropped, and for how long.
const MOST_DROPPED: usize = 10 * 1024 * 1024;
const DROPPING: Duration = Duration::from_secs(2);

/// Whether the other side takes nothing for now of what is written to it.
#[derive(Default)]
pub struct Writing {
    stuck: AtomicBool,
    free: Notify,
}

impl Writing {
    pub fn is_stuck(&self) -> bool {
        self.stuck.load(Ordering::Relaxed)
    }

    pub fn set(&self, stuck: bool) {
        if self.stuck.swap(stuck, Ordering::Relaxed) && !stuck {
            self.free.notify_one();
        }
    }

    /// Waits until everything is on its way. For one at a time.
    pub async fn done(&self) {
        while self.is_stuck() {
            self.free.notified().await;
        }
    }
}

pub struct Patient {
    stream: TcpStream,
    wait: Option<Pin<Box<Sleep>>>,
    writing: Arc<Writing>,
}

impl Patient {
    pub fn new(stream: TcpStream, writing: Arc<Writing>) -> Self {
        Self {
            stream,
            wait: None,
            writing,
        }
    }

    fn write<T>(
        &mut self,
        cx: &mut Context<'_>,
        write: impl FnOnce(Pin<&mut TcpStream>, &mut Context<'_>) -> Poll<io::Result<T>>,
    ) -> Poll<io::Result<T>> {
        let done = write(Pin::new(&mut self.stream), cx);
        self.writing.set(done.is_pending());
        if done.is_ready() {
            self.wait = None;
            return done;
        }
        let wait = self.wait.get_or_insert_with(|| Box::pin(sleep(WRITE)));
        wait.as_mut()
            .poll(cx)
            .map(|()| Err(io::ErrorKind::TimedOut.into()))
    }
}

impl AsyncRead for Patient {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buffer: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        Pin::new(&mut self.stream).poll_read(cx, buffer)
    }
}

impl AsyncWrite for Patient {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        bytes: &[u8],
    ) -> Poll<io::Result<usize>> {
        self.write(cx, |stream, cx| stream.poll_write(cx, bytes))
    }

    fn poll_write_vectored(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        parts: &[IoSlice<'_>],
    ) -> Poll<io::Result<usize>> {
        self.write(cx, |stream, cx| stream.poll_write_vectored(cx, parts))
    }

    fn is_write_vectored(&self) -> bool {
        self.stream.is_write_vectored()
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        self.write(cx, |stream, cx| stream.poll_flush(cx))
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        self.write(cx, |stream, cx| stream.poll_shutdown(cx))
    }
}

type Shared = Arc<Mutex<Body>>;

/// A body that can still be read when whoever got it has not.
struct Lent(Shared);

fn poll(body: &Shared, cx: &mut Context<'_>) -> Poll<Option<Result<Frame<Bytes>, axum::Error>>> {
    let mut body = body.lock().unwrap_or_else(PoisonError::into_inner);
    Pin::new(&mut *body).poll_frame(cx)
}

impl HttpBody for Lent {
    type Data = Bytes;
    type Error = axum::Error;

    fn poll_frame(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, axum::Error>>> {
        poll(&self.0, cx)
    }

    fn is_end_stream(&self) -> bool {
        let body = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        body.is_end_stream()
    }

    fn size_hint(&self) -> SizeHint {
        let body = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        body.size_hint()
    }
}

/// What may be left of a body once its request is answered.
pub struct Rest(Option<Shared>);

pub fn lend(request: Request<Body>) -> (Request<Body>, Rest) {
    // Who waits for a word before it sends anything sends nothing when it is refused.
    if request.headers().contains_key(header::EXPECT) || request.body().is_end_stream() {
        return (request, Rest(None));
    }
    let (head, body) = request.into_parts();
    let body = Arc::new(Mutex::new(body));
    let lent = Body::new(Lent(Arc::clone(&body)));
    (Request::from_parts(head, lent), Rest(Some(body)))
}

impl Rest {
    pub async fn drop_it(self) {
        let Some(body) = self.0 else {
            return;
        };
        let all = async {
            let mut dropped = 0;
            while let Some(Ok(frame)) = poll_fn(|cx| poll(&body, cx)).await {
                dropped += frame.data_ref().map_or(0, Bytes::len);
                if dropped > MOST_DROPPED {
                    return;
                }
            }
        };
        let _ = timeout(DROPPING, all).await;
    }
}
