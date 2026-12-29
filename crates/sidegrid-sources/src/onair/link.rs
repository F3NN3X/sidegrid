//! What reading OBS and reading Meld Studio have in common: one socket, opened at a checked address and tried again later. Only a live
//! session takes commands. What is asked while there is none is thrown away, or it would go on air later.
use super::{Air, Which};
use crate::connection::{Connection, Secret};
use crate::host::Context;
use crate::net::near::is_beside;
use crate::net::{Reach, may_reach, pace};
use crate::reading::{Asked, NOT_RUNNING, Reading, State, Stop};
use crate::ticker::every;
use futures_util::{SinkExt, StreamExt, future::select_ok};
use serde_json::Value;
use std::future::Future;
use std::io::ErrorKind;
use std::marker::PhantomData;
use std::net::SocketAddr;
use std::time::Duration;
use tokio::net::TcpStream;
use tokio::sync::mpsc;
use tokio::time::{Instant, timeout};
use tokio_tungstenite::{
    WebSocketStream, client_async_with_config,
    tungstenite::{Message, protocol::WebSocketConfig},
};

pub(crate) const LIMIT: Duration = Duration::from_secs(4);
/// Nothing is encrypted here, so none of it goes over the internet.
pub(crate) const AT_HOME: &str =
    "Use the address the PC has at home, such as 192.168.1.20, or in a VPN that is on.";
/// A program that said nothing for so long is gone.
pub(crate) const SILENT: Duration = Duration::from_secs(10);
#[cfg(not(test))]
pub(crate) const RETRY: Duration = Duration::from_secs(30);
#[cfg(test)]
pub(crate) const RETRY: Duration = Duration::from_millis(300);
/// The same for what somebody has to put right first, here or there: a VPN that isn't on yet, or a setting of the program.
pub(crate) const SLOWLY: Duration = Duration::from_millis(if cfg!(test) { 300 } else { 120_000 });
/// The same right after a line that was good: most often the program was closed, and that is known with the next try.
const SOON: Duration = Duration::from_millis(if cfg!(test) { 50 } else { 2000 });
/// A line was good when it lasted this long. A program that ends each one at once is not asked every other second.
const LASTED: Duration = Duration::from_secs(30);

/// How long until the next try, after a line that lasted this long.
pub(crate) fn again(lasted: Duration) -> Duration {
    if lasted < LASTED { RETRY } else { SOON }
}
/// The largest message. Meld Studio sends all its scenes with all their layers in one.
const LARGEST: usize = 4 << 20;
/// So many commands can wait for a session.
const WAITING: usize = 16;

pub(crate) type Socket = WebSocketStream<TcpStream>;

/// Why there is no connection.
pub(crate) enum Fail {
    /// What trying again cannot mend: it is said as it is, and left until the connection changes.
    Stays(&'static str),
    /// It is on this PC, and nobody listens where it would.
    NotRunning,
    /// The same on another PC.
    Refused,
    /// It can't be reached, or the connection was lost on the way.
    Lost,
}

/// What is different from one program to the other.
pub(crate) trait Program: Send + Sync {
    const WHICH: Which;
    /// What the program says first, for its session.
    type Greeting: Send;
    fn greet(
        socket: &mut Socket,
        config: &Connection,
    ) -> impl Future<Output = Result<Self::Greeting, Fail>> + Send;
    /// Reads until the connection is lost.
    fn session(
        desk: &mut Desk<'_>,
        socket: &mut Socket,
        mic: Option<&str>,
        greeting: Self::Greeting,
    ) -> impl Future<Output = Result<(), ()>> + Send;
    /// Its values while it isn't connected.
    fn nothing() -> Vec<Reading>;
}

/// Where a session tells what it read, and hears what is asked of it.
pub(crate) struct Desk<'a> {
    pub ctx: &'a Context,
    air: &'a Air,
    which: Which,
    /// What is asked of whichever program a card shows. It goes with the session, and what waits in it too.
    asked: mpsc::Receiver<Asked>,
}

impl Desk<'_> {
    pub fn publish(&self, readings: Vec<Reading>) {
        self.air.tell(self.which, &readings);
        self.ctx.publish(readings);
    }

    pub async fn asked(&mut self) -> Option<Asked> {
        tokio::select! {
            asked = self.ctx.asked() => asked,
            asked = self.asked.recv() => asked,
        }
    }

    /// Whether anybody looks at this value of the program, such as `level`: by its own name, or as that of the one that is shown.
    pub fn wanted(&self, what: &str) -> bool {
        let id = self.which.id();
        let is_followed = || self.air.followed() == self.which;
        self.ctx.wanted(&format!("{id}.{what}"))
            || self.ctx.wanted(&format!("onair.{id}.{what}"))
            || (is_followed() && self.ctx.wanted(&format!("onair.auto.{what}")))
    }
}

/// However reading ends, also when it crashes: what was said last is not said on as if it were so.
struct Leaves<'a, P: Program>(&'a Air, PhantomData<P>);

impl<P: Program> Drop for Leaves<'_, P> {
    fn drop(&mut self) {
        self.0.tell(P::WHICH, &P::nothing());
    }
}

/// Reads the first connection there is, and begins again when it is another one.
pub(crate) async fn keep<P: Program>(ctx: &Context, air: &Air) -> Result<(), Stop> {
    let _leaves = Leaves::<P>(air, PhantomData);
    let mut last = None;
    loop {
        let saved = ctx.connections().into_iter().next();
        // Not each time it is tried again: a program that isn't running would seem to be on for that moment.
        if last.as_ref() != Some(&saved) {
            match saved {
                Some(_) => air.expect(P::WHICH),
                None => air.forget(P::WHICH),
            }
            last = Some(saved.clone());
        }
        let changed = async {
            loop {
                ctx.changed().await;
                if ctx.connections().first() != saved.as_ref() {
                    break;
                }
            }
        };
        tokio::select! {
            biased;
            () = ctx.stopped() => return Ok(()),
            () = changed => continue,
            () = run::<P>(ctx, air, saved.as_ref()) => {}
        }
    }
}

/// Asks once whether the program lets this one in.
pub(crate) async fn attempt<P: Program>(connection: &Connection) -> Result<(), String> {
    pace::turn(&address_of(P::WHICH, connection)).await;
    match timeout(LIMIT, connect::<P>(connection)).await {
        Ok(Ok((mut socket, _))) => {
            let _ = timeout(LIMIT, socket.close(None)).await;
            Ok(())
        }
        Ok(Err(Fail::Stays(why))) => Err(why.into()),
        Ok(Err(Fail::NotRunning | Fail::Refused | Fail::Lost)) | Err(_) => {
            Err(P::WHICH.away().into())
        }
    }
}

async fn run<P: Program>(ctx: &Context, air: &Air, saved: Option<&Connection>) {
    let tell = |state| {
        if let Some(saved) = saved {
            ctx.connection(&saved.id, state);
        }
    };
    let because = |code: &str, say: &str| State::Stopped {
        code: code.to_owned(),
        say: say.to_owned(),
    };
    let stopped = |say: &str| because(P::WHICH.id(), say);
    let not_running = || because(NOT_RUNNING, P::WHICH.away());
    let nothing = || {
        let readings = P::nothing();
        air.tell(P::WHICH, &readings);
        ctx.publish(readings);
        ctx.state(State::Ok { note: None });
    };
    nothing();
    let mut beat = every(Duration::from_secs(5));
    // Drain commands even during the handshake. A delayed toggle could go on air.
    let ready = async {
        let Some(config) = saved else {
            return std::future::pending().await;
        };
        // Saved over and over it would be asked each time.
        pace::turn(&address_of(P::WHICH, config)).await;
        timeout(LIMIT, connect::<P>(config))
            .await
            .unwrap_or(Err(Fail::Lost))
    };
    tokio::pin!(ready);
    let result = loop {
        tokio::select! {
            biased;
            Some(asked) = ctx.asked() => asked.answer(Err(P::WHICH.not_connected().into())),
            result = &mut ready => break result,
            _ = beat.tick() => ctx.fresh(),
        }
    };
    // A wrong password or address is not tried again until the connection changes; a lost one is, later.
    let mut stays = false;
    let mut retry = RETRY;
    match result {
        Ok((mut socket, greeting)) => {
            let peer = socket.get_ref().peer_addr();
            let is_here = peer.is_ok_and(|peer| peer.ip().is_loopback());
            let mic = saved.and_then(|c| c.text("mic")).filter(|s| !s.is_empty());
            tell(State::Ok { note: None });
            ctx.state(State::Ok { note: None });
            {
                let (asks, asked) = mpsc::channel(WAITING);
                let which = P::WHICH;
                let mut desk = Desk {
                    ctx,
                    air,
                    which,
                    asked,
                };
                air.open(which, asks);
                let began = Instant::now();
                let _ = P::session(&mut desk, &mut socket, mic, greeting).await;
                retry = again(began.elapsed());
            }
            nothing();
            // It was closed, most likely. The next try says if it is something else, and comes soon after a line that lasted: until then it can be on.
            air.expect(P::WHICH);
            tell(match is_here {
                true => not_running(),
                false => stopped(P::WHICH.away()),
            });
        }
        Err(Fail::Stays(reason)) => {
            // The PC can be found at home once its VPN is on.
            if reason == AT_HOME {
                retry = SLOWLY;
            } else {
                stays = true;
            }
            air.expect(P::WHICH);
            ctx.state(stopped(reason));
            tell(stopped(reason));
        }
        Err(Fail::NotRunning) => {
            air.not_running(P::WHICH);
            tell(not_running());
        }
        Err(Fail::Refused) => {
            air.not_running(P::WHICH);
            tell(stopped(P::WHICH.away()));
        }
        Err(Fail::Lost) => {
            air.expect(P::WHICH);
            tell(stopped(P::WHICH.away()));
        }
    }
    let wait = async {
        if stays {
            std::future::pending::<()>().await;
        } else {
            tokio::time::sleep(retry).await;
        }
    };
    tokio::pin!(wait);
    loop {
        tokio::select! {
            Some(asked) = ctx.asked() => asked.answer(Err(P::WHICH.not_connected().into())),
            _ = beat.tick() => ctx.fresh(),
            _ = &mut wait => return,
        }
    }
}

/// The address to open: a saved one is `http://`, which is taken as `ws://`; `ws://` is allowed too.
/// `https://` and `wss://` are refused: this client has no TLS.
pub(crate) fn socket_url(which: Which, address: &str) -> Result<url::Url, &'static str> {
    url_of(address, which.wrong_address(), which.no_tls())
}

pub(crate) fn url_of(
    address: &str,
    invalid: &'static str,
    no_tls: &'static str,
) -> Result<url::Url, &'static str> {
    let mut url = url::Url::parse(address).map_err(|_| invalid)?;
    match url.scheme() {
        "ws" => {}
        "http" => url.set_scheme("ws").map_err(|()| invalid)?,
        "https" | "wss" => return Err(no_tls),
        _ => return Err(invalid),
    }
    if !url.username().is_empty() || url.password().is_some() || url.fragment().is_some() {
        return Err(invalid);
    }
    Ok(url)
}

fn address_of(which: Which, config: &Connection) -> String {
    let address = config.address.as_ref();
    let address = address.map_or(which.address(), Secret::expose);
    address.trim_end_matches('/').to_string()
}

async fn connect<P: Program>(config: &Connection) -> Result<(Socket, P::Greeting), Fail> {
    let mut socket = open(P::WHICH, config).await?;
    let greeting = P::greet(&mut socket, config).await?;
    Ok((socket, greeting))
}

async fn open(which: Which, config: &Connection) -> Result<Socket, Fail> {
    let url = socket_url(which, &address_of(which, config)).map_err(Fail::Stays)?;
    open_at(&url, which.wrong_address()).await
}

/// Opens a socket on this PC or at home, and nowhere else. `wrong`: what is said of any other address.
pub(crate) async fn open_at(url: &url::Url, wrong: &'static str) -> Result<Socket, Fail> {
    // A local socket is the exception to HTTP's loopback rule. Pin the
    // checked addresses by connecting to them directly, including for LAN hosts.
    let host = url.host_str().ok_or(Fail::Lost)?.trim_matches(['[', ']']);
    let port = url.port_or_known_default().ok_or(Fail::Lost)?;
    let mut addresses: Vec<_> = tokio::net::lookup_host((host, port))
        .await
        .map_err(|_| Fail::Lost)?
        .collect();
    let is_here = |a: &SocketAddr| a.ip().is_loopback();
    // The name of a PC has one of the cable alone beside its own, which nobody can use without saying which cable.
    addresses.retain(|a| is_here(a) || may_reach(a.ip(), Reach::Typed));
    if addresses.is_empty() {
        return Err(Fail::Stays(wrong));
    }
    // The name of a PC at home can have a public address beside its own.
    addresses.retain(|a| is_here(a) || !may_reach(a.ip(), Reach::Public) || is_beside(a.ip()));
    if addresses.is_empty() {
        return Err(Fail::Stays(AT_HOME));
    }
    let tcp = if addresses.iter().all(is_here) {
        // All at once: Windows takes two seconds to say no, and localhost is two of them.
        let all = addresses.iter().map(|a| Box::pin(TcpStream::connect(*a)));
        let (tcp, _) = select_ok(all).await.map_err(|_| Fail::NotRunning)?;
        tcp
    } else {
        let tcp = TcpStream::connect(&addresses[..]).await;
        tcp.map_err(|why| match why.kind() {
            ErrorKind::ConnectionRefused => Fail::Refused,
            _ => Fail::Lost,
        })?
    };
    let limits = WebSocketConfig::default()
        .max_message_size(Some(LARGEST))
        .max_frame_size(Some(LARGEST));
    let opened = client_async_with_config(url.as_str(), tcp, Some(limits)).await;
    opened.map(|(socket, _)| socket).map_err(|_| Fail::Lost)
}

pub(crate) async fn send(socket: &mut Socket, value: Value) -> Result<(), ()> {
    send_message(socket, Message::text(value.to_string())).await
}

pub(crate) async fn send_message(socket: &mut Socket, message: Message) -> Result<(), ()> {
    timeout(LIMIT, socket.send(message))
        .await
        .map_err(|_| ())?
        .map_err(|_| ())
}

/// What came next. None: only a sign that somebody is there.
pub(crate) async fn receive_any(socket: &mut Socket) -> Result<Option<Value>, ()> {
    match socket.next().await.ok_or(())?.map_err(|_| ())? {
        Message::Text(text) => serde_json::from_str(&text).map(Some).map_err(|_| ()),
        Message::Ping(_) | Message::Pong(_) => Ok(None),
        _ => Err(()),
    }
}

pub(crate) async fn receive(socket: &mut Socket) -> Result<Value, ()> {
    loop {
        if let Some(value) = receive_any(socket).await? {
            return Ok(value);
        }
    }
}
